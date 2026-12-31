//! Core domain kernel for FARMAN (formerly working name COMMAND).
//!
//! `command-core` owns all canonical domain types, versioned serialization
//! envelopes, cryptographic plan-digest helpers, error taxonomies, and
//! hexagonal port traits. It has zero dependencies on operating-system
//! implementation details, GUI frameworks, storage engines, or inference
//! runtimes.

pub mod action;
pub mod authorization;
pub mod contract;
pub mod error;
pub mod intent;
pub mod model;
pub mod ports;
pub mod registry;
pub mod types;

pub use action::{
    ActionAuthorization, ActionConstraint, ActionParameter, ActionPlan, ActionPlanValidation,
    ActionRisk, ActionStep, AuditEvent, AuditEventKind, AuditRecord, AuthorizationActor,
    AuthorizationDecision, ConstraintKind, DryRunPreviewReport, DryRunStepPreview, ExecutionResult,
    ExecutionState, ExecutionStateMachine, ExecutionStatus, FileMetadataReport, FileSearchEntry,
    KnownDirectory, MissingInformation, PackageManagerInfo, ParameterValue, PlanStatus,
    ProcessEntry, SortDirectionKind, SortFieldKind, StepExecutionResult, SystemDiskInfo,
    SystemInfoAspect, SystemInfoReport, TypedAction, ValidationIssue, ValidationSeverity,
    compute_plan_digest,
};
pub use authorization::{
    ApprovalDecisionRecord, ApprovalOutcome, ApprovalProvider, ApprovalRequest,
    NonInteractiveDenyProvider, SECURITY_POLICY_VERSION,
};
pub use contract::{CONTRACT_SCHEMA_VERSION, ContractEnvelope, ContractKind};
pub use error::{DomainError, ExecutionError, IntelligenceError, PolicyViolationKind};
pub use intent::{
    AmbiguityReason, AmbiguityReport, AnalyzedClause, CandidateSummary, ClauseAnalysis,
    ClauseConnector, ClausePolarity, ClauseResolution, ConfidenceBand, Entity, EntityKind,
    EntitySource, EntityValue, ExtractedEntity, HygieneBlockKind, InferenceMetrics,
    InputHygieneStatus, IntelligenceLayer, IntelligenceResult, IntelligenceRoute, Intent,
    IntentAssessment, IntentCategory, IntentConfidence, IntentDefinition, IntentFamily,
    IntentMatch, RoutingDiagnostics,
};
pub use model::{
    BenchmarkStatus, GgufMetadataSummary, InferenceBackend, LlmStructuredProposal, ModelDescriptor,
    ModelFormat, ModelManifest, ModelRuntimeState, ModelRuntimeStatus, ModelTier,
    OperatingConfiguration, ProposedStep, SelectionStatus,
};
pub use registry::{
    ActionDefinition, AuthorizationLevel, CapabilityRequirement, PlatformCapabilityEntry,
    PlatformSupportStatus, canonical_action_id,
};
pub use types::{
    ConfidenceScore, DetectedLanguage, IntentId, LanguageCode, LanguageDetectionResult,
    LocalizedText, NormalizationStep, NormalizedRequest, PlanDigest, PlanId, ProtectedLiteral,
    ProtectedLiteralKind, RequestId, RequestSource, ScriptProfile, StepId, TargetPlatform,
    TextDirection, TextSpan, Token, TokenKind, UserRequest,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use uuid::Uuid;

    #[test]
    fn enforces_value_object_invariants_and_contract_versioning()
    -> Result<(), Box<dyn std::error::Error>> {
        assert!(UserRequest::new("   ", RequestSource::Cli, None, None).is_err());
        assert!(IntentId::new("INVALID SPACE").is_err());
        assert!(ConfidenceScore::new(1.5).is_err());
        assert!(ConfidenceScore::new(f32::NAN).is_err());
        assert!(PlanDigest::from_hex("not-a-sha256").is_err());

        let mut env = ContractEnvelope::new(
            ContractKind::UserRequest,
            Uuid::new_v4(),
            "command-core-test",
            "payload",
        );
        assert!(env.validate_version().is_ok());

        env.schema_version = "2.0.0".to_owned();
        assert!(env.validate_version().is_err());

        let step = ActionStep {
            step_id: StepId::new(),
            order: 0,
            depends_on: Vec::new(),
            action: TypedAction::QuerySystemInfo {
                aspect: SystemInfoAspect::OsVersion,
            },
            risk: ActionRisk::ReadOnly,
            reversible: true,
            preview_description: LocalizedText::new("info", "اطلاعات"),
        };
        let plan = ActionPlan {
            schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
            plan_id: PlanId::new(),
            request_id: RequestId::new(),
            detected_language: LanguageCode::English,
            status: PlanStatus::Interpreted,
            intent: Intent {
                id: IntentId::new("system.info")?,
                family: IntentFamily::GetSystemInformation,
                category: IntentCategory::SystemInfo,
                source_layer: IntelligenceLayer::FastNlp,
                summary_key: "intent.system.info".to_owned(),
                matched_pattern: None,
            },
            confidence: IntentConfidence::new(
                ConfidenceScore::new(0.95)?,
                IntelligenceLayer::FastNlp,
                None,
                "unit test",
            ),
            target_entities: Vec::new(),
            parameters: Vec::new(),
            constraints: Vec::new(),
            steps: vec![step],
            overall_risk: ActionRisk::ReadOnly,
            missing_information: Vec::new(),
            requires_clarification: false,
            clarification_prompt_key: None,
            human_summary: LocalizedText::new("info", "اطلاعات"),
            created_at: Utc::now(),
        };
        let d1 = compute_plan_digest(&plan)?;
        let d2 = compute_plan_digest(&plan)?;
        assert_eq!(d1, d2);
        Ok(())
    }

    #[test]
    fn bilingual_intelligence_errors_never_leak_internal_details() {
        let err = IntelligenceError::InternalFailure("db path C:\\secret\\x".to_owned());
        let en = err.user_message(LanguageCode::English);
        let fa = err.user_message(LanguageCode::Persian);
        assert!(!en.contains("secret"));
        assert!(!fa.contains("secret"));
        assert!(fa.contains("خطای داخلی"));
    }
}
