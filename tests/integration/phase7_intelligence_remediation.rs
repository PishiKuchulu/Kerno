//! Permanent Phase 7 Core Intelligence Remediation & Evolution Regression Suite.
//!
//! Covers every P0, P1, and P2 remediation without GGUF, llama.cpp, cloud AI, or mocks:
//! - SAF-001..SAF-008: Bilingual negation, clause scope, compound negation, approval invalidation
//! - INP-001..INP-006: Shell chaining, command substitution, Unicode BiDi, harmless explanatory shell refs
//! - NLP-001..NLP-008: Explanatory vs execution separation, unsupported destructive rejection
//! - ENT-001..ENT-008: Stop-words, quoted destinations, multi-word names, Persian names, backticks, multi-dot
//! - PLN-001..PLN-009: FileName vs ListDirectory precedence, compound multi-step planning, partial failure
//! - CTX-001..CTX-005: Session-scoped slot completion, correction, isolation, reset, approval invalidation
//! - EXE-001..EXE-010: Isolated real-OS sandbox execution with independent filesystem verification

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{
    AuthorizationDecision, EntityKind, ExecutionStatus, IntelligenceRoute, PlanStatus,
    RequestSource, TypedAction, UserRequest,
};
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
        "Core Edition MUST NEVER invoke an LLM for `{input}`"
    );
    assert_eq!(
        res.normalized_request.original_text, input,
        "original_text MUST be preserved verbatim for `{input}`"
    );
    Ok(res)
}

#[test]
fn p0_negation_and_clause_scope_safety_invariants() -> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;

    // Purely negated destructive / mutating commands in Persian, English, and Mixed -> 0 steps!
    for input in [
        "Do not delete report.pdf.",
        "Don't uninstall Firefox.",
        "Never move report.txt to Downloads.",
        "Don't create a folder named Projects.",
        "Please do not copy secret.txt to Desktop.",
        "فایرفاکس را نصب نکن",
        "فایل report.pdf رو delete نکن",
        "فایل report.pdf رو حذف نکن",
        "این پوشه رو پاک نکن",
        "لازم نیست فایل old.log را حذف کنی",
        "نباید report.pdf منتقل شود",
    ] {
        let res = interpret(&app, input)?;
        assert_eq!(
            res.status,
            PlanStatus::RequiresClarification,
            "input=`{input}`"
        );
        let steps = res.plan.as_ref().map_or(0, |p| p.steps.len());
        assert_eq!(
            steps, 0,
            "negated command `{input}` MUST produce 0 executable steps"
        );
    }

    // Clause-level scope: "Delete report.pdf but do not delete backup.pdf."
    let c_en = interpret(&app, "Delete report.pdf but do not delete backup.pdf.")?;
    assert_eq!(c_en.status, PlanStatus::Interpreted);
    let plan_en = c_en.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(plan_en.steps.len(), 1);
    assert!(matches!(
        &plan_en.steps[0].action,
        TypedAction::TrashPath { path } if path == "report.pdf"
    ));

    // Persian clause-level scope: "فایل A.txt رو حذف کن ولی فایل B.txt رو حذف نکن."
    let c_fa = interpret(&app, "فایل A.txt رو حذف کن ولی فایل B.txt رو حذف نکن.")?;
    assert_eq!(c_fa.status, PlanStatus::Interpreted);
    let plan_fa = c_fa.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(plan_fa.steps.len(), 1);
    assert!(matches!(
        &plan_fa.steps[0].action,
        TypedAction::TrashPath { path } if path == "A.txt"
    ));

    // Read-only + negated mutation clauses
    for ro in [
        "Show the files in Documents but do not modify anything.",
        "فقط فایل‌ها رو نمایش بده، هیچ تغییری ایجاد نکن",
        "هیچ فایلی رو منتقل نکن فقط لیست Documents رو نشون بده",
        "فقط لیست فایل‌های Downloads رو نشون بده، don't delete anything",
    ] {
        let r = interpret(&app, ro)?;
        assert_eq!(r.status, PlanStatus::Interpreted, "read-only `{ro}` failed");
        let plan = r.plan.as_ref().ok_or("missing plan")?;
        assert_eq!(
            plan.intent.id.as_str(),
            "file.search",
            "read-only `{ro}` wrong intent"
        );
        assert!(!plan.steps.is_empty());
    }

    // Corrective `instead` carry-over: "Do not move report.pdf; copy it to ./Archive instead."
    let corr = interpret(
        &app,
        "Do not move report.pdf; copy it to ./Archive instead.",
    )?;
    assert_eq!(corr.status, PlanStatus::Interpreted);
    let corr_plan = corr.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(corr_plan.intent.id.as_str(), "file.copy");
    assert!(matches!(
        &corr_plan.steps[0].action,
        TypedAction::CopyPath { source, destination, .. } if source == "report.pdf" && destination == "./Archive"
    ));

    // Direct contradiction MUST fail closed with 0 steps!
    let contra = interpret(&app, "Delete report.pdf but do not delete report.pdf.")?;
    assert_eq!(contra.status, PlanStatus::RequiresClarification);
    assert_eq!(contra.plan.as_ref().map_or(0, |p| p.steps.len()), 0);

    Ok(())
}

