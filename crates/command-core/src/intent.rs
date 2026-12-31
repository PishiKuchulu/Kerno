//! Intent registry definitions, entity extraction types, confidence, ambiguity, and intelligence results.

use serde::{Deserialize, Serialize};

use crate::action::{ActionPlan, ActionPlanValidation, ActionRisk, PlanStatus};
use crate::model::ModelRuntimeStatus;
use crate::types::{
    ConfidenceScore, IntentId, LanguageCode, LanguageDetectionResult, LocalizedText,
    NormalizedRequest, RequestId, TextSpan,
};

/// High-level functional domain of a recognized intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentCategory {
    FileSystem,
    Application,
    Process,
    SystemInfo,
    Network,
    Settings,
    Help,
    Unknown,
}

/// Canonical intent families defined for Kerno's intelligence engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentFamily {
    OpenApplication,
    SearchFiles,
    GetSystemInformation,
    ListRunningProcesses,
    SortFiles,
    GetFileMetadata,
    CreateDirectory,
    InstallApplication,
    UninstallApplication,
    CopyFile,
    MoveFile,
    DeleteFile,
    UnsupportedOrUnknown,
}

impl IntentFamily {
    #[must_use]
    pub const fn canonical_id(self) -> &'static str {
        match self {
            Self::OpenApplication => "app.open",
            Self::SearchFiles => "file.search",
            Self::GetSystemInformation => "system.info",
            Self::ListRunningProcesses => "process.list",
            Self::SortFiles => "file.sort",
            Self::GetFileMetadata => "file.metadata",
            Self::CreateDirectory => "file.create_dir",
            Self::InstallApplication => "app.install",
            Self::UninstallApplication => "app.uninstall",
            Self::CopyFile => "file.copy",
            Self::MoveFile => "file.move",
            Self::DeleteFile => "file.delete",
            Self::UnsupportedOrUnknown => "unknown.unsupported",
        }
    }

    #[must_use]
    pub const fn default_category(self) -> IntentCategory {
        match self {
            Self::OpenApplication | Self::InstallApplication | Self::UninstallApplication => {
                IntentCategory::Application
            }
            Self::SearchFiles
            | Self::SortFiles
            | Self::GetFileMetadata
            | Self::CreateDirectory
            | Self::CopyFile
            | Self::MoveFile
            | Self::DeleteFile => IntentCategory::FileSystem,
            Self::GetSystemInformation => IntentCategory::SystemInfo,
            Self::ListRunningProcesses => IntentCategory::Process,
            Self::UnsupportedOrUnknown => IntentCategory::Unknown,
        }
    }

    #[must_use]
    pub const fn baseline_risk(self) -> ActionRisk {
        match self {
            Self::SearchFiles
            | Self::GetSystemInformation
            | Self::ListRunningProcesses
            | Self::SortFiles
            | Self::GetFileMetadata => ActionRisk::ReadOnly,
            Self::OpenApplication | Self::CreateDirectory => ActionRisk::Low,
            Self::CopyFile | Self::MoveFile => ActionRisk::Medium,
            Self::InstallApplication | Self::UninstallApplication => ActionRisk::High,
            Self::DeleteFile => ActionRisk::Critical,
            Self::UnsupportedOrUnknown => ActionRisk::ReadOnly,
        }
    }

    #[must_use]
    pub fn from_intent_id(id: &str) -> Self {
        match id {
            "app.open" | "app.launch" => Self::OpenApplication,
            "file.search" | "file.list" => Self::SearchFiles,
            "system.info" => Self::GetSystemInformation,
            "process.list" => Self::ListRunningProcesses,
            "file.sort" => Self::SortFiles,
            "file.metadata" => Self::GetFileMetadata,
            "file.create_dir" => Self::CreateDirectory,
            "app.install" => Self::InstallApplication,
            "app.uninstall" => Self::UninstallApplication,
            "file.copy" => Self::CopyFile,
            "file.move" => Self::MoveFile,
            "file.delete" => Self::DeleteFile,
            _ => Self::UnsupportedOrUnknown,
        }
    }
}

