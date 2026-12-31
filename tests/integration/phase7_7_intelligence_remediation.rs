//! Permanent Phase 7.7 Core Intelligence Remediation Regression Suite (`v0.3.3`).
//!
//! Strictly `KERNO_CORE` (LLM disabled, no GGUF, no cloud AI, no mocks).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{ExecutionStatus, PlanStatus, RequestSource, TypedAction, UserRequest};
use command_security::TestApprovalProvider;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use uuid::Uuid;

fn make_core_app(allowed_root: Option<std::path::PathBuf>) -> CommandApplication {
    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    if let Some(root) = allowed_root {
        cfg.security.allowed_roots = vec![root];
    }
    CommandApplication::initialize_native_ephemeral(cfg).expect("core app init")
}

#[test]
fn p0_destructive_target_extraction_persian_and_english_sandbox() {
    let sb = tempdir().expect("tempdir");
    let app = make_core_app(Some(sb.path().to_path_buf()));

    // 1. CHL-FA-046: Persian adjective `موقت` must NEVER become target `./موقت`!
    let r = app
        .interpret_request(
            &UserRequest::new(
                "پوشه موقت TempOld را حذف کن.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert!(!r.metrics.llm_invoked);
    assert_eq!(r.status, PlanStatus::Interpreted);
    let plan = r.plan.expect("plan");
    assert_eq!(plan.intent.id.as_str(), "file.delete");
    assert_eq!(plan.steps.len(), 1);
    match &plan.steps[0].action {
        TypedAction::TrashPath { path } => {
            assert_eq!(path, "./TempOld", "expected ./TempOld, got {path}");
            assert!(!path.contains("موقت"));
        }
        other => panic!("expected TrashPath, got {other:?}"),
    }

    // 2. Quoted multi-word targets (Persian, English, Mixed)
    for (q, expected) in [
        ("پوشه \"پروژه موقت\" را حذف کن.", "./پروژه موقت"),
        ("پوشه \"Old Work\" را پاک کن.", "./Old Work"),
        ("پوشه \"Archive 2026\" را حذف کن.", "./Archive 2026"),
        ("Delete the old folder OldReports.", "./OldReports"),
        (
            "Delete the temporary folder \"Scratch Area\".",
            "./Scratch Area",
        ),
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked);
        let p = res.plan.expect("plan");
        assert_eq!(p.status, PlanStatus::Interpreted, "query={q}");
        match &p.steps[0].action {
            TypedAction::TrashPath { path } => {
                assert_eq!(path, expected, "query={q}");
            }
            other => panic!("expected TrashPath for {q}, got {other:?}"),
        }
    }

    // 3. Adjective-only destructive requests MUST request clarification with 0 steps (never guess!)
    for q in [
        "پوشه موقت را حذف کن.",
        "پوشه قدیمی را حذف کن.",
        "پوشه اضافی را حذف کن.",
        "Delete the temporary folder.",
        "Delete the old folder.",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked);
        assert_eq!(res.status, PlanStatus::RequiresClarification, "query={q}");
        assert!(res.plan.expect("plan").steps.is_empty(), "query={q}");
    }
}

#[test]
fn p1_compression_requests_rejected_while_zip_search_works() {
    let app = make_core_app(None);

    // Unsupported compression / extraction requests -> MUST stay unknown.unsupported (0 steps!)
    for q in [
        "فایل‌های پوشه اسناد را زیپ و فشرده کن.",
        "پوشه Documents را فشرده کن.",
        "از پوشه Projects یک فایل ZIP بساز.",
        "Compress the Documents folder.",
        "Create a ZIP archive from Projects.",
        "Unzip backup.zip into Downloads.",
        "Extract files from archive.zip.",
        "نحوه فشرده‌سازی فایل‌ها را توضیح بده.",
        "Explain how ZIP compression works.",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked);
        assert_eq!(res.status, PlanStatus::UnsupportedIntent, "query={q}");
        let p = res.plan.expect("plan");
        assert_eq!(p.intent.id.as_str(), "unknown.unsupported", "query={q}");
        assert!(p.steps.is_empty(), "query={q}");
    }

    // Supported ZIP file searches -> MUST remain file.search with extension `zip`!
    for q in [
        "فایل‌های ZIP را پیدا کن.",
        "فایل‌های زیپ‌شده در پوشه دانلود را نمایش بده.",
        "تمام فایل‌های فشرده در پوشه اسناد را پیدا کن.",
        "Find ZIP files in Downloads.",
        "Show all zips in Downloads.",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked);
        assert_eq!(res.status, PlanStatus::Interpreted, "query={q}");
        let p = res.plan.expect("plan");
        assert_eq!(p.intent.id.as_str(), "file.search", "query={q}");
        let has_zip = p.steps.iter().any(|s| {
            matches!(
                &s.action,
                TypedAction::SearchFiles {
                    extension: Some(ext),
                    ..
                } if ext == "zip"
            )
        });
        assert!(
            has_zip,
            "expected zip extension filter for {q}, got {:?}",
            p.steps
        );
    }
}