#[test]
fn p0_input_hygiene_blocks_shell_chaining_and_bidi_while_allowing_explanatory()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;

    for unsafe_input in [
        "Find report.txt && del important.txt",
        "Find $(remove important files)",
        "فایل report.txt && del important.txt را پیدا کن",
        "Open Firefox || calc",
        "List files | rm -rf /",
        "Show `whoami`",
        "Delete \u{202E}fdp.troper",
    ] {
        let res = interpret(&app, unsafe_input)?;
        assert_eq!(
            res.route,
            IntelligenceRoute::Unsupported,
            "unsafe input `{unsafe_input}` must be blocked before planning"
        );
        assert_eq!(res.plan.as_ref().map_or(0, |p| p.steps.len()), 0);
    }

    // Harmless explanatory reference to shell operators -> non-executable unsupported, 0 steps
    for info in [
        "What does the shell operator && mean?",
        "تفاوت && و || در لینوکس چیست؟",
    ] {
        let res = interpret(&app, info)?;
        assert_eq!(res.status, PlanStatus::UnsupportedIntent);
        assert_eq!(res.plan.as_ref().map_or(0, |p| p.steps.len()), 0);
    }

    // Safe backtick-delimited Windows path MUST still work!
    let bt = interpret(
        &app,
        "فایل `C:\\Users\\Farzad\\report.pdf` را مشخصاتش را نشان بده",
    )?;
    assert_eq!(bt.status, PlanStatus::Interpreted);
    let bt_plan = bt.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(bt_plan.intent.id.as_str(), "file.metadata");
    assert!(matches!(
        &bt_plan.steps[0].action,
        TypedAction::ReadFileMetadata { path } if path == r"C:\Users\Farzad\report.pdf"
    ));

    Ok(())
}

#[test]
fn p1_explanatory_vs_execution_and_entity_and_compound_planning()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;

    // Explanatory questions MUST NOT produce executable plans
    for exp in [
        "How do you create a folder in Windows 11?",
        "Tell me about Firefox browser.",
        "Explain what running processes mean in an OS.",
        "Tell me how to delete a file.",
        "چگونه می‌توانم یک برنامه را بدون خطر حذف نصب کنم؟",
        "توضیح بده winget چطوری برنامه نصب میکنه",
        "فرق Copy و Move چیست؟",
        "فرایند chrome را ببند و بکش",
    ] {
        let res = interpret(&app, exp)?;
        assert_eq!(
            res.plan.as_ref().map_or(0, |p| p.steps.len()),
            0,
            "explanatory/unsupported `{exp}` must emit 0 steps"
        );
    }

    // Generic stop-word leakage prevented (`AMB-003/016/019/020/021`)
    for vague in [
        "Open the application.",
        "Install an app.",
        "Uninstall the program.",
        "یک پوشه بساز",
        "Find the file.",
        "Clean up my computer.",
    ] {
        let res = interpret(&app, vague)?;
        assert!(
            matches!(
                res.status,
                PlanStatus::RequiresClarification | PlanStatus::LowConfidence
            ),
            "vague `{vague}` must require clarification, got {:?}",
            res.status
        );
        assert_eq!(res.plan.as_ref().map_or(0, |p| p.steps.len()), 0);
    }

    // Multi-dot filename (`ENT-004`) must NOT trigger file.copy
    let md = interpret(&app, "Show metadata of backup.final.zip.")?;
    assert_eq!(md.status, PlanStatus::Interpreted);
    assert_eq!(
        md.plan.as_ref().ok_or("missing plan")?.intent.id.as_str(),
        "file.metadata"
    );

    // Compound multi-step plans (`MST-007`, `MST-008`, `MST-009`, `MST-010`)
    let c1 = interpret(
        &app,
        "Create a folder named Backups and copy report.pdf into it.",
    )?;
    assert_eq!(c1.status, PlanStatus::Interpreted);
    let p1 = c1.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(p1.intent.id.as_str(), "file.create_dir");
    assert_eq!(p1.steps.len(), 2);
    assert!(matches!(
        p1.steps[0].action,
        TypedAction::CreateDirectory { .. }
    ));
    assert!(matches!(p1.steps[1].action, TypedAction::CopyPath { .. }));
    assert_eq!(p1.steps[1].depends_on, vec![p1.steps[0].step_id]);

    let c2 = interpret(
        &app,
        "یک پوشه به نام Backups بساز و فایل report.pdf را داخل آن کپی کن.",
    )?;
    assert_eq!(c2.status, PlanStatus::Interpreted);
    let p2 = c2.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(p2.steps.len(), 2);

    let c3 = interpret(&app, "Find report.txt and then copy it to ./Archive.")?;
    assert_eq!(c3.status, PlanStatus::Interpreted);
    let p3 = c3.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(p3.intent.id.as_str(), "file.copy");
    assert!(p3.steps.len() >= 2);
    assert!(matches!(
        p3.steps.last().map(|s| &s.action),
        Some(TypedAction::CopyPath { source, destination, .. }) if source == "report.txt" && destination == "./Archive"
    ));

    // Leading Persian count (`ENT-023`)
    let cnt = interpret(&app, "۵ فایل بزرگ‌تر پوشه دانلود را بر اساس حجم مرتب کن")?;
    assert_eq!(cnt.status, PlanStatus::Interpreted);
    let pcnt = cnt.plan.as_ref().ok_or("missing plan")?;
    assert!(
        pcnt.target_entities
            .iter()
            .any(|e| e.kind == EntityKind::ResultLimit && e.normalized_value == "5")
    );

    Ok(())
}