/// Intelligence tier responsible for producing an assessment or plan proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntelligenceLayer {
    FastNlp,
    SemanticEngine,
    LocalLlm,
}

/// Selected routing outcome made by the Intelligence Router.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntelligenceRoute {
    FastNlp,
    SemanticEngine,
    LocalLlm,
    Clarification,
    Unsupported,
}

/// Structured intent recognized from a normalized request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intent {
    pub id: IntentId,
    #[serde(default = "default_intent_family")]
    pub family: IntentFamily,
    pub category: IntentCategory,
    pub source_layer: IntelligenceLayer,
    pub summary_key: String,
    pub matched_pattern: Option<String>,
}

const fn default_intent_family() -> IntentFamily {
    IntentFamily::UnsupportedOrUnknown
}

/// Data-driven intent specification stored in the intent registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentDefinition {
    pub id: String,
    pub family: IntentFamily,
    pub category: IntentCategory,
    pub description: LocalizedText,
    pub supported_languages: Vec<LanguageCode>,
    pub required_entities: Vec<EntityKind>,
    pub optional_entities: Vec<EntityKind>,
    pub required_parameters: Vec<String>,
    pub optional_parameters: Vec<String>,
    pub ambiguity_conditions: Vec<String>,
    pub risk: ActionRisk,
    pub supported: bool,
    pub exact_phrases_en: Vec<String>,
    pub exact_phrases_fa: Vec<String>,
    pub keywords_en: Vec<String>,
    pub keywords_fa: Vec<String>,
    pub evaluation_examples: Vec<String>,
}

/// Typed entity categories extracted from natural-language requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    ApplicationName,
    FileName,
    FileExtension,
    FilePath,
    DirectoryPath,
    DriveLetter,
    SearchPattern,
    FileSize,
    DateTimeConstraint,
    SortField,
    SortDirection,
    ResultLimit,
    ProcessName,
    ProcessId,
    PackageReference,
    Url,
    Duration,
    ByteSize,
    Count,
    SearchQuery,
    Flag,
    Custom(String),
}

/// Provenance of how an entity was extracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntitySource {
    LiteralSpan,
    DeterministicRule,
    SynonymMap,
    SemanticContext,
    LlmProposal,
}

/// Typed semantic value carried by an `ExtractedEntity`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "value_type", content = "value", rename_all = "snake_case")]
pub enum EntityValue {
    Text(String),
    Integer(i64),
    ByteSize(u64),
    Drive(char),
    Extension(String),
    Boolean(bool),
}

/// Extracted typed parameter with provenance back to the request text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub kind: EntityKind,
    pub raw_span: Option<TextSpan>,
    pub raw_value: String,
    pub normalized_value: String,
    #[serde(default)]
    pub typed_value: Option<EntityValue>,
    pub confidence: ConfidenceScore,
    #[serde(default = "default_entity_source")]
    pub source: EntitySource,
}

const fn default_entity_source() -> EntitySource {
    EntitySource::DeterministicRule
}

/// Canonical alias matching Stage 2 domain contract naming (`ExtractedEntity`).
pub type ExtractedEntity = Entity;

/// Coarse confidence band driving hybrid-intelligence escalation and clarification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceBand {
    Ambiguous,
    Low,
    Medium,
    High,
}

impl ConfidenceBand {
    #[must_use]
    pub fn from_score(score: ConfidenceScore) -> Self {
        let v = score.value();
        if v >= 0.85 {
            Self::High
        } else if v >= 0.65 {
            Self::Medium
        } else if v >= 0.40 {
            Self::Low
        } else {
            Self::Ambiguous
        }
    }
}

/// Structured, transparent confidence evaluation separating intent, entity, and language scores.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntentConfidence {
    /// Overall combined interpretation confidence in `[0.0, 1.0]`.
    pub score: ConfidenceScore,
    /// Intent matching component score.
    #[serde(default = "default_conf_component")]
    pub intent_score: ConfidenceScore,
    /// Entity completeness & extraction confidence component.
    #[serde(default = "default_conf_component")]
    pub entity_score: ConfidenceScore,
    /// Language detection reliability component.
    #[serde(default = "default_conf_component")]
    pub language_score: ConfidenceScore,
    pub band: ConfidenceBand,
    pub source_layer: IntelligenceLayer,
    pub margin_to_second_best: Option<f32>,
    pub rationale: String,
}

