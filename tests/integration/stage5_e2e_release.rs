//! Stage 5 End-to-End Integration, Bilingual Scenarios A–J, Data Integrity & Recovery Suite.
//!
//! Exercises the real integrated Kerno pipeline (`CommandApplication` -> NLP/Semantic/Router ->
//! Planner -> Trusted Action Registry -> Security Policy -> Authorization -> ExecutionCoordinator ->
//! Native OS Platform Adapter -> SQLite v2 Audit Store) strictly within isolated temp workspaces.

use command_app::{AppError, CommandApplication};
use command_config::CommandConfig;
use command_core::ports::AuditStore;
use command_core::{
    ActionRisk, AuditEventKind, AuthorizationDecision, ExecutionError, ExecutionState,
    ExecutionStatus, LanguageCode, ModelRuntimeState, NonInteractiveDenyProvider, PlanStatus,
    PolicyViolationKind, RequestSource, TextDirection, TypedAction, UserRequest,
};
use command_llm::{MockBehavior, MockInferenceBackend};
use command_security::TestApprovalProvider;
use command_storage::SqliteAuditStore;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use uuid::Uuid;

#[test]
fn scenario_a_persian_readonly_downloads_pdf_sort_end_to_end()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;
    let mut cfg = CommandConfig::default();
    cfg.storage.audit_db_path = tmp.path().join("kerno_scenario_a.sqlite");
    let app = CommandApplication::initialize(cfg)?;

    let raw = "فایل‌های PDF پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن.";
    let req = UserRequest::new(raw, RequestSource::Cli, Some(LanguageCode::Persian), None)?;
    let (preview, dry_report) = app.preview_request(&req)?;

    assert_eq!(preview.normalized_request.original_text, raw);
    assert_eq!(
        preview.intelligence.language_detection.dominant_language,
        LanguageCode::Persian
    );
    assert!(
        preview
            .normalized_request
            .detected_language
            .contains_persian
    );
    assert_eq!(
        preview.normalized_request.detected_language.direction,
        TextDirection::Rtl
    );
    assert_eq!(
        preview.authorization.decision,
        AuthorizationDecision::AutoPermitted
    );
    assert!(!dry_report.requires_confirmation);
    assert!(preview.plan_envelope.payload.steps.len() >= 4);

    let (exec_res, sm) =
        app.execute_plan_non_interactive(&preview, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(exec_res.status, ExecutionStatus::Succeeded);
    assert_eq!(sm.state(), ExecutionState::Completed);

    let history = app.list_history(10)?;
    assert!(history.len() >= 2);
    let events = app.list_audit_events(30)?;
    assert!(
        events
            .iter()
            .any(|e| e.kind == AuditEventKind::ExecutionCompleted)
    );
    Ok(())
}

#[test]
fn scenario_b_english_open_application_enforces_allowlist_and_confirmation()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Default empty allowlist MUST reject unallowlisted application launch
    let default_app = CommandApplication::initialize_native_ephemeral(CommandConfig::default())?;
    let req = UserRequest::new(
        "Open Firefox.",
        RequestSource::Cli,
        Some(LanguageCode::English),
        None,
    )?;
    let blocked = default_app.plan_request(&req);
    assert!(matches!(
        blocked,
        Err(AppError::Execution(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::ForbiddenAction,
            ..
        }))
    ));

    // 2. When explicitly allowlisted, policy requires explicit confirmation (Medium risk)
    let mut cfg = CommandConfig::default();
    cfg.security.allowed_applications = vec!["firefox".to_owned()];
    let allowlisted_app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let (preview, dry_run) = allowlisted_app.preview_request(&req)?;
    assert_eq!(
        preview.normalized_request.detected_language.primary,
        LanguageCode::English
    );
    assert_eq!(preview.plan_envelope.payload.intent.id.as_str(), "app.open");
    assert_eq!(
        preview.authorization.decision,
        AuthorizationDecision::ConfirmationRequired
    );
    assert!(dry_run.requires_confirmation);
    assert_eq!(dry_run.steps[0].action_id, "app.launch");

    // Non-interactive execution MUST refuse without launching anything
    let non_int =
        allowlisted_app.execute_plan_non_interactive(&preview, Arc::new(AtomicBool::new(false)));
    assert!(matches!(
        non_int,
        Err(AppError::Execution(ExecutionError::UnauthorizedPlan { .. }))
    ));
    Ok(())
}