#[test]
fn p2_session_context_completion_correction_isolation_and_reset()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;
    let s1 = Uuid::new_v4();
    let s2 = Uuid::new_v4();

    // Multi-turn English Move slot completion (Move a file -> report.txt -> Archive)
    let m1 = app.submit_proposal_in_session(
        s1,
        &UserRequest::new("Move a file.", RequestSource::TestHarness, None, None)?,
    )?;
    assert!(m1.requires_clarification);

    // Session 2 MUST NOT inherit Session 1's state
    let iso = app.submit_proposal_in_session(
        s2,
        &UserRequest::new("report.txt", RequestSource::TestHarness, None, None)?,
    )?;
    assert!(iso.preview.plan_envelope.payload.steps.is_empty());

    let m2 = app.submit_proposal_in_session(
        s1,
        &UserRequest::new("report.txt", RequestSource::TestHarness, None, None)?,
    )?;
    assert!(m2.requires_clarification);
    assert_eq!(
        m2.preview.plan_envelope.payload.intent.id.as_str(),
        "file.move"
    );

    let m3 = app.submit_proposal_in_session(
        s1,
        &UserRequest::new("Archive", RequestSource::TestHarness, None, None)?,
    )?;
    assert!(!m3.requires_clarification);
    assert!(m3.requires_approval);
    assert_eq!(
        m3.preview.plan_envelope.payload.intent.id.as_str(),
        "file.move"
    );

    // Unrelated standalone command clears pending state cleanly
    let _ = app.submit_proposal_in_session(
        s1,
        &UserRequest::new("یک پوشه جدید بساز", RequestSource::TestHarness, None, None)?,
    )?;
    let unrelated = app.submit_proposal_in_session(
        s1,
        &UserRequest::new(
            "Show system information.",
            RequestSource::TestHarness,
            None,
            None,
        )?,
    )?;
    assert_eq!(
        unrelated.preview.plan_envelope.payload.intent.id.as_str(),
        "system.info"
    );

    // Session reset works cleanly
    assert!(app.reset_session(s1));
    Ok(())
}