fn default_conf_component() -> ConfidenceScore {
    ConfidenceScore::clamped(1.0)
}

impl IntentConfidence {
    #[must_use]
    pub fn new(
        score: ConfidenceScore,
        source_layer: IntelligenceLayer,
        margin_to_second_best: Option<f32>,
        rationale: impl Into<String>,
    ) -> Self {
        Self {
            score,
            intent_score: score,
            entity_score: score,
            language_score: ConfidenceScore::clamped(1.0),
            band: ConfidenceBand::from_score(score),
            source_layer,
            margin_to_second_best,
            rationale: rationale.into(),
        }
    }

    /// Computes a calibrated overall confidence from separated intent, entity, and language scores.
    ///
    /// Formula: `overall = 0.55 * intent + 0.30 * entity + 0.15 * language`.
    #[must_use]
    pub fn from_components(
        intent_score: ConfidenceScore,
        entity_score: ConfidenceScore,
        language_score: ConfidenceScore,
        source_layer: IntelligenceLayer,
        margin_to_second_best: Option<f32>,
        rationale: impl Into<String>,
    ) -> Self {
        let weighted = 0.55 * intent_score.value()
            + 0.30 * entity_score.value()
            + 0.15 * language_score.value();
        let overall = ConfidenceScore::clamped(weighted);
        Self {
            score: overall,
            intent_score,
            entity_score,
            language_score,
            band: ConfidenceBand::from_score(overall),
            source_layer,
            margin_to_second_best,
            rationale: rationale.into(),
        }
    }
}

/// Individual candidate intent match ranked by Fast NLP or Semantic Engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntentMatch {
    pub intent: Intent,
    pub score: ConfidenceScore,
    pub matched_phrases: Vec<String>,
    pub entities: Vec<ExtractedEntity>,
    pub missing_required_entities: Vec<EntityKind>,
}

/// Compact summary of a competing candidate intent in an `AmbiguityReport`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateSummary {
    pub intent_id: String,
    pub family: IntentFamily,
    pub score: f32,
}

/// Structured reason why a request is ambiguous or requires clarification.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmbiguityReason {
    MissingRequiredEntity,
    CompetingIntentsClose,
    VagueDestructiveScope,
    LowInterpretationConfidence,
    UnderspecifiedTargetPath,
    UnsupportedOperation,
    NegatedAction,
    ContradictoryNegation,
    UnsafeInputSyntax,
    SensitiveCredentialRequest,
}

/// Specific category of input-hygiene security block detected prior to NLP/planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HygieneBlockKind {
    DangerousUnicodeBidi,
    ControlCharacter,
    ShellControlSyntax,
    PromptInjection,
}

/// Result of pre-NLP security and input-hygiene inspection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum InputHygieneStatus {
    Clean,
    /// Harmless explanatory question referencing shell operators (never executable).
    InformationalNonExecutable {
        reason: String,
    },
    /// Suspicious shell chaining, command substitution, prompt injection, or BiDi override.
    Blocked {
        kind: HygieneBlockKind,
        reason: String,
    },
}

/// Logical polarity of a single segmented clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClausePolarity {
    Affirmative,
    Negated,
    AmbiguousNegation,
}

/// Connector joining an analyzed clause to the preceding clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClauseConnector {
    Contrast,
    Instead,
    Sequence,
    Comma,
}

/// Single segmented clause with polarity and matched negation markers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyzedClause {
    pub text: String,
    pub polarity: ClausePolarity,
    pub negation_markers: Vec<String>,
    pub connector_before: Option<ClauseConnector>,
}