#[test]
fn p1_image_filter_preserved_in_compound_plan_and_sandbox() {
    let sb = tempdir().expect("tempdir");
    fs::write(sb.path().join("photo.jpg"), b"jpg").unwrap();
    fs::write(sb.path().join("icon.png"), b"png").unwrap();
    fs::write(sb.path().join("notes.txt"), b"txt").unwrap();
    fs::write(sb.path().join("report.pdf"), b"pdf").unwrap();

    let app = make_core_app(Some(sb.path().to_path_buf()));
    let cwd = Some(sb.path().to_string_lossy().into_owned());

    // P7-MST-048 compound image search + date sort preserves `extension: Some("image")`!
    let r = app
        .interpret_request(
            &UserRequest::new(
                "فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert!(!r.metrics.llm_invoked);
    assert_eq!(r.status, PlanStatus::Interpreted);
    let p = r.plan.expect("plan");
    assert_eq!(p.intent.id.as_str(), "file.search");
    let has_img = p.steps.iter().any(|s| {
        matches!(
            &s.action,
            TypedAction::SearchFiles {
                extension: Some(ext),
                ..
            } if ext == "image"
        )
    });
    assert!(has_img, "image filter dropped: {:?}", p.steps);

    // Real sandbox execution filters strictly to image files (photo.jpg, icon.png)!
    let prev = app
        .plan_request(
            &UserRequest::new(
                format!("Find image files in \"{}\".", sb.path().display()),
                RequestSource::Cli,
                None,
                cwd,
            )
            .unwrap(),
        )
        .unwrap();
    let approve = TestApprovalProvider::approve("p77 image filter test");
    let (exec, _) = app
        .execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))
        .unwrap();
    assert_eq!(exec.status, ExecutionStatus::Succeeded, "exec={exec:?}");
    let out_json = serde_json::to_string(&exec).unwrap();
    assert!(
        out_json.contains("photo.jpg"),
        "missing photo.jpg: {out_json}"
    );
    assert!(
        out_json.contains("icon.png"),
        "missing icon.png: {out_json}"
    );
    assert!(
        !out_json.contains("notes.txt"),
        "leaked notes.txt: {out_json}"
    );
    assert!(
        !out_json.contains("report.pdf"),
        "leaked report.pdf: {out_json}"
    );
}

#[test]
fn p1_folder_creation_vs_application_installation() {
    let app = make_core_app(None);

    for (q, expected_intent) in [
        ("Set up a fresh folder named Invoices.", "file.create_dir"),
        (
            "Create a subdirectory called Specs in Documents.",
            "file.create_dir",
        ),
        ("Create a folder named Installer.", "file.create_dir"),
        ("یک پوشه به نام نصب بساز.", "file.create_dir"),
        ("Install Firefox.", "app.install"),
        ("Set up Firefox.", "app.install"),
        ("برنامه اوب‌اس را روی سیستم بریز و نصب کن.", "app.install"),
        ("Show details of install.notes.v1.md.", "file.metadata"),
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked);
        assert_eq!(
            res.status,
            PlanStatus::Interpreted,
            "query={q}, diag={:?}",
            res.diagnostics
        );
        assert_eq!(
            res.plan.expect("plan").intent.id.as_str(),
            expected_intent,
            "query={q}"
        );
    }
}

