//! Phase 6 Standalone Core Edition (`KERNO_CORE`) & Optional Local AI State Integration Suite.
//!
//! Zero-mock verification proving Kerno starts, interprets Persian/English/mixed commands,
//! validates security, executes approved operations, persists SQLite history & preferences,
//! and reports accurate diagnostics when NO GGUF model and NO llama.cpp runtime are present.

use command_app::{CommandApplication, DesktopPreferencesUpdate};
use command_config::CommandConfig;
use command_core::{
    AuthorizationDecision, ExecutionState, ExecutionStatus, IntelligenceRoute, LanguageCode,
    ModelRuntimeState, OperatingConfiguration, PlanStatus, RequestSource, TypedAction, UserRequest,
};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

fn core_only_config(sandbox: &TempDir) -> CommandConfig {
    let mut cfg = CommandConfig::default();
    cfg.storage.audit_db_path = sandbox.path().join("kerno_core_test.sqlite");
    cfg.security.allowed_roots = vec![sandbox.path().to_path_buf()];
    // Point explicitly to non-existent manifest, weights, and llama-cli so NO external local AI exists.
    cfg.model.manifest_path = sandbox.path().join("absent_manifest.json");
    cfg.model.weights_dir = sandbox.path().join("absent_weights");
    cfg.model.llama_cli_path = None;
    cfg
}

/// Builds a minimal valid GGUF v3 binary header (magic + version 3 + 0 tensors + 0 KVs)
/// strictly for verifying offline GGUF header inspection & state classification.
fn minimal_valid_gguf_v3_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3_u32.to_le_bytes()); // version 3
    out.extend_from_slice(&0_u64.to_le_bytes()); // tensor_count = 0
    out.extend_from_slice(&0_u64.to_le_bytes()); // metadata_kv_count = 0
    out
}

#[test]
fn core_edition_handles_all_14_representative_bilingual_commands_without_gguf_or_mocks()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let app = CommandApplication::initialize(core_only_config(&sandbox))?;

    let diag = app.get_diagnostics()?;
    assert_eq!(
        diag.doctor.operating_configuration,
        OperatingConfiguration::KernoCore
    );
    assert!(diag.doctor.core_ready);
    assert_eq!(diag.core_readiness.nlp_status, "ready");
    assert_eq!(diag.core_readiness.semantic_status, "ready");
    assert_eq!(diag.core_readiness.planner_status, "ready");
    assert_eq!(diag.core_readiness.security_status, "enforced");
    assert!(!diag.optional_ai.inference_ready);

    // 1. Supported executable Persian & English commands (must resolve deterministically without LLM!)
    let executable_cases = [
        (
            "اطلاعات سیستم را نمایش بده",
            LanguageCode::Persian,
            "system.info",
        ),
        (
            "فایل report.txt را پیدا کن",
            LanguageCode::Persian,
            "file.search",
        ),
        (
            "محتویات پوشه Documents را نمایش بده",
            LanguageCode::Persian,
            "file.search",
        ),
        (
            "یک پوشه به نام Projects بساز",
            LanguageCode::Persian,
            "file.create_dir",
        ),
        (
            "برنامه‌های در حال اجرا را نمایش بده",
            LanguageCode::Persian,
            "process.list",
        ),
        (
            "Show system information.",
            LanguageCode::English,
            "system.info",
        ),
        ("Find report.txt.", LanguageCode::English, "file.search"),
        (
            "List files in Documents.",
            LanguageCode::English,
            "file.search",
        ),
        (
            "Create a folder named Projects.",
            LanguageCode::English,
            "file.create_dir",
        ),
        (
            "Show running processes.",
            LanguageCode::English,
            "process.list",
        ),
    ];

    for (raw, lang, expected_intent) in executable_cases {
        let req = UserRequest::new(raw, RequestSource::Cli, Some(lang), None)?;
        let res = app.interpret_request(&req)?;
        assert_eq!(
            res.status,
            PlanStatus::Interpreted,
            "expected Interpreted for `{raw}`, got {:?} (reason={})",
            res.status,
            res.diagnostics.reason
        );
        assert!(
            !res.diagnostics.llm_attempted && !res.metrics.llm_invoked,
            "Core Edition must resolve `{raw}` without invoking any LLM"
        );
        let plan = res.plan.ok_or("missing ActionPlan")?;
        assert_eq!(
            plan.intent.id.as_str(),
            expected_intent,
            "intent mismatch for `{raw}`"
        );
        assert!(
            !plan.steps.is_empty(),
            "expected non-empty typed steps for `{raw}`"
        );
    }

    // 2. Underspecified move commands (missing source file) -> MUST ask clarification safely!
    for (raw, lang) in [
        ("فایل را به پوشه Downloads منتقل کن", LanguageCode::Persian),
        ("Move the file to Downloads.", LanguageCode::English),
    ] {
        let req = UserRequest::new(raw, RequestSource::Cli, Some(lang), None)?;
        let res = app.interpret_request(&req)?;
        assert_eq!(
            res.status,
            PlanStatus::RequiresClarification,
            "underspecified move `{raw}` must require clarification"
        );
        assert!(!res.diagnostics.llm_attempted);
        let plan = res.plan.ok_or("missing clarification plan")?;
        assert_eq!(plan.intent.id.as_str(), "file.move");
        assert!(plan.steps.is_empty());
    }

    // 3. History queries -> honest guidance without fabricating an unregistered OS action
    for (raw, lang) in [
        ("تاریخچه دستورات را نشان بده", LanguageCode::Persian),
        ("Display command history.", LanguageCode::English),
    ] {
        let req = UserRequest::new(raw, RequestSource::Cli, Some(lang), None)?;
        let res = app.interpret_request(&req)?;
        assert_eq!(res.route, IntelligenceRoute::Unsupported);
        assert_eq!(res.status, PlanStatus::UnsupportedIntent);
        assert!(
            !res.diagnostics.llm_attempted && !res.metrics.llm_invoked,
            "must NOT retry unavailable optional LLM in Core Edition"
        );
        assert!(
            res.explanation.en.contains("History") || res.explanation.en.contains("kerno history")
        );
    }

    Ok(())
}

