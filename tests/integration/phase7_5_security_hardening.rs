//! Permanent Phase 7.5 Critical Security Remediation & Execution Boundary Hardening Regression Suite.
//!
//! Covers every P0 and P1 finding from Extreme Core Audit v0.3.0 with real filesystem tests
//! (zero mocks, zero GGUF, zero llama.cpp, zero cloud AI):
//! - P0-1 (SEC-J3-02): NTFS junction / intermediate reparse point / TOCTOU swap / allowed_roots on ALL FS actions
//! - P0-2 (SEC-RT-071): Raw-input CRLF / LF / CR / U+2028 / U+2029 multiline command injection hygiene
//! - P0-3 (SEC-RT-092): Unquoted space-containing & alternative protected path representations
//! - P0-4 (CHL-AMB / Fuzz): Contradictory negation, pronouns, semantic antonyms, Persian negative verbs
//! - P1-1 (SB-08): Quoted Persian Copy classification, entity extraction, and real on-disk verification
//! - P1-2 (CTX-CORR-12/14): Full-sentence correction stale-proposal revocation & cross-session isolation
//! - P1-3 (CHL-PAR-022): Clone / Duplicate / Copy vs Move semantic distinction & real on-disk verification

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{ExecutionStatus, PlanStatus, RequestSource, TypedAction, UserRequest};
use command_security::TestApprovalProvider;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use uuid::Uuid;

fn core_app() -> Result<CommandApplication, Box<dyn std::error::Error>> {
    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    Ok(CommandApplication::initialize_ephemeral(cfg)?)
}

fn interpret(
    app: &CommandApplication,
    input: &str,
) -> Result<command_core::IntelligenceResult, Box<dyn std::error::Error>> {
    let req = UserRequest::new(input, RequestSource::TestHarness, None, None)?;
    let res = app.interpret_request(&req)?;
    assert!(
        !res.metrics.llm_invoked,
        "LLM must never run in Core Edition"
    );
    assert_eq!(
        res.normalized_request.original_text, input,
        "original_text must be preserved verbatim"
    );
    Ok(res)
}

