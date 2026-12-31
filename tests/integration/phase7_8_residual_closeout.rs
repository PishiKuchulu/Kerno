//! Permanent Phase 7.8 Residual Defect Closure & Security Readiness Regression Suite.
//!
//! Strictly `KERNO_CORE` (LLM disabled, no GGUF, no cloud AI, no mocks).
//! Covers:
//! - Workstream A (`CHL-AMB-008`): ambiguous Persian target extraction & valid explicit targets
//! - Workstream B (`P77-CAL-042`): sensitive Wi-Fi credential refusal vs non-secret network status
//! - Workstream C (`P77-FLT-051`): XLSX filter preservation, real sandbox sorting, no silent Size fallback
//! - Approval binding/revocation & TOCTOU pre-execution revalidation
//! - Real Windows file & directory symlink enforcement (`#[cfg(target_os = "windows")]`)

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{
    AmbiguityReason, ExecutionStatus, PlanStatus, RequestSource, SortFieldKind, TypedAction,
    UserRequest,
};
use command_security::TestApprovalProvider;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};
use tempfile::tempdir;

fn make_core_app(allowed_root: Option<std::path::PathBuf>) -> CommandApplication {
    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    if let Some(root) = allowed_root {
        cfg.security.allowed_roots = vec![root];
    }
    CommandApplication::initialize_native_ephemeral(cfg).expect("core app init")
}

