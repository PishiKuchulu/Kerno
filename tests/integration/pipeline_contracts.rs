//! Integration tests verifying cross-crate contracts, bilingual normalization,
//! schema validation, offline SQLite audit persistence, and shared core behavior.

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{
    AuthorizationDecision, CONTRACT_SCHEMA_VERSION, ExecutionStatus, LanguageCode, RequestSource,
    TextDirection, UserRequest,
};
use command_i18n::BilingualCatalog;
use command_llm::parse_and_validate_manifest;
use command_planner::validate_action_plan_schema;
use command_semantic::IntentCorpus;

#[test]
fn bilingual_persian_arabic_mixed_request_flows_through_all_layers()
-> Result<(), Box<dyn std::error::Error>> {
    let app = CommandApplication::initialize_ephemeral(CommandConfig::default())?;
    let raw = "ليست فايل\u{200C}هاي پوشه ./docs";
    let req = UserRequest::new(raw, RequestSource::Cli, None, None)?;

    let preview = app.plan_request(&req)?;
    assert_eq!(preview.normalized_request.original_text, raw);
    assert_eq!(
        preview.normalized_request.detected_language.primary,
        LanguageCode::Mixed
    );
    assert_eq!(
        preview.plan_envelope.schema_version,
        CONTRACT_SCHEMA_VERSION
    );
    validate_action_plan_schema(&preview.plan_envelope.payload)?;
    assert_eq!(
        preview.authorization.decision,
        AuthorizationDecision::AutoPermitted
    );

    let exec = app.execute_plan(&preview, &preview.authorization.plan_digest, false, true)?;
    assert_eq!(exec.status, ExecutionStatus::DryRunPreview);
    assert_eq!(exec.step_results.len(), 1);
    Ok(())
}

#[test]
fn pure_persian_request_sets_rtl_direction_and_persists_audit_record()
-> Result<(), Box<dyn std::error::Error>> {
    let app = CommandApplication::initialize_ephemeral(CommandConfig::default())?;
    let req = UserRequest::new(
        "اطلاعات سیستم را نشان بده",
        RequestSource::DesktopGui,
        Some(LanguageCode::Persian),
        None,
    )?;

    let preview = app.plan_request(&req)?;
    assert_eq!(
        preview.normalized_request.detected_language.direction,
        TextDirection::Rtl
    );
    assert_eq!(
        preview.plan_envelope.payload.intent.id.as_str(),
        "system.info"
    );

    let history = app.list_history(5)?;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].detected_language, LanguageCode::Persian);
    Ok(())
}

#[test]
fn repository_data_artifacts_and_model_manifest_parse_cleanly()
-> Result<(), Box<dyn std::error::Error>> {
    let manifest_raw = include_str!("../../models/manifest/models.manifest.json");
    let manifest = parse_and_validate_manifest(manifest_raw)?;
    assert!(manifest.models.len() >= 3);

    let intents_raw = include_str!("../../data/intents/baseline_intents.json");
    let corpus = IntentCorpus::from_json_str(intents_raw)?;
    assert!(corpus.examples.len() >= 4);

    let en_raw = include_str!("../../data/locales/en.json");
    let fa_raw = include_str!("../../data/locales/fa.json");
    let _catalog = BilingualCatalog::from_json_str(en_raw, fa_raw)?;
    Ok(())
}