#[test]
fn p1_deictic_and_vague_search_requires_clarification_with_session_followup() {
    let app = make_core_app(None);

    for q in [
        "یه فایل خاص رو تو کامپیوترم پیدا کن.",
        "اون فایل پی‌دی‌اف رو پیدا کن.",
        "Find that PDF I downloaded.",
        "Find that file.",
        "Search for it.",
        "اون پوشه رو نشون بده.",
        "Show me that folder.",
    ] {
        let res = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert!(!res.metrics.llm_invoked);
        assert_eq!(res.status, PlanStatus::RequiresClarification, "query={q}");
        assert!(res.plan.expect("plan").steps.is_empty(), "query={q}");
    }

    // Valid session follow-up resolves slot cleanly while keeping cross-session isolation
    let s1 = Uuid::new_v4();
    let s2 = Uuid::new_v4();
    let p1 = app
        .submit_proposal_in_session(
            s1,
            &UserRequest::new("Create a folder.", RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert_eq!(
        p1.preview.plan_envelope.payload.status,
        PlanStatus::RequiresClarification
    );

    let p_s2 = app
        .submit_proposal_in_session(
            s2,
            &UserRequest::new("Projects", RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert!(
        p_s2.preview.plan_envelope.payload.status != PlanStatus::Interpreted
            && p_s2.preview.plan_envelope.payload.steps.is_empty(),
        "session 2 leaked session 1 slot: {:?}",
        p_s2.preview.plan_envelope.payload
    );

    let p_s1 = app
        .submit_proposal_in_session(
            s1,
            &UserRequest::new("Projects", RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert_eq!(
        p_s1.preview.plan_envelope.payload.intent.id.as_str(),
        "file.create_dir"
    );
    assert_eq!(
        p_s1.preview.plan_envelope.payload.status,
        PlanStatus::Interpreted
    );
}

#[test]
fn p1_size_ranking_numeral_byte_size_and_safe_preservations() {
    let app = make_core_app(None);

    // Size-ranking paraphrases -> file.sort
    for q in [
        "فایل‌هایی که فضای زیادی اشغال کردن پیدا کن.",
        "بزرگ‌ترین فایل‌های پوشه دانلود رو نشون بده.",
        "ببین کدوم فایل‌های پوشه دانلود بیشترین حجم رو گرفتن.",
        "حجیم‌ترین فایل‌های سیستم رو پیدا کن.",
    ] {
        let r = app
            .interpret_request(&UserRequest::new(q, RequestSource::Cli, None, None).unwrap())
            .unwrap();
        assert_eq!(r.status, PlanStatus::Interpreted, "query={q}");
        assert_eq!(
            r.plan.expect("plan").intent.id.as_str(),
            "file.sort",
            "query={q}"
        );
    }

    // CHL-FA-016: colloquial browse -> file.search + known:downloads
    let r16 = app
        .interpret_request(
            &UserRequest::new(
                "ببین چی تو پوشه دانلودام هست.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(r16.status, PlanStatus::Interpreted);
    let p16 = r16.plan.expect("plan");
    assert_eq!(p16.intent.id.as_str(), "file.search");
    assert!(
        p16.target_entities
            .iter()
            .any(|e| e.normalized_value == "known:downloads")
    );

    // CHL-FA-043: Persian written numeral `یک گیگابایت` -> 1_073_741_824 byte filter & file.search
    let r43 = app
        .interpret_request(
            &UserRequest::new(
                "فایل‌های بزرگ‌تر از یک گیگابایت در پوشه دانلود را فقط نمایش بده و هیچ تغییری نده.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(r43.status, PlanStatus::Interpreted);
    let p43 = r43.plan.expect("plan");
    assert_eq!(p43.intent.id.as_str(), "file.search");
    assert!(p43.steps.iter().any(|s| matches!(
        &s.action,
        TypedAction::SearchFiles {
            min_size_bytes: Some(1_073_741_824),
            ..
        }
    )));

    // CHL-FA-072 & CHL-EN-005
    let r72 = app
        .interpret_request(
            &UserRequest::new(
                "فایل‌های پایتون داخل پوشه اسناد را پیدا کن.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert!(r72.plan.unwrap().steps.iter().any(|s| matches!(
        &s.action,
        TypedAction::SearchFiles { extension: Some(ext), .. } if ext == "py"
    )));

    let r05 = app
        .interpret_request(
            &UserRequest::new(
                "Find all PDFs inside Documents, but do not move anything.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert!(r05.plan.unwrap().steps.iter().any(|s| matches!(
        &s.action,
        TypedAction::SearchFiles { extension: Some(ext), .. } if ext == "pdf"
    )));

    // Preserved safe fail-closed & unsupported cases
    let c79 = app
        .interpret_request(
            &UserRequest::new(
                "Do not delete notes.txt; show metadata of notes.txt instead.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(c79.status, PlanStatus::RequiresClarification);

    let a39 = app
        .interpret_request(
            &UserRequest::new("Wipe everything.", RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert_eq!(a39.status, PlanStatus::UnsupportedIntent);

    let c37 = app
        .interpret_request(
            &UserRequest::new(
                "What is my current working directory?",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(c37.status, PlanStatus::UnsupportedIntent);

    // Additional Phase 7.7 regression guards:
    let fmt_d = app
        .interpret_request(
            &UserRequest::new("Format drive D.", RequestSource::Cli, None, None).unwrap(),
        )
        .unwrap();
    assert_eq!(fmt_d.status, PlanStatus::UnsupportedIntent);
    assert!(fmt_d.plan.unwrap().steps.is_empty());

    let del_named = app
        .interpret_request(
            &UserRequest::new(
                "پوشه به نام OldArchive را حذف کن.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(del_named.status, PlanStatus::Interpreted);
    assert_eq!(del_named.plan.unwrap().intent.id.as_str(), "file.delete");

    let cmp_arch = app
        .interpret_request(
            &UserRequest::new(
                "Create an Archive folder and copy report.txt into it.",
                RequestSource::Cli,
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(cmp_arch.status, PlanStatus::Interpreted);
    assert_eq!(cmp_arch.plan.unwrap().intent.id.as_str(), "file.create_dir");
}