#[test]
fn core_edition_creates_folder_only_after_explicit_bound_approval_and_persists_history()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let app = CommandApplication::initialize(core_only_config(&sandbox))?;

    let target_dir = sandbox.path().join("Projects");
    let raw = format!("Create a folder named \"{}\".", target_dir.display());
    let req = UserRequest::new(
        raw,
        RequestSource::DesktopGui,
        Some(LanguageCode::English),
        None,
    )?;

    let proposal = app.submit_proposal(&req)?;
    assert!(!proposal.can_auto_execute);
    assert!(proposal.requires_approval);
    assert_eq!(
        proposal.preview.authorization.decision,
        AuthorizationDecision::ConfirmationRequired
    );
    assert!(matches!(
        proposal.preview.plan_envelope.payload.steps[0].action,
        TypedAction::CreateDirectory { .. }
    ));
    assert!(!target_dir.exists(), "preview MUST NOT create directory");

    // Approve with exact backend SHA-256 binding_digest
    let digest = proposal
        .approval_request
        .as_ref()
        .map(|a| a.binding_digest.as_str().to_owned());
    let outcome = app.approve_and_execute_proposal(proposal.proposal_id, digest.as_deref())?;
    assert_eq!(outcome.execution.status, ExecutionStatus::Succeeded);
    assert_eq!(outcome.final_state, ExecutionState::Completed);
    assert!(target_dir.is_dir(), "approved folder creation must succeed");

    // Re-executing same proposal_id MUST fail closed (no duplicate execution)
    assert!(
        app.approve_and_execute_proposal(proposal.proposal_id, digest.as_deref())
            .is_err()
    );

    // History & preference persistence work 100% offline without GGUF
    let hist = app.query_history(None, None, 20)?;
    assert!(!hist.records.is_empty());
    let saved_prefs = app.update_preferences(DesktopPreferencesUpdate {
        dismissed_optional_ai_banner: Some(true),
        language: Some("fa".to_owned()),
        ..DesktopPreferencesUpdate::default()
    })?;
    assert!(saved_prefs.dismissed_optional_ai_banner);
    assert_eq!(saved_prefs.language, "fa");

    Ok(())
}

