//! Local model metadata, GGUF header summary, manifest, runtime status, and untrusted LLM proposals.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::types::{ConfidenceScore, LanguageCode};

/// Supported local model binary formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelFormat {
    Gguf,
}

/// Hardware / footprint tier for compact local models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTier {
    Compact,
    Balanced,
    Quality,
}

/// Release governance status of a model manifest entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionStatus {
    CandidateUnbenchmarked,
    VerifiedRelease,
    Deprecated,
}

/// Honest empirical evaluation status — prevents fabricated benchmark claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchmarkStatus {
    NotYetEvaluated,
    InProgress,
    Evaluated,
}

/// Summary of binary GGUF header and key-value metadata extracted directly from a `.gguf` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GgufMetadataSummary {
    pub gguf_version: u32,
    pub tensor_count: u64,
    pub metadata_kv_count: u64,
    pub architecture: Option<String>,
    pub model_name: Option<String>,
    pub context_length: Option<u32>,
    pub file_type: Option<u32>,
    pub file_size_bytes: u64,
}

/// Metadata descriptor for a single local model artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub id: String,
    pub name: String,
    pub version: String,
    pub family: String,
    pub parameter_count: String,
    pub quantization: String,
    pub format: ModelFormat,
    pub file_name: String,
    /// Required 64-character lowercase SHA-256 hex digest for verified release artifacts.
    pub sha256: Option<String>,
    pub size_bytes: u64,
    pub min_ram_bytes: u64,
    pub context_length: u32,
    pub supported_languages: Vec<LanguageCode>,
    pub schema_compatibility: String,
    pub license: String,
    pub recommended_tier: ModelTier,
    pub selection_status: SelectionStatus,
    pub benchmark_status: BenchmarkStatus,
}

/// Top-level local model manifest loaded from `models/manifest/models.manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifest {
    pub manifest_version: String,
    pub contract_compatibility: String,
    pub default_model_id: Option<String>,
    pub notes: Option<String>,
    pub models: Vec<ModelDescriptor>,
}

/// Active local inference engine backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InferenceBackend {
    LlamaCppCpu,
    MockTestBackend,
    Unconfigured,
}

/// High-level operating configuration distinguishing standalone Core Edition
/// (`KERNO_CORE`) from an active local AI configuration (`KERNO_AI_ENABLED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatingConfiguration {
    KernoCore,
    KernoAiEnabled,
}

/// Operational lifecycle state of the optional local model runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRuntimeState {
    NotInstalled,
    RuntimeUnavailable,
    ModelNotConfigured,
    ModelInvalid,
    ManifestInvalid,
    ChecksumMismatch,
    IncompatibleVersion,
    InstalledNotLoaded,
    ModelUnloaded,
    Loading,
    Ready,
    InferenceInProgress,
    InferenceFailed,
    Degraded,
    Unavailable,
}

impl ModelRuntimeState {
    /// Returns `true` ONLY when a verified local model and runtime are actively loaded and ready.
    #[must_use]
    pub const fn is_inference_capable(self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// Snapshot of local model installation, verification, and readiness status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRuntimeStatus {
    pub state: ModelRuntimeState,
    pub active_model: Option<ModelDescriptor>,
    pub backend: InferenceBackend,
    pub model_path: Option<String>,
    pub gguf_metadata: Option<GgufMetadataSummary>,
    pub last_verified_at: Option<DateTime<Utc>>,
    pub diagnostic_message: Option<String>,
}

impl ModelRuntimeStatus {
    /// Derives the truthful operating configuration (`KernoCore` vs `KernoAiEnabled`).
    #[must_use]
    pub const fn operating_configuration(&self) -> OperatingConfiguration {
        if self.state.is_inference_capable() {
            OperatingConfiguration::KernoAiEnabled
        } else {
            OperatingConfiguration::KernoCore
        }
    }
}

/// Single step proposed by the untrusted local LLM before planner & security validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposedStep {
    pub action_type: String,
    pub arguments: serde_json::Map<String, serde_json::Value>,
}

/// Untrusted structured JSON output emitted by the local LLM runtime.
///
/// This type is ALWAYS treated as untrusted input and must be validated against
/// `data/schemas/llm-proposal.schema.json`, translated into typed `ActionPlan` steps by
/// `command-planner`, and evaluated by `command-security` before execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LlmStructuredProposal {
    pub schema_version: String,
    pub intent_id: String,
    pub confidence: ConfidenceScore,
    pub requires_clarification: bool,
    pub clarification_question: Option<String>,
    pub proposed_steps: Vec<ProposedStep>,
}