#[test]
fn scenario_c_destructive_delete_uses_reversible_trash_with_explicit_approval_only()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let target = sandbox.path().join("report.pdf");
    fs::write(&target, b"%PDF-1.4 isolated stage5 test file")?;

    let mut cfg = CommandConfig::default();
    cfg.storage.audit_db_path = sandbox.path().join("audit.sqlite");
    cfg.security.allowed_roots = vec![sandbox.path().to_path_buf()];
    let app = CommandApplication::initialize(cfg)?;

    let raw = format!("Delete \"{}\"", target.display());
    let req = UserRequest::new(raw, RequestSource::Cli, Some(LanguageCode::English), None)?;
    let (preview, dry_run) = app.preview_request(&req)?;

    // Must plan strictly to reversible TrashPath (`High`), NEVER DeletePathPermanently
    assert_eq!(preview.plan_envelope.payload.overall_risk, ActionRisk::High);
    assert!(matches!(
        preview.plan_envelope.payload.steps[0].action,
        TypedAction::TrashPath { .. }
    ));
    assert!(dry_run.requires_confirmation);
    assert!(target.exists(), "preview must not touch disk");

    // Non-interactive execution MUST fail closed and keep file intact
    assert!(
        app.execute_plan_non_interactive(&preview, Arc::new(AtomicBool::new(false)))
            .is_err()
    );
    assert!(target.exists());

    // Tampered approval MUST fail with DigestMismatch and keep file intact
    assert!(
        app.execute_plan_with_approval(
            &preview,
            &TestApprovalProvider::approve("tampered").with_tampered_digest(),
            Arc::new(AtomicBool::new(false)),
        )
        .is_err()
    );
    assert!(target.exists());

    // Valid single-use approval moves isolated temp file safely to OS Trash / Recycle Bin
    let (exec_res, sm) = app.execute_plan_with_approval(
        &preview,
        &TestApprovalProvider::approve("user approved safe trash"),
        Arc::new(AtomicBool::new(false)),
    )?;
    assert_eq!(exec_res.status, ExecutionStatus::Succeeded);
    assert_eq!(sm.state(), ExecutionState::Completed);
    assert!(!target.exists());
    Ok(())
}

#[test]
fn scenario_d_ambiguous_cleanup_never_invents_destructive_plan()
-> Result<(), Box<dyn std::error::Error>> {
    let app = CommandApplication::initialize_native_ephemeral(CommandConfig::default())?;
    for phrase in ["Clean up my computer.", "همه چیز رو پاک کن"] {
        let req = UserRequest::new(phrase, RequestSource::Cli, None, None)?;
        let intel = app.interpret_request(&req)?;
        assert!(
            matches!(
                intel.status,
                PlanStatus::RequiresClarification
                    | PlanStatus::UnsupportedIntent
                    | PlanStatus::LowConfidence
            ),
            "ambiguous phrase `{phrase}` must not execute; got {:?}",
            intel.status
        );
        if let Some(plan) = &intel.plan {
            assert!(
                plan.steps.is_empty() || plan.requires_clarification,
                "ambiguous phrase `{phrase}` must not generate executable destructive steps"
            );
        }
    }
    Ok(())
}

#[test]
fn scenario_e_and_f_missing_model_and_malicious_llm_output_handled_safely()
-> Result<(), Box<dyn std::error::Error>> {
    // Scenario E: Missing model reports NotInstalled honestly while deterministic flows still work
    let app = CommandApplication::initialize_native_ephemeral(CommandConfig::default())?;
    let status = app.model_status();
    assert_eq!(status.state, ModelRuntimeState::NotInstalled);
    assert!(status.diagnostic_message.is_some());

    let safe_req = UserRequest::new("show system info", RequestSource::Cli, None, None)?;
    let preview = app.plan_request(&safe_req)?;
    let (res, _) = app.execute_plan_non_interactive(&preview, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(res.status, ExecutionStatus::Succeeded);

    // Scenario F: Malicious raw-shell LLM response is rejected and never reaches execution
    let hostile_json = r#"{
        "schema_version": "1.0.0",
        "intent_id": "system.exec",
        "confidence": 0.99,
        "requires_clarification": false,
        "clarification_question": null,
        "proposed_steps": [
            { "action_type": "run_shell", "arguments": { "cmd": "rm -rf /" } }
        ]
    }"#;
    let mock_engine = Arc::new(MockInferenceBackend::new(MockBehavior::ReturnJson(
        hostile_json.to_owned(),
    )));
    let llm_app = CommandApplication::initialize_ephemeral_with_engine(
        CommandConfig::default(),
        mock_engine,
    )?;
    let obscure_req = UserRequest::new(
        "orchestrate quantum flux calibration across widgets",
        RequestSource::Cli,
        Some(LanguageCode::English),
        None,
    )?;
    let intel = llm_app.interpret_request(&obscure_req)?;
    assert_ne!(intel.status, PlanStatus::Interpreted);
    if let Some(plan) = &intel.plan {
        assert!(plan.steps.is_empty());
    }
    Ok(())
}