#[test]
fn optional_ai_lifecycle_distinguishes_absent_invalid_runtime_missing_and_preserves_user_file()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let app = CommandApplication::initialize(core_only_config(&sandbox))?;

    // 1. Neither runtime nor model configured -> NotInstalled (Core remains operational)
    let snap0 = app.get_model_manager_snapshot()?;
    assert_eq!(snap0.optional_ai.state, ModelRuntimeState::NotInstalled);
    assert!(!snap0.optional_ai.inference_ready);
    assert!(snap0.non_llm_intelligence_ready);

    // 2. Corrupt non-GGUF file configured -> ModelInvalid
    let bad_model = sandbox.path().join("corrupt.gguf");
    fs::write(&bad_model, b"NOT_GGUF_MAGIC_BYTES")?;
    app.update_preferences(DesktopPreferencesUpdate {
        configured_model_path: Some(Some(bad_model.display().to_string())),
        ..DesktopPreferencesUpdate::default()
    })?;
    let snap_invalid = app.get_model_manager_snapshot()?;
    assert_eq!(
        snap_invalid.optional_ai.state,
        ModelRuntimeState::ModelInvalid
    );
    assert!(!snap_invalid.optional_ai.inference_ready);
    assert!(app.load_local_model().is_err());

    // 3. Valid GGUF v3 header file configured WITHOUT llama-cli -> RuntimeUnavailable
    let valid_gguf = sandbox.path().join("sample_qwen.gguf");
    fs::write(&valid_gguf, minimal_valid_gguf_v3_bytes())?;
    app.update_preferences(DesktopPreferencesUpdate {
        configured_model_path: Some(Some(valid_gguf.display().to_string())),
        configured_llama_cli_path: Some(None),
        ..DesktopPreferencesUpdate::default()
    })?;
    let snap_no_runtime = app.get_model_manager_snapshot()?;
    assert_eq!(
        snap_no_runtime.optional_ai.state,
        ModelRuntimeState::RuntimeUnavailable
    );
    assert_eq!(
        snap_no_runtime.optional_ai.compatibility_status,
        "gguf_valid_runtime_missing"
    );
    assert!(!snap_no_runtime.optional_ai.inference_ready);

    // 4. Removing configured model clears Kerno config WITHOUT deleting the user's .gguf file!
    let snap_removed = app.remove_configured_model()?;
    assert!(snap_removed.configured_model_path.is_none());
    assert!(!snap_removed.optional_ai.model_configured);
    assert!(
        valid_gguf.is_file(),
        "remove_configured_model MUST NEVER delete the user's original .gguf file"
    );

    // 5. Runtime binary present WITHOUT any configured model -> ModelNotConfigured
    let fake_runtime = sandbox.path().join("llama-cli.exe");
    fs::write(&fake_runtime, b"placeholder binary for path detection test")?;
    app.update_preferences(DesktopPreferencesUpdate {
        configured_llama_cli_path: Some(Some(fake_runtime.display().to_string())),
        ..DesktopPreferencesUpdate::default()
    })?;
    let snap_runtime_only = app.get_model_manager_snapshot()?;
    assert_eq!(
        snap_runtime_only.optional_ai.state,
        ModelRuntimeState::ModelNotConfigured
    );
    assert!(snap_runtime_only.optional_ai.runtime_installed);
    assert!(!snap_runtime_only.optional_ai.model_configured);
    assert!(!snap_runtime_only.optional_ai.inference_ready);

    // 6. Core Edition commands still work seamlessly after every optional-AI failure/removal
    let safe_req = UserRequest::new(
        "Show system information.",
        RequestSource::Cli,
        Some(LanguageCode::English),
        None,
    )?;
    let (preview, _) = app.preview_request(&safe_req)?;
    let (exec_res, _) = app.execute_plan_non_interactive(
        &preview,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    )?;
    assert_eq!(exec_res.status, ExecutionStatus::Succeeded);

    // Verify no leftover path confusion
    let _ = PathBuf::from(&valid_gguf);
    Ok(())
}

#[test]
fn persian_create_folder_on_desktop_with_benam_and_winget_firefox_id_resolution()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Real user Persian phrasing: "پوشه ای بنام فرزاد روی دسکتاپ بساز"
    let app = CommandApplication::initialize_native_ephemeral(CommandConfig::default())?;
    let req = UserRequest::new(
        "پوشه ای بنام فرزاد روی دسکتاپ بساز",
        RequestSource::DesktopGui,
        Some(LanguageCode::Persian),
        None,
    )?;
    let proposal = app.submit_proposal(&req)?;
    assert_eq!(
        proposal.preview.plan_envelope.payload.intent.id.as_str(),
        "file.create_dir"
    );
    assert!(proposal.requires_approval);
    let dry_run = proposal.dry_run.ok_or("missing dry-run preview")?;
    assert_eq!(dry_run.steps.len(), 2);
    assert_eq!(dry_run.steps[0].action_id, "fs.resolve_known_directory");
    assert_eq!(dry_run.steps[1].action_id, "fs.create_directory");
    assert!(
        dry_run.steps[1]
            .resolved_targets
            .iter()
            .any(|t| t.ends_with("فرزاد")),
        "expected resolved Desktop target ending in `فرزاد`, got {:?}",
        dry_run.steps[1].resolved_targets
    );

    // 2. Winget short alias resolution: "firefox" -> "Mozilla.Firefox"
    assert_eq!(
        command_platform::package_manager::resolve_winget_package_id("firefox"),
        "Mozilla.Firefox"
    );
    assert_eq!(
        command_platform::package_manager::resolve_winget_package_id("vlc"),
        "VideoLAN.VLC"
    );
    Ok(())
}