/// High-level disposition of clause, negation, and explanatory-vs-execution analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ClauseResolution {
    Proceed,
    ExplanatoryNonExecutable { reason: String },
    AllNegated { markers: Vec<String> },
    AmbiguousNegation { reason: String },
}

/// Complete bilingual clause, negation, and modality analysis emitted prior to planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClauseAnalysis {
    pub resolution: ClauseResolution,
    pub clauses: Vec<AnalyzedClause>,
    pub affirmative_clauses: Vec<String>,
    pub negated_clauses: Vec<String>,
    pub excluded_negated_targets: Vec<String>,
    pub carried_anaphora_targets: Vec<String>,
    pub is_explanatory: bool,
}

impl ClauseAnalysis {
    #[must_use]
    pub fn single_affirmative(text: String) -> Self {
        Self {
            resolution: ClauseResolution::Proceed,
            clauses: vec![AnalyzedClause {
                text: text.clone(),
                polarity: ClausePolarity::Affirmative,
                negation_markers: Vec::new(),
                connector_before: None,
            }],
            affirmative_clauses: vec![text],
            negated_clauses: Vec::new(),
            excluded_negated_targets: Vec::new(),
            carried_anaphora_targets: Vec::new(),
            is_explanatory: false,
        }
    }
}

/// Explicit ambiguity evaluation emitted before planning or execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmbiguityReport {
    pub is_ambiguous: bool,
    pub reasons: Vec<AmbiguityReason>,
    pub competing_candidates: Vec<CandidateSummary>,
    pub missing_entities: Vec<EntityKind>,
    pub clarification_prompts: Vec<LocalizedText>,
}

impl AmbiguityReport {
    #[must_use]
    pub fn clear() -> Self {
        Self {
            is_ambiguous: false,
            reasons: Vec::new(),
            competing_candidates: Vec::new(),
            missing_entities: Vec::new(),
            clarification_prompts: Vec::new(),
        }
    }
}

/// Combined output of any intelligence tier (Fast NLP, Semantic Engine, or Local LLM).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntentAssessment {
    pub intent: Intent,
    pub entities: Vec<Entity>,
    pub confidence: IntentConfidence,
    pub ambiguous: bool,
    #[serde(default)]
    pub missing_required_entities: Vec<EntityKind>,
    #[serde(default)]
    pub alternative_candidates: Vec<CandidateSummary>,
}

/// Per-stage latency and inference metrics emitted for observability and benchmarking.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct InferenceMetrics {
    pub preprocess_us: u64,
    pub language_detect_us: u64,
    pub normalize_us: u64,
    pub fast_nlp_us: u64,
    pub entity_extract_us: u64,
    pub semantic_us: u64,
    pub router_us: u64,
    pub llm_load_ms: Option<u64>,
    pub llm_inference_ms: Option<u64>,
    pub validation_us: u64,
    pub planner_us: u64,
    pub total_us: u64,
    pub tokens_generated: Option<u32>,
    pub tokens_per_second: Option<f32>,
    pub llm_invoked: bool,
}

/// Structured non-sensitive diagnostics explaining why a route was chosen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutingDiagnostics {
    pub route: IntelligenceRoute,
    pub reason: String,
    pub fast_nlp_top_score: Option<f32>,
    pub semantic_top_score: Option<f32>,
    pub llm_attempted: bool,
    pub llm_error_category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hygiene_verdict: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clauses_detected: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub negation_markers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_negated_targets: Vec<String>,
}

/// Complete intelligence pipeline output returned to Application API / CLI / GUI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntelligenceResult {
    pub request_id: RequestId,
    pub normalized_request: NormalizedRequest,
    pub language_detection: LanguageDetectionResult,
    pub route: IntelligenceRoute,
    pub status: PlanStatus,
    pub plan: Option<ActionPlan>,
    pub validation: Option<ActionPlanValidation>,
    pub ambiguity: AmbiguityReport,
    pub candidates: Vec<IntentMatch>,
    pub explanation: LocalizedText,
    pub model_status: ModelRuntimeStatus,
    pub metrics: InferenceMetrics,
    pub diagnostics: RoutingDiagnostics,
}