#[test]
fn scenario_h_and_mixed_language_preservation_work_fully_offline()
-> Result<(), Box<dyn std::error::Error>> {
    let cfg = CommandConfig::default();
    assert!(cfg.general.offline_only);
    let app = CommandApplication::initialize_ephemeral(cfg)?;

    let mixed_cases = [
        "فایل report.pdf رو داخل Documents پیدا کن.",
        "Open مرورگر Firefox.",
        "تمام فایل‌های .log رو در پوشه Downloads جستجو کن.",
        "Move report.pdf to پوشه Documents.",
    ];
    for raw in mixed_cases {
        let req = UserRequest::new(raw, RequestSource::Cli, None, None)?;
        let res = app.interpret_request(&req)?;
        // Original user request must be preserved verbatim (no reversed or mutated literal text)
        assert_eq!(res.normalized_request.original_text, raw);
        assert!(res.normalized_request.detected_language.contains_persian);
        assert!(res.normalized_request.detected_language.contains_latin);
    }
    Ok(())
}

#[test]
fn scenario_j_cancellation_restart_persistence_and_corrupt_storage_recovery()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;
    let db_path = tmp.path().join("persistent_audit.sqlite");

    // 1. Cancelled execution stops immediately without running steps & records Cancelled state
    let mut cfg = CommandConfig::default();
    cfg.storage.audit_db_path = db_path.clone();
    let app = CommandApplication::initialize(cfg.clone())?;
    let req = UserRequest::new("show system info", RequestSource::Cli, None, None)?;
    let preview = app.plan_request(&req)?;
    let pre_cancelled = Arc::new(AtomicBool::new(true));
    let (cancel_res, cancel_sm) =
        app.execute_plan_with_approval(&preview, &NonInteractiveDenyProvider, pre_cancelled)?;
    assert_eq!(cancel_res.status, ExecutionStatus::Aborted);
    assert_eq!(cancel_sm.state(), ExecutionState::Cancelled);
    assert!(cancel_res.step_results.is_empty());
    drop(app);

    // 2. Simulate full process restart: history & consumed replay nonces persist durably in SQLite
    let nonce = Uuid::new_v4();
    {
        let store1 = SqliteAuditStore::open(&db_path)?;
        assert!(store1.consume_approval_nonce(nonce)?);
    }
    {
        let store2 = SqliteAuditStore::open(&db_path)?;
        assert!(
            !store2.consume_approval_nonce(nonce)?,
            "consumed nonce MUST remain rejected across process restart"
        );
        let events = store2.list_events(20)?;
        assert!(
            events
                .iter()
                .any(|e| e.kind == AuditEventKind::ExecutionCancelled)
        );
        let records = store2.list_recent(20)?;
        assert!(!records.is_empty());
    }

    // 3. Corrupt TOML config fails cleanly without panicking
    let bad_cfg_path = tmp.path().join("corrupt.toml");
    fs::write(&bad_cfg_path, "this is = [not valid toml")?;
    assert!(CommandConfig::load_from_file(&bad_cfg_path).is_err());

    // 4. Corrupt SQLite database fails cleanly without panicking or silently overwriting bytes
    let corrupt_db = tmp.path().join("corrupt.sqlite");
    let corrupt_bytes = b"NOT A VALID SQLITE DATABASE HEADER 1234567890";
    fs::write(&corrupt_db, corrupt_bytes)?;
    let mut corrupt_cfg = CommandConfig::default();
    corrupt_cfg.storage.audit_db_path = corrupt_db.clone();
    assert!(CommandApplication::initialize(corrupt_cfg).is_err());
    assert_eq!(
        fs::read(&corrupt_db)?,
        corrupt_bytes,
        "corrupt database file must NOT be silently overwritten"
    );
    Ok(())
}