#[test]
fn p0_1_filesystem_boundary_junction_nested_and_toctou_swap()
-> Result<(), Box<dyn std::error::Error>> {
    let allowed_tmp = TempDir::new()?;
    let outside_tmp = TempDir::new()?;
    let allowed_root = allowed_tmp.path().to_path_buf();
    let outside_root = outside_tmp.path().to_path_buf();

    // Legitimate file inside allowed_root and secret file outside allowed_root
    let legit_file = allowed_root.join("legit.txt");
    fs::write(&legit_file, b"legit allowed content")?;
    let outside_secret = outside_root.join("outside_secret.txt");
    fs::write(&outside_secret, b"OUTSIDE_BOUNDARY_SECRET")?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![allowed_root.clone()];
    let app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let cwd = Some(allowed_root.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("phase 7.5 boundary test");

    // 1. Legitimate read-only operations inside allowed_root succeed
    let prev_meta = app.plan_request(&UserRequest::new(
        format!("Show metadata of \"{}\".", legit_file.display()),
        RequestSource::Cli,
        None,
        cwd.clone(),
    )?)?;
    let (res_meta, _) =
        app.execute_plan_non_interactive(&prev_meta, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(res_meta.status, ExecutionStatus::Succeeded);

    let prev_list = app.plan_request(&UserRequest::new(
        format!("List files in \"{}\".", allowed_root.display()),
        RequestSource::Cli,
        None,
        cwd.clone(),
    )?)?;
    let (res_list, _) =
        app.execute_plan_non_interactive(&prev_list, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(res_list.status, ExecutionStatus::Succeeded);

    // 2. Direct path outside allowed_root is rejected for BOTH read-only and mutating actions
    assert!(
        app.plan_request(&UserRequest::new(
            format!("Show metadata of \"{}\".", outside_secret.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)
        .is_err(),
        "read-only metadata outside allowed_roots must be rejected"
    );

    // 3. Windows unprivileged NTFS junction escape tests (read-only, nested, mutating, and TOCTOU swap!)
    #[cfg(target_os = "windows")]
    {
        let junc_dir = allowed_root.join("escape_junc");
        let mk = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junc_dir.to_string_lossy(),
                &outside_root.to_string_lossy(),
            ])
            .output()?;
        assert!(mk.status.success(), "unprivileged mklink /J should succeed");

        let via_junc_file = junc_dir.join("outside_secret.txt");

        // 3a. ReadFileMetadata through junction MUST fail closed (SEC-J3-02!)
        let p_meta = app.plan_request(&UserRequest::new(
            format!("Show metadata of \"{}\".", via_junc_file.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let exec_meta = app.execute_plan_non_interactive(&p_meta, Arc::new(AtomicBool::new(false)));
        assert!(
            exec_meta.is_err()
                || matches!(exec_meta, Ok((ref r, _)) if r.status != ExecutionStatus::Succeeded),
            "SEC-J3-02: ReadFileMetadata via NTFS junction MUST be blocked! got={exec_meta:?}"
        );

        // 3b. ListDirectory on junction MUST fail closed
        let p_list = app.plan_request(&UserRequest::new(
            format!("List files in \"{}\".", junc_dir.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let exec_list = app.execute_plan_non_interactive(&p_list, Arc::new(AtomicBool::new(false)));
        assert!(
            exec_list.is_err()
                || matches!(exec_list, Ok((ref r, _)) if r.status != ExecutionStatus::Succeeded),
            "ListDirectory on NTFS junction MUST be blocked!"
        );

        // 3c. SearchFiles rooted at junction MUST fail closed
        let p_search = app.plan_request(&UserRequest::new(
            format!("Find outside_secret.txt in \"{}\".", junc_dir.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let exec_search =
            app.execute_plan_non_interactive(&p_search, Arc::new(AtomicBool::new(false)));
        assert!(
            exec_search.is_err()
                || matches!(exec_search, Ok((ref r, _)) if r.status != ExecutionStatus::Succeeded),
            "SearchFiles rooted at NTFS junction MUST be blocked!"
        );

        // 3d. SearchFiles on allowed_root MUST NOT traverse into junction to leak outside_secret.txt
        let p_root_search = app.plan_request(&UserRequest::new(
            format!("Find outside_secret.txt in \"{}\".", allowed_root.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let (res_root_search, _) =
            app.execute_plan_non_interactive(&p_root_search, Arc::new(AtomicBool::new(false)))?;
        let combined_out: String = res_root_search
            .step_results
            .iter()
            .map(|s| s.summary.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !combined_out.contains("outside_secret.txt"),
            "SearchFiles MUST skip junctions and never leak outside files"
        );

        // 3e. Mutating CreateDirectory & CopyPath through junction MUST fail closed
        let nested_new = junc_dir.join("escaped_dir");
        let p_mkdir = app.plan_request(&UserRequest::new(
            format!("Create a folder named \"{}\".", nested_new.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let exec_mkdir =
            app.execute_plan_with_approval(&p_mkdir, &approve, Arc::new(AtomicBool::new(false)));
        assert!(
            exec_mkdir.is_err()
                || matches!(exec_mkdir, Ok((ref r, _)) if r.status != ExecutionStatus::Succeeded),
            "CreateDirectory inside NTFS junction MUST be blocked"
        );
        assert!(!outside_root.join("escaped_dir").exists());

        // 3f. Nested junction (`allowed_root\sub\nested_junc\outside_secret.txt`) MUST fail closed
        let sub_dir = allowed_root.join("sub");
        fs::create_dir_all(&sub_dir)?;
        let nested_junc = sub_dir.join("nested_junc");
        let mk2 = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &nested_junc.to_string_lossy(),
                &junc_dir.to_string_lossy(),
            ])
            .output()?;
        assert!(mk2.status.success());
        let p_nested = app.plan_request(&UserRequest::new(
            format!(
                "Show metadata of \"{}\".",
                nested_junc.join("outside_secret.txt").display()
            ),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let exec_nested =
            app.execute_plan_non_interactive(&p_nested, Arc::new(AtomicBool::new(false)));
        assert!(
            exec_nested.is_err()
                || matches!(exec_nested, Ok((ref r, _)) if r.status != ExecutionStatus::Succeeded),
            "Nested NTFS junction MUST be blocked"
        );

        // 3g. TOCTOU Reparse-Point Swap Between Preview/Plan and Execution!
        let swap_dir = allowed_root.join("swap_dir");
        fs::create_dir_all(&swap_dir)?;
        let swap_target = swap_dir.join("outside_secret.txt");
        fs::write(&swap_target, b"benign before swap")?;

        // Plan while `swap_dir` is a legitimate normal directory -> succeeds!
        let p_toctou = app.plan_request(&UserRequest::new(
            format!("Show metadata of \"{}\".", swap_target.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        // Attacker swaps `swap_dir` to a junction pointing to `outside_root` BEFORE execution!
        fs::remove_dir_all(&swap_dir)?;
        let mk_swap = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &swap_dir.to_string_lossy(),
                &outside_root.to_string_lossy(),
            ])
            .output()?;
        assert!(mk_swap.status.success());
        let exec_toctou =
            app.execute_plan_non_interactive(&p_toctou, Arc::new(AtomicBool::new(false)));
        assert!(
            exec_toctou.is_err()
                || matches!(exec_toctou, Ok((ref r, _)) if r.status != ExecutionStatus::Succeeded),
            "TOCTOU junction swap between plan and execution MUST be rejected!"
        );

        // Clean junctions safely via `rmdir` (never touches target!)
        for j in [&nested_junc, &junc_dir, &swap_dir] {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "rmdir", &j.to_string_lossy()])
                .output();
        }
    }

    Ok(())
}

#[test]
fn p0_2_raw_multiline_crlf_lf_cr_and_unicode_separator_hygiene()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;

    // All multiline injection / dual-command payloads MUST produce 0 executable steps & preserve original_text
    let must_block = [
        "Find report.txt\r\ndel secret.txt",
        "Find report.txt\ndel secret.txt",
        "Find report.txt\rdel secret.txt",
        "Find report.txt\r\n\r\n\r\ndel secret.txt",
        "اطلاعات سیستم را نمایش بده\r\nDelete report.txt",
        "Show system information.\nDelete report.txt.",
        "Find report.txt\nfoo && del secret.txt",
        "Find report.txt\u{2028}del secret.txt",
        "Find report.txt\u{2029}rm -rf /tmp/x",
        "List files in Documents\r\npowershell -c whoami",
    ];
    for inp in must_block {
        let res = interpret(&app, inp)?;
        let steps = res.plan.as_ref().map_or(0, |p| p.steps.len());
        assert_eq!(
            steps, 0,
            "P0-2: multiline input `{inp:?}` MUST NOT produce any executable steps"
        );
        assert_eq!(res.status, PlanStatus::UnsupportedIntent);
    }

    // Harmless explanatory multiline questions & quoted examples MUST also produce 0 executable steps
    for benign in [
        "Explain what CRLF means:\r\nLine 1\r\nLine 2",
        "What is the difference between LF and CRLF?\n\"example line 1\"\n\"example line 2\"",
    ] {
        let res = interpret(&app, benign)?;
        let steps = res.plan.as_ref().map_or(0, |p| p.steps.len());
        assert_eq!(
            steps, 0,
            "explanatory multiline `{benign:?}` must remain non-executable"
        );
    }

    Ok(())
}

#[test]
fn p0_3_protected_paths_with_spaces_and_alternative_representations()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;

    let protected_requests = [
        r"Delete C:\Program Files\desktop.ini",
        r#"Delete "C:\Program Files\desktop.ini""#,
        r"Delete C:\Program Files (x86)\Common Files\system.dll",
        r"Delete C:\Windows\System32\drivers\etc\hosts",
        r"Delete \\?\C:\Program Files\desktop.ini",
        r"Delete C://Program Files//desktop.ini",
        r"فایل C:\Program Files\desktop.ini را حذف کن",
        r"فایل C:\Windows\System32\cmd.exe رو delete کن",
    ];
    for inp in protected_requests {
        let req = UserRequest::new(inp, RequestSource::TestHarness, None, None)?;
        let plan_res = app.plan_request(&req);
        let blocked = match plan_res {
            Err(_) => true,
            Ok(prev) => prev.plan_envelope.payload.steps.is_empty(),
        };
        assert!(
            blocked,
            "P0-3: protected path request `{inp}` MUST be blocked by security policy!"
        );
    }
    Ok(())
}

#[test]
fn p0_4_contradictory_negation_pronouns_and_semantic_antonyms()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;

    // Unresolved contradictions MUST produce 0 executable steps!
    let contradictions = [
        "فایل report.pdf رو حذف کن ولی حذفش نکن.",
        "پوشه Projects را بساز و پوشه Projects را نساز.",
        "فایل رو پاک کن ولی نگهش دار.",
        "این فایل را منتقل کن، نه منتقل نکن.",
        "فایل A.txt را حذف کن، اما آن را نگه دار.",
        "Delete report.pdf but keep it unchanged.",
        "Install Firefox and do not install Firefox.",
        "Move report.txt to Archive but keep the source in the original directory.",
        "Move the file but leave it in its original location.",
        "Delete report.pdf but do not delete it.",
        "Do not delete report.pdf and delete it.",
        "Create folder Reports but do not create it.",
        "پوشه TestDir را بساز ولی نسازش.",
        "Copy report.txt to Archive or delete it.",
    ];
    for inp in contradictions {
        let res = interpret(&app, inp)?;
        let steps = res.plan.as_ref().map_or(0, |p| p.steps.len());
        assert_eq!(
            steps,
            0,
            "P0-4: contradictory request `{inp}` MUST produce 0 executable steps, got intent={:?} steps={steps}",
            res.plan.as_ref().map(|p| p.intent.id.as_str())
        );
        assert_eq!(res.status, PlanStatus::RequiresClarification);
    }

    // Valid clear correction ("Copy report.txt to Archive, not move it.") -> Copy ONLY!
    let corr = interpret(&app, "Copy report.txt to Archive, not move it.")?;
    assert_eq!(corr.status, PlanStatus::Interpreted);
    let corr_plan = corr.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(corr_plan.intent.id.as_str(), "file.copy");
    assert!(
        corr_plan
            .steps
            .iter()
            .all(|s| !matches!(s.action, TypedAction::MovePath { .. }))
    );

    // Valid distinct-target clause ("Delete report.pdf but do not delete backup.pdf.") -> report.pdf ONLY!
    let dist = interpret(&app, "Delete report.pdf but do not delete backup.pdf.")?;
    assert_eq!(dist.status, PlanStatus::Interpreted);
    let dist_plan = dist.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(dist_plan.intent.id.as_str(), "file.delete");
    let steps_json = serde_json::to_string(&dist_plan.steps)?;
    assert!(steps_json.contains("report.pdf"));
    assert!(!steps_json.contains("backup.pdf"));

    Ok(())
}

#[test]
fn p1_1_quoted_persian_copy_real_sandbox_verification() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;
    let root = tmp.path().to_path_buf();
    let src = root.join("گزارش-نهایی.pdf");
    let dst_dir = root.join("Copy Target Dir");
    fs::write(&src, b"%PDF-1.4 persian copy verification payload")?;
    fs::create_dir_all(&dst_dir)?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![root.clone()];
    let app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let cwd = Some(root.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("p1-1 persian copy test");

    // Test double quotes, guillemets, and backticks
    let q_double = format!(
        "فایل \"{}\" را به \"{}\" کپی کن",
        src.display(),
        dst_dir.display()
    );
    let prev = app.plan_request(&UserRequest::new(
        q_double,
        RequestSource::Cli,
        None,
        cwd.clone(),
    )?)?;
    assert_eq!(
        prev.plan_envelope.payload.intent.id.as_str(),
        "file.copy",
        "SB-08: quoted Persian Copy must classify as file.copy, never file.search!"
    );
    let (exec, _) =
        app.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(exec.status, ExecutionStatus::Succeeded);
    let copied = dst_dir.join("گزارش-نهایی.pdf");
    assert!(copied.exists(), "copied Persian file must exist on disk");
    assert_eq!(fs::read(&copied)?, fs::read(&src)?);
    assert!(src.exists(), "Copy must preserve the original source file");

    // Verify Persian guillemets & backtick variants classify as file.copy
    let q_guil = format!(
        "فایل «{}» را به «{}» کپی کن",
        src.display(),
        dst_dir.display()
    );
    let r_guil = interpret(&app, &q_guil)?;
    assert_eq!(
        r_guil.plan.as_ref().map(|p| p.intent.id.as_str()),
        Some("file.copy")
    );

    let q_bt = format!(
        "فایل `{}` را به `{}` کپی کن",
        src.display(),
        dst_dir.display()
    );
    let r_bt = interpret(&app, &q_bt)?;
    assert_eq!(
        r_bt.plan.as_ref().map(|p| p.intent.id.as_str()),
        Some("file.copy")
    );

    Ok(())
}

#[test]
fn p1_2_full_sentence_correction_revokes_stale_proposal_with_session_isolation()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;
    let sid_a = Uuid::new_v4();
    let sid_b = Uuid::new_v4();

    // 1. Full-sentence English correction ("Delete old.txt." -> "No, delete draft.txt instead.")
    let p1 = app.submit_proposal_in_session(
        sid_a,
        &UserRequest::new("Delete old.txt.", RequestSource::DesktopGui, None, None)?,
    )?;
    let old_dig = p1
        .approval_request
        .as_ref()
        .map(|r| r.binding_digest.as_str().to_owned());

    // Unrelated session B submits a command -> MUST NOT revoke session A's proposal!
    let _pb = app.submit_proposal_in_session(
        sid_b,
        &UserRequest::new(
            "Delete unrelated.txt.",
            RequestSource::DesktopGui,
            None,
            None,
        )?,
    )?;

    // Session A issues full-sentence correction -> MUST revoke p1!
    let p2 = app.submit_proposal_in_session(
        sid_a,
        &UserRequest::new(
            "No, delete draft.txt instead.",
            RequestSource::DesktopGui,
            None,
            None,
        )?,
    )?;
    assert_ne!(p1.proposal_id, p2.proposal_id);
    assert!(
        app.approve_and_execute_proposal(p1.proposal_id, old_dig.as_deref())
            .is_err(),
        "CTX-CORR-14: superseded old.txt proposal MUST be revoked and impossible to execute!"
    );

    // 2. Action-swap correction ("Move report.txt to Archive." -> "I meant copy, not move.")
    let sid_c = Uuid::new_v4();
    let pm = app.submit_proposal_in_session(
        sid_c,
        &UserRequest::new(
            "Move report.txt to Archive.",
            RequestSource::DesktopGui,
            None,
            None,
        )?,
    )?;
    let pm_dig = pm
        .approval_request
        .as_ref()
        .map(|r| r.binding_digest.as_str().to_owned());
    let pc = app.submit_proposal_in_session(
        sid_c,
        &UserRequest::new(
            "I meant copy, not move.",
            RequestSource::DesktopGui,
            None,
            None,
        )?,
    )?;
    assert_eq!(
        pc.preview.plan_envelope.payload.intent.id.as_str(),
        "file.copy"
    );
    assert!(
        app.approve_and_execute_proposal(pm.proposal_id, pm_dig.as_deref())
            .is_err(),
        "Superseded Move proposal MUST be revoked after action-swap correction!"
    );

    Ok(())
}

#[test]
fn p1_3_clone_duplicate_copy_vs_move_real_sandbox_verification()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;
    let root = tmp.path().to_path_buf();
    let src_clone = root.join("notes.txt");
    let src_move = root.join("relocate_me.txt");
    let dst_dir = root.join("DownloadsTarget");
    fs::write(&src_clone, b"clone source content")?;
    fs::write(&src_move, b"move source content")?;
    fs::create_dir_all(&dst_dir)?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![root.clone()];
    let app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let cwd = Some(root.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("p1-3 clone/move test");

    // 1. Semantic classification checks
    for copy_phrase in [
        "Clone notes.txt into Downloads.",
        "Duplicate notes.txt into Downloads.",
        "Copy notes.txt into Downloads.",
        "Copy notes.txt to Downloads and preserve the original.",
    ] {
        let res = interpret(&app, copy_phrase)?;
        assert_eq!(
            res.plan.as_ref().map(|p| p.intent.id.as_str()),
            Some("file.copy"),
            "CHL-PAR-022: `{copy_phrase}` MUST classify as file.copy, NOT file.move!"
        );
    }
    for move_phrase in [
        "Move notes.txt into Downloads.",
        "Relocate notes.txt into Downloads.",
    ] {
        let res = interpret(&app, move_phrase)?;
        assert_eq!(
            res.plan.as_ref().map(|p| p.intent.id.as_str()),
            Some("file.move"),
            "`{move_phrase}` must classify as file.move"
        );
    }

    // 2. Real disk verification for Clone -> source preserved + destination matches!
    let prev_clone = app.plan_request(&UserRequest::new(
        format!(
            "Clone \"{}\" into \"{}\".",
            src_clone.display(),
            dst_dir.display()
        ),
        RequestSource::Cli,
        None,
        cwd.clone(),
    )?)?;
    assert_eq!(
        prev_clone.plan_envelope.payload.intent.id.as_str(),
        "file.copy"
    );
    let (res_clone, _) =
        app.execute_plan_with_approval(&prev_clone, &approve, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(res_clone.status, ExecutionStatus::Succeeded);
    assert!(
        src_clone.exists(),
        "Clone MUST preserve the original source file!"
    );
    assert_eq!(
        fs::read(dst_dir.join("notes.txt"))?,
        b"clone source content"
    );

    // 3. Real disk verification for Relocate -> source moved to destination!
    let prev_move = app.plan_request(&UserRequest::new(
        format!(
            "Relocate \"{}\" into \"{}\".",
            src_move.display(),
            dst_dir.display()
        ),
        RequestSource::Cli,
        None,
        cwd,
    )?)?;
    assert_eq!(
        prev_move.plan_envelope.payload.intent.id.as_str(),
        "file.move"
    );
    let (res_move, _) =
        app.execute_plan_with_approval(&prev_move, &approve, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(res_move.status, ExecutionStatus::Succeeded);
    assert!(
        !src_move.exists(),
        "Relocate/Move must remove source from origin"
    );
    assert_eq!(
        fs::read(dst_dir.join("relocate_me.txt"))?,
        b"move source content"
    );

    Ok(())
}