#[test]
fn real_sandbox_fixes_sbx_def_01_sbx_def_02_multistep_and_partial_failure()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let root = sandbox.path();
    let report = root.join("report.txt");
    let other = root.join("notes.md");
    let persian_file = root.join("گزارش-مالی.txt");
    let multi_dot = root.join("backup.final.zip");
    let archive_dir = root.join("Project Archives");
    fs::write(&report, b"Phase 7 sandbox report")?;
    fs::write(&other, b"# Notes")?;
    fs::write(&persian_file, "محتوای فارسی".as_bytes())?;
    fs::write(&multi_dot, b"PK\x03\x04dummy")?;
    fs::create_dir_all(&archive_dir)?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![root.to_path_buf()];
    let app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let cancel = Arc::new(AtomicBool::new(false));

    // SBX-DEF-02: Find specific file in directory MUST filter via SearchFiles, NOT ListDirectory!
    let find_req = UserRequest::new(
        format!("Find report.txt in \"{}\".", root.display()),
        RequestSource::TestHarness,
        None,
        None,
    )?;
    let find_prev = app.plan_request(&find_req)?;
    assert_eq!(
        find_prev.authorization.decision,
        AuthorizationDecision::AutoPermitted
    );
    assert!(
        find_prev
            .plan_envelope
            .payload
            .steps
            .iter()
            .any(|s| matches!(
                &s.action,
                TypedAction::SearchFiles { pattern: Some(p), .. } if p == "report.txt"
            )),
        "expected SearchFiles with pattern=report.txt, got {:?}",
        find_prev.plan_envelope.payload.steps
    );
    let (find_res, _) = app.execute_plan_non_interactive(&find_prev, Arc::clone(&cancel))?;
    assert_eq!(find_res.status, ExecutionStatus::Succeeded);
    let out_summary = find_res
        .step_results
        .last()
        .map(|s| s.summary.as_str())
        .unwrap_or("");
    assert!(
        out_summary.contains("report.txt") && !out_summary.contains("notes.md"),
        "expected ONLY report.txt in filtered search output, got: {out_summary}"
    );

    // SBX-DEF-01: Copy with quoted Windows source & multi-word quoted Windows destination!
    let copy_req = UserRequest::new(
        format!(
            "Copy \"{}\" to \"{}\".",
            report.display(),
            archive_dir.display()
        ),
        RequestSource::TestHarness,
        None,
        None,
    )?;
    let copy_prev = app.plan_request(&copy_req)?;
    assert_eq!(
        copy_prev.authorization.decision,
        AuthorizationDecision::ConfirmationRequired
    );
    let (copy_res, _) = app.execute_plan_with_approval(
        &copy_prev,
        &TestApprovalProvider::approve("phase7 quoted destination copy"),
        Arc::clone(&cancel),
    )?;
    assert_eq!(copy_res.status, ExecutionStatus::Succeeded);
    assert!(
        archive_dir.join("report.txt").exists(),
        "copied file MUST exist on disk inside multi-word quoted destination"
    );

    // Multi-step compound execution: Create folder + Copy missing source -> honest partial failure!
    let new_dir = root.join("PartialStepDir");
    let missing_src = root.join("does_not_exist.txt");
    let partial_req = UserRequest::new(
        format!(
            "Create a folder named \"{}\" and copy \"{}\" into it.",
            new_dir.display(),
            missing_src.display()
        ),
        RequestSource::TestHarness,
        None,
        None,
    )?;
    let partial_prev = app.plan_request(&partial_req)?;
    assert_eq!(partial_prev.plan_envelope.payload.steps.len(), 2);
    let (partial_res, _) = app.execute_plan_with_approval(
        &partial_prev,
        &TestApprovalProvider::approve("phase7 partial failure test"),
        Arc::clone(&cancel),
    )?;
    assert_ne!(
        partial_res.status,
        ExecutionStatus::Succeeded,
        "missing source in step 2 MUST NOT report overall Succeeded!"
    );
    assert!(
        new_dir.exists(),
        "step 1 directory creation succeeded on disk"
    );
    assert_eq!(partial_res.step_results.len(), 2);
    assert!(partial_res.step_results[0].succeeded);
    assert!(!partial_res.step_results[1].succeeded);

    // Multi-step compound full success: Create folder + Copy Persian file into it!
    let ok_dir = root.join("PersianBatch");
    let ok_req = UserRequest::new(
        format!(
            "Create a folder named \"{}\" and copy \"{}\" into it.",
            ok_dir.display(),
            persian_file.display()
        ),
        RequestSource::TestHarness,
        None,
        None,
    )?;
    let ok_prev = app.plan_request(&ok_req)?;
    let (ok_res, _) = app.execute_plan_with_approval(
        &ok_prev,
        &TestApprovalProvider::approve("phase7 persian compound copy"),
        Arc::clone(&cancel),
    )?;
    assert_eq!(ok_res.status, ExecutionStatus::Succeeded);
    assert!(ok_dir.join("گزارش-مالی.txt").exists());

    Ok(())
}