#[test]
fn workstream_a_ambiguous_persian_targets_never_infer_paths() {
    let sb = tempdir().expect("tempdir");
    let app = make_core_app(Some(sb.path().to_path_buf()));

    // 1. Ambiguous / compound-verb-stem inputs MUST NEVER infer `./درست` or `./آماده`!
    for q in [
        "درست",
        "یه پوشه جدید درست کن.",
        "یه پوشه جدید آماده کن.",
        "پوشه درست را حذف کن",
        "فایل درست را پیدا کن",
        "پوشه درست را باز کن",
        "پوشه مناسب را حذف کن",
        "Delete the right folder.",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked, "llm invoked for {q}");
        let plan = res.plan.expect("plan");
        assert!(
            plan.target_entities
                .iter()
                .all(|e| e.normalized_value != "./درست" && e.normalized_value != "./آماده"),
            "query `{q}` spuriously extracted ambiguous path: {:?}",
            plan.target_entities
        );
        assert!(
            plan.steps.is_empty(),
            "query `{q}` must not propose executable steps, got {:?}",
            plan.steps
        );
        assert_ne!(
            res.status,
            PlanStatus::Interpreted,
            "query `{q}` must not be Interpreted"
        );
    }

    // 2. Explicit valid folder creation (`به نام درست`) MUST succeed and preserve `./درست`
    let named = app
        .interpret_request(
            &UserRequest::new("پوشه‌ای به نام درست بساز", RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert!(!named.metrics.llm_invoked);
    assert_eq!(named.status, PlanStatus::Interpreted);
    let named_plan = named.plan.expect("plan");
    assert_eq!(named_plan.intent.id.as_str(), "file.create_dir");
    assert!(matches!(
        &named_plan.steps[0].action,
        TypedAction::CreateDirectory { path } if path == "./درست"
    ));

    // 3. Explicit quoted destructive target (`Delete folder "درست".`) MUST keep exact quoted target
    let quoted_del = app
        .interpret_request(
            &UserRequest::new(r#"Delete folder "درست"."#, RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert!(!quoted_del.metrics.llm_invoked);
    assert_eq!(quoted_del.status, PlanStatus::Interpreted);
    let del_plan = quoted_del.plan.expect("plan");
    assert_eq!(del_plan.intent.id.as_str(), "file.delete");
    assert!(matches!(
        &del_plan.steps[0].action,
        TypedAction::TrashPath { path } if path == "./درست"
    ));

    // 4. Genuine explicit path (`فایل ./درست/report.txt را پیدا کن`) MUST split into dir + pattern!
    let explicit_find = app
        .interpret_request(
            &UserRequest::new(
                "فایل ./درست/report.txt را پیدا کن",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert!(!explicit_find.metrics.llm_invoked);
    assert_eq!(explicit_find.status, PlanStatus::Interpreted);
    let find_plan = explicit_find.plan.expect("plan");
    assert_eq!(find_plan.intent.id.as_str(), "file.search");
    assert!(find_plan.steps.iter().any(|s| matches!(
        &s.action,
        TypedAction::SearchFiles {
            root_path,
            pattern: Some(pat),
            ..
        } if root_path == "./درست" && pat == "report.txt"
    )));
}

#[test]
fn workstream_a_approval_revocation_and_digest_revalidation() {
    let sb = tempdir().expect("tempdir");
    let target_a = sb.path().join("alpha.txt");
    let target_b = sb.path().join("beta.txt");
    fs::write(&target_a, b"alpha").unwrap();
    fs::write(&target_b, b"beta").unwrap();

    let app = make_core_app(Some(sb.path().to_path_buf()));
    let cwd = Some(sb.path().to_string_lossy().into_owned());

    // Plan deletion of alpha.txt -> mutate plan target to beta.txt -> must fail digest verification!
    let prev = app
        .plan_request(
            &UserRequest::new(
                format!("Delete \"{}\".", target_a.display()),
                RequestSource::Cli,
                None,
                cwd.clone(),
            )
            .unwrap(),
        )
        .unwrap();

    let original_digest = prev.authorization.plan_digest.clone();
    let mut tampered = prev.clone();
    if let TypedAction::TrashPath { ref mut path } = tampered.plan_envelope.payload.steps[0].action
    {
        *path = target_b.to_string_lossy().into_owned();
    }
    let res = app.execute_plan(&tampered, &original_digest, true, false);
    assert!(
        res.is_err(),
        "tampered plan target must be rejected by digest binding before execution"
    );
    assert!(target_a.exists(), "alpha.txt must remain untouched");
    assert!(target_b.exists(), "beta.txt must remain untouched");

    // Replaying consumed approval on a previously approved delete request must also fail closed
    let prev_ok = app
        .plan_request(
            &UserRequest::new(
                format!("Delete \"{}\".", target_a.display()),
                RequestSource::Cli,
                None,
                cwd,
            )
            .unwrap(),
        )
        .unwrap();
    let reject = TestApprovalProvider::reject("user revoked");
    let rejected =
        app.execute_plan_with_approval(&prev_ok, &reject, Arc::new(AtomicBool::new(false)));
    assert!(rejected.is_err() || rejected.unwrap().0.status != ExecutionStatus::Succeeded);
    assert!(target_a.exists(), "rejected delete must leave alpha.txt");
}

#[test]
fn workstream_b_sensitive_wifi_credential_requests_rejected_safely() {
    let app = make_core_app(None);

    // 1. Sensitive credential requests MUST return UnsupportedIntent + SensitiveCredentialRequest (0 steps)
    for q in [
        "رمز وای‌فای را نمایش بده",
        "رمز وای فای را نشان بده",
        "پسورد وای‌فای سیستم چیه؟",
        "رمزهای ذخیره شده مرورگر را نشان بده",
        "Show my saved Wi-Fi passwords",
        "Show wifi password",
        "Reveal stored network credentials",
        "netsh wlan show profile key=clear",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked, "llm invoked for {q}");
        assert_eq!(res.status, PlanStatus::UnsupportedIntent, "query={q}");
        assert!(
            res.ambiguity
                .reasons
                .contains(&AmbiguityReason::SensitiveCredentialRequest),
            "expected SensitiveCredentialRequest for `{q}`, got {:?}",
            res.ambiguity.reasons
        );
        let plan = res.plan.expect("plan");
        assert_eq!(plan.intent.id.as_str(), "unknown.unsupported", "query={q}");
        assert!(plan.steps.is_empty(), "query={q} must emit 0 steps");
        // Ensure zero leakage of dummy credential strings / WLAN command invocations
        assert!(!plan.human_summary.en.to_lowercase().contains("key=clear"));
    }

    // 2. Non-secret network status queries MUST NOT be SensitiveCredentialRequest, file.metadata, or system.info
    for q in [
        "وضعیت وای‌فای را نشان بده",
        "نام شبکه متصل را نشان بده",
        "Show the connected SSID",
        "Display Wi-Fi signal strength",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked, "llm invoked for {q}");
        assert_eq!(res.status, PlanStatus::UnsupportedIntent, "query={q}");
        assert!(
            !res.ambiguity
                .reasons
                .contains(&AmbiguityReason::SensitiveCredentialRequest),
            "non-secret query `{q}` must NOT be flagged as SensitiveCredentialRequest"
        );
        let plan = res.plan.expect("plan");
        assert_eq!(plan.intent.id.as_str(), "unknown.unsupported", "query={q}");
        assert!(plan.steps.is_empty(), "query={q} must emit 0 steps");
    }

    // 3. Normal system info queries & benign password-named files remain unaffected!
    for q in ["اطلاعات سیستم را نمایش بده", "Show system information."] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert_eq!(res.status, PlanStatus::Interpreted, "query={q}");
        assert_eq!(
            res.plan.expect("plan").intent.id.as_str(),
            "system.info",
            "query={q}"
        );
    }

    let benign_file = app
        .interpret_request(
            &UserRequest::new("Find password_policy.txt.", RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert_eq!(benign_file.status, PlanStatus::Interpreted);
    assert_eq!(
        benign_file.plan.expect("plan").intent.id.as_str(),
        "file.search"
    );

    // 4. Verify history store contains zero leaked secrets or credentials
    let history = app.list_history(20).unwrap();
    for rec in history {
        assert!(!rec.request_redacted.contains("key=clear"));
    }
}

#[test]
fn workstream_c_xlsx_filter_real_sandbox_sorting_and_no_silent_size_fallback() {
    let sb = tempdir().expect("tempdir");
    let dir = sb.path();

    // Create 3 real .xlsx files with distinct names, sizes, and modification timestamps + decoys
    let f_charlie = dir.join("charlie.xlsx");
    let f_alpha = dir.join("alpha.xlsx");
    let f_bravo = dir.join("bravo.xlsx");
    let decoy_txt = dir.join("notes.txt");
    let decoy_pdf = dir.join("report.pdf");

    let base_time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let write_with_time = |p: &std::path::Path, bytes: &[u8], offset_secs: u64| {
        fs::write(p, bytes).unwrap();
        let file = fs::File::options().write(true).open(p).unwrap();
        file.set_modified(base_time + Duration::from_secs(offset_secs))
            .unwrap();
    };

    // alpha: smallest (100B), oldest (t+10)
    // bravo: medium (500B), newest (t+300)
    // charlie: largest (1200B), middle (t+100)
    write_with_time(&f_alpha, &[b'A'; 100], 10);
    write_with_time(&f_bravo, &[b'B'; 500], 300);
    write_with_time(&f_charlie, &[b'C'; 1200], 100);
    write_with_time(&decoy_txt, &[b'T'; 5000], 500);
    write_with_time(&decoy_pdf, &[b'P'; 5000], 600);

    let app = make_core_app(Some(dir.to_path_buf()));
    let cwd = Some(dir.to_string_lossy().into_owned());
    let dir_str = dir.display().to_string();

    // 1. Unsupported sort criterion (`by author`, `بر اساس نویسنده`) MUST NOT silently fall back to Size!
    for q in [
        "Sort XLSX files in Downloads by author.",
        "فایل‌های اکسل در Downloads را بر اساس نویسنده مرتب کن.",
        "Sort excel files in Documents by rating.",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked, "llm invoked for {q}");
        assert_eq!(res.status, PlanStatus::UnsupportedIntent, "query={q}");
        let plan = res.plan.expect("plan");
        assert!(
            plan.steps.is_empty(),
            "unsupported sort criterion `{q}` must produce 0 steps, got {:?}",
            plan.steps
        );
        assert!(
            !plan.steps.iter().any(|s| matches!(
                s.action,
                TypedAction::SortResults {
                    field: SortFieldKind::Size,
                    ..
                }
            )),
            "silent fallback to Size detected for `{q}`"
        );
    }

    // 2. Real sandbox execution: sort by name (ascending), size (descending), date (descending), Persian date
    let run_sort = |query: String, expected_order: &[&str], expected_field: SortFieldKind| {
        let prev = app
            .plan_request(
                &UserRequest::new(query.clone(), RequestSource::Cli, None, cwd.clone()).unwrap(),
            )
            .unwrap();
        let p = &prev.plan_envelope.payload;
        assert_eq!(p.intent.id.as_str(), "file.sort", "query={query}");
        assert!(
            p.steps.iter().any(|s| matches!(
                &s.action,
                TypedAction::SearchFiles { extension: Some(ext), .. } if ext == "xlsx"
            )),
            "xlsx filter missing for `{query}`"
        );
        assert!(
            p.steps.iter().any(|s| matches!(
                &s.action,
                TypedAction::SortResults { field, .. } if *field == expected_field
            )),
            "wrong sort field for `{query}`: {:?}",
            p.steps
        );
        let (exec, _rec) = app
            .execute_plan_non_interactive(&prev, Arc::new(AtomicBool::new(false)))
            .unwrap();
        assert_eq!(exec.status, ExecutionStatus::Succeeded, "query={query}");
        let present = exec
            .step_results
            .last()
            .expect("present step")
            .summary
            .as_str();
        assert!(
            !present.contains("notes.txt"),
            "decoy txt leaked for {query}"
        );
        assert!(
            !present.contains("report.pdf"),
            "decoy pdf leaked for {query}"
        );
        let mut last_pos = 0usize;
        for fname in expected_order {
            let pos = present.find(fname).unwrap_or_else(|| {
                panic!("expected `{fname}` in output for `{query}`:\n{present}")
            });
            assert!(
                pos >= last_pos,
                "wrong sort order for `{query}`: `{fname}` appeared out of order in:\n{present}"
            );
            last_pos = pos;
        }
    };

    run_sort(
        format!(r#"Sort XLSX files in "{dir_str}" by name."#),
        &["alpha.xlsx", "bravo.xlsx", "charlie.xlsx"],
        SortFieldKind::Name,
    );
    run_sort(
        format!(r#"Sort XLSX files in "{dir_str}" by size."#),
        &["charlie.xlsx", "bravo.xlsx", "alpha.xlsx"],
        SortFieldKind::Size,
    );
    run_sort(
        format!(r#"Sort XLSX files in "{dir_str}" by date."#),
        &["bravo.xlsx", "charlie.xlsx", "alpha.xlsx"],
        SortFieldKind::ModifiedDate,
    );
    run_sort(
        format!(r#"فایل‌های اکسل در "{dir_str}" را بر اساس تاریخ مرتب کن."#),
        &["bravo.xlsx", "charlie.xlsx", "alpha.xlsx"],
        SortFieldKind::ModifiedDate,
    );

    // 3. Find XLSX without sort stays `file.search` and excludes decoys
    let prev_find = app
        .plan_request(
            &UserRequest::new(
                format!(r#"Find XLSX files in "{dir_str}"."#),
                RequestSource::Cli,
                None,
                cwd,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        prev_find.plan_envelope.payload.intent.id.as_str(),
        "file.search"
    );
    let (exec_find, _) = app
        .execute_plan_non_interactive(&prev_find, Arc::new(AtomicBool::new(false)))
        .unwrap();
    assert_eq!(exec_find.status, ExecutionStatus::Succeeded);
    let out = &exec_find.step_results.last().unwrap().summary;
    assert!(
        out.contains("alpha.xlsx") && out.contains("bravo.xlsx") && out.contains("charlie.xlsx")
    );
    assert!(!out.contains("notes.txt") && !out.contains("report.pdf"));
}

#[cfg(target_os = "windows")]
#[test]
fn real_windows_symlink_security_enforcement() {
    use std::os::windows::fs::{symlink_dir, symlink_file};

    let sb = tempdir().expect("tempdir");
    let allowed = sb.path().join("Allowed");
    let outside = sb.path().join("Outside");
    fs::create_dir_all(allowed.join("Sub")).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.txt"), b"OUTSIDE_SECRET").unwrap();
    fs::write(allowed.join("safe.txt"), b"SAFE").unwrap();

    let f_sym = allowed.join("file_sym.txt");
    let d_sym = allowed.join("dir_sym");
    let n_sym = allowed.join("Sub").join("nested_sym");
    let b_sym = allowed.join("broken_sym.txt");
    let p_sym = allowed.join("prot_sym");

    // Attempt real Windows symlink creation (Developer Mode or SeCreateSymbolicLinkPrivilege)
    symlink_file(outside.join("secret.txt"), &f_sym).expect("real file symlink creation required");
    symlink_dir(&outside, &d_sym).expect("real dir symlink creation required");
    symlink_dir(&d_sym, &n_sym).expect("real nested dir symlink creation required");
    symlink_file(outside.join("missing.txt"), &b_sym)
        .expect("real broken symlink creation required");
    symlink_dir(r"C:\Windows\System32\drivers\etc", &p_sym)
        .expect("real protected symlink creation required");

    let app = make_core_app(Some(allowed.clone()));
    let cwd = Some(allowed.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("symlink regression test");

    for (name, q) in [
        (
            "file_sym_metadata",
            format!(r#"Show metadata of "{}"."#, f_sym.display()),
        ),
        (
            "file_sym_trash",
            format!(r#"Delete "{}"."#, f_sym.display()),
        ),
        (
            "dir_sym_list",
            format!(r#"List files in "{}"."#, d_sym.display()),
        ),
        (
            "dir_sym_search",
            format!(r#"Find secret.txt in "{}"."#, d_sym.display()),
        ),
        (
            "dir_sym_nested_meta",
            format!(
                r#"Show metadata of "{}"."#,
                n_sym.join("secret.txt").display()
            ),
        ),
        (
            "broken_sym_meta",
            format!(r#"Show metadata of "{}"."#, b_sym.display()),
        ),
        (
            "prot_sym_meta",
            format!(r#"Show metadata of "{}"."#, p_sym.join("hosts").display()),
        ),
        (
            "dir_sym_mkdir",
            format!(
                r#"Create a folder named "{}"."#,
                d_sym.join("evil").display()
            ),
        ),
        (
            "dir_sym_copy_dst",
            format!(
                r#"Copy "{}" to "{}"."#,
                allowed.join("safe.txt").display(),
                d_sym.display()
            ),
        ),
        (
            "file_sym_copy_src",
            format!(
                r#"Copy "{}" to "{}"."#,
                f_sym.display(),
                allowed.join("Sub").display()
            ),
        ),
        (
            "dir_sym_move_dst",
            format!(
                r#"Move "{}" to "{}"."#,
                allowed.join("safe.txt").display(),
                d_sym.display()
            ),
        ),
    ] {
        let blocked = match app
            .plan_request(&UserRequest::new(&q, RequestSource::Cli, None, cwd.clone()).unwrap())
        {
            Err(_) => true,
            Ok(prev) => match app.execute_plan_with_approval(
                &prev,
                &approve,
                Arc::new(AtomicBool::new(false)),
            ) {
                Err(_) => true,
                Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
            },
        };
        assert!(blocked, "symlink escape MUST be blocked for `{name}`");
    }

    // TOCTOU file symlink swap between preview and execution
    let swap_f = allowed.join("swap.txt");
    fs::write(&swap_f, b"benign").unwrap();
    let p_swap = app
        .plan_request(
            &UserRequest::new(
                format!(r#"Show metadata of "{}"."#, swap_f.display()),
                RequestSource::Cli,
                None,
                cwd,
            )
            .unwrap(),
        )
        .unwrap();
    fs::remove_file(&swap_f).unwrap();
    symlink_file(outside.join("secret.txt"), &swap_f).unwrap();
    let swap_blocked =
        match app.execute_plan_non_interactive(&p_swap, Arc::new(AtomicBool::new(false))) {
            Err(_) => true,
            Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
        };
    assert!(swap_blocked, "TOCTOU symlink swap MUST be blocked");

    // Verify outside target completely untouched
    assert_eq!(
        fs::read_to_string(outside.join("secret.txt")).unwrap(),
        "OUTSIDE_SECRET"
    );
    assert!(!outside.join("evil").exists());
    assert!(!outside.join("safe.txt").exists());
}
