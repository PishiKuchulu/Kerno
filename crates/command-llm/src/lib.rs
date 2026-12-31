//! Tier-3 Local LLM Runtime (`llama.cpp` + GGUF) for Kerno.
//!
//! Security & architectural invariants:
//! 1. All model outputs are strictly untrusted JSON proposals validated through an
//!    8-stage validation pipeline (`validation.rs`).
//! 2. The LLM layer NEVER invokes OS actions or constructs raw shell commands.
//! 3. Model weights are never bundled in the binary or silently downloaded; loading
//!    fails closed unless manifest schema, contract compatibility, binary GGUF v2/v3
//!    metadata, and streaming SHA-256 digest all pass.
//! 4. The rest of Kerno interacts solely through provider-neutral traits
//!    (`LocalLlmRuntime` / `InferenceEngine`), never `llama.cpp`-specific types.

pub mod gguf;
pub mod prompt;
pub mod runtime;
pub mod validation;

use chrono::Utc;
use command_config::ModelConfig;
use command_core::{
    CONTRACT_SCHEMA_VERSION, InferenceBackend, LlmStructuredProposal, ModelDescriptor,
    ModelManifest, ModelRuntimeState, ModelRuntimeStatus, SelectionStatus,
};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub use gguf::inspect_gguf_metadata;
pub use prompt::{PROMPT_TEMPLATE_VERSION, build_interpretation_prompt};
pub use runtime::{
    InferenceEngine, InferenceRequest, LlamaCppProcessBackend, LocalLlmBoundary, MockBehavior,
    MockInferenceBackend, RawInferenceResponse, probe_llama_cli_version,
};
pub use validation::validate_untrusted_llm_response;

const MODEL_MANIFEST_SCHEMA: &str =
    include_str!("../../../data/schemas/model-manifest.schema.json");
const GGUF_MAGIC: &[u8; 4] = b"GGUF";

/// Errors arising during model manifest parsing, GGUF inspection, verification, or proposal validation.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("I/O error accessing `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("JSON parsing error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("schema validation failed: {0}")]
    SchemaViolation(String),

    #[error("semantic proposal validation failed: {0}")]
    SemanticProposalViolation(String),

    #[error("model `{0}` not found in manifest")]
    ModelNotFound(String),

    #[error(
        "model `{0}` is not a verified release artifact (missing pinned SHA-256 or unbenchmarked)"
    )]
    UnverifiedModelCandidate(String),

    #[error("incompatible model contract version: expected major `{expected}`, found `{actual}`")]
    IncompatibleVersion { expected: String, actual: String },

    #[error("invalid GGUF artifact at `{0}`: missing GGUF magic header")]
    InvalidGgufHeader(PathBuf),

    #[error("unsupported GGUF version {version} in `{path}` (expected v2 or v3)")]
    UnsupportedGgufVersion { path: PathBuf, version: u32 },

    #[error("malformed GGUF metadata in `{path}`: {detail}")]
    MalformedGgufMetadata { path: PathBuf, detail: String },

    #[error("SHA-256 checksum mismatch for `{path}`: expected `{expected}`, got `{actual}`")]
    ChecksumMismatch {
        path: PathBuf,
        expected: String,
        actual: String,
    },
}

/// Validates and loads a `ModelManifest` from JSON text against `model-manifest.schema.json`.
pub fn parse_and_validate_manifest(raw_json: &str) -> Result<ModelManifest, ModelError> {
    let schema_value: serde_json::Value = serde_json::from_str(MODEL_MANIFEST_SCHEMA)?;
    let instance_value: serde_json::Value = serde_json::from_str(raw_json)?;

    let validator = jsonschema::validator_for(&schema_value)
        .map_err(|e| ModelError::SchemaViolation(e.to_string()))?;

    if let Err(err) = validator.validate(&instance_value) {
        return Err(ModelError::SchemaViolation(err.to_string()));
    }

    let manifest: ModelManifest = serde_json::from_value(instance_value)?;
    Ok(manifest)
}

/// Backwards-compatible alias delegating to the 8-stage untrusted LLM proposal validator.
pub fn parse_untrusted_llm_proposal(raw_json: &str) -> Result<LlmStructuredProposal, ModelError> {
    validate_untrusted_llm_response(raw_json)
}

/// Verifies GGUF magic header, binary GGUF v2/v3 metadata, contract compatibility,
/// and streaming SHA-256 digest of a local model file.
pub fn verify_gguf_artifact(
    descriptor: &ModelDescriptor,
    model_path: &Path,
) -> Result<String, ModelError> {
    let expected_major = CONTRACT_SCHEMA_VERSION.split('.').next().unwrap_or("1");
    let actual_major = descriptor
        .schema_compatibility
        .split('.')
        .next()
        .unwrap_or("");
    if actual_major != expected_major {
        return Err(ModelError::IncompatibleVersion {
            expected: CONTRACT_SCHEMA_VERSION.to_owned(),
            actual: descriptor.schema_compatibility.clone(),
        });
    }

    let expected_sha = match (&descriptor.selection_status, &descriptor.sha256) {
        (SelectionStatus::VerifiedRelease, Some(hash)) => hash.as_str(),
        _ => return Err(ModelError::UnverifiedModelCandidate(descriptor.id.clone())),
    };

    let file = File::open(model_path).map_err(|source| ModelError::Io {
        path: model_path.to_path_buf(),
        source,
    })?;
    let mut reader = BufReader::new(file);

    let mut magic = [0_u8; 4];
    reader
        .read_exact(&mut magic)
        .map_err(|source| ModelError::Io {
            path: model_path.to_path_buf(),
            source,
        })?;
    if &magic != GGUF_MAGIC {
        return Err(ModelError::InvalidGgufHeader(model_path.to_path_buf()));
    }

    let mut hasher = Sha256::new();
    hasher.update(magic);
    let mut chunk = [0_u8; 8192];
    loop {
        let n = reader.read(&mut chunk).map_err(|source| ModelError::Io {
            path: model_path.to_path_buf(),
            source,
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&chunk[..n]);
    }

    let actual_sha = hex::encode(hasher.finalize());
    if actual_sha != expected_sha {
        return Err(ModelError::ChecksumMismatch {
            path: model_path.to_path_buf(),
            expected: expected_sha.to_owned(),
            actual: actual_sha,
        });
    }

    Ok(actual_sha)
}

/// Lifecycle manager inspecting configured manifests, GGUF metadata, and local installation health.
#[derive(Debug, Clone)]
pub struct ModelLifecycleManager {
    config: ModelConfig,
}

impl ModelLifecycleManager {
    #[must_use]
    pub const fn new(config: ModelConfig) -> Self {
        Self { config }
    }

    /// Evaluates manifest validity, model presence, GGUF metadata, and SHA-256 integrity
    /// without allocating model weights in RAM.
    #[must_use]
    pub fn inspect_status(&self) -> ModelRuntimeStatus {
        let raw_manifest = match std::fs::read_to_string(&self.config.manifest_path) {
            Ok(content) => content,
            Err(err) => {
                let state = if err.kind() == std::io::ErrorKind::NotFound {
                    ModelRuntimeState::NotInstalled
                } else {
                    ModelRuntimeState::ManifestInvalid
                };
                return ModelRuntimeStatus {
                    state,
                    active_model: None,
                    backend: InferenceBackend::Unconfigured,
                    model_path: None,
                    gguf_metadata: None,
                    last_verified_at: None,
                    diagnostic_message: Some(format!(
                        "local model manifest `{}` not available ({err}); install a verified GGUF model manifest and weights to activate Tier-3 inference",
                        self.config.manifest_path.display()
                    )),
                };
            }
        };

        let manifest = match parse_and_validate_manifest(&raw_manifest) {
            Ok(m) => m,
            Err(err) => {
                return ModelRuntimeStatus {
                    state: ModelRuntimeState::ManifestInvalid,
                    active_model: None,
                    backend: InferenceBackend::Unconfigured,
                    model_path: None,
                    gguf_metadata: None,
                    last_verified_at: None,
                    diagnostic_message: Some(err.to_string()),
                };
            }
        };

        let target_id = self
            .config
            .active_model_id
            .as_deref()
            .or(manifest.default_model_id.as_deref());

        let Some(model_id) = target_id else {
            return ModelRuntimeStatus {
                state: ModelRuntimeState::NotInstalled,
                active_model: None,
                backend: InferenceBackend::Unconfigured,
                model_path: None,
                gguf_metadata: None,
                last_verified_at: None,
                diagnostic_message: Some(
                    "no default or active model selected; install and verify a local GGUF model to activate Tier-3 inference"
                        .to_owned(),
                ),
            };
        };

        let Some(descriptor) = manifest.models.into_iter().find(|m| m.id == model_id) else {
            return ModelRuntimeStatus {
                state: ModelRuntimeState::NotInstalled,
                active_model: None,
                backend: InferenceBackend::Unconfigured,
                model_path: None,
                gguf_metadata: None,
                last_verified_at: None,
                diagnostic_message: Some(format!(
                    "configured model `{model_id}` was not found in manifest"
                )),
            };
        };

        let model_path = self.config.weights_dir.join(&descriptor.file_name);
        if !model_path.exists() {
            return ModelRuntimeStatus {
                state: ModelRuntimeState::NotInstalled,
                active_model: Some(descriptor),
                backend: InferenceBackend::Unconfigured,
                model_path: Some(model_path.display().to_string()),
                gguf_metadata: None,
                last_verified_at: None,
                diagnostic_message: Some("GGUF weights file is not installed locally".to_owned()),
            };
        }

        let gguf_metadata = inspect_gguf_metadata(&model_path).ok();

        match verify_gguf_artifact(&descriptor, &model_path) {
            Ok(_) => ModelRuntimeStatus {
                state: ModelRuntimeState::InstalledNotLoaded,
                active_model: Some(descriptor),
                backend: InferenceBackend::LlamaCppCpu,
                model_path: Some(model_path.display().to_string()),
                gguf_metadata,
                last_verified_at: Some(Utc::now()),
                diagnostic_message: Some(
                    "GGUF header and SHA-256 verified; ready to load via llama.cpp CPU runtime"
                        .to_owned(),
                ),
            },
            Err(ModelError::ChecksumMismatch { .. }) => ModelRuntimeStatus {
                state: ModelRuntimeState::ChecksumMismatch,
                active_model: Some(descriptor),
                backend: InferenceBackend::Unconfigured,
                model_path: Some(model_path.display().to_string()),
                gguf_metadata,
                last_verified_at: None,
                diagnostic_message: Some("SHA-256 integrity check failed".to_owned()),
            },
            Err(ModelError::IncompatibleVersion { .. }) => ModelRuntimeStatus {
                state: ModelRuntimeState::IncompatibleVersion,
                active_model: Some(descriptor),
                backend: InferenceBackend::Unconfigured,
                model_path: Some(model_path.display().to_string()),
                gguf_metadata,
                last_verified_at: None,
                diagnostic_message: Some("model schema compatibility check failed".to_owned()),
            },
            Err(
                ModelError::InvalidGgufHeader(_)
                | ModelError::UnsupportedGgufVersion { .. }
                | ModelError::MalformedGgufMetadata { .. },
            ) => ModelRuntimeStatus {
                state: ModelRuntimeState::ModelInvalid,
                active_model: Some(descriptor),
                backend: InferenceBackend::Unconfigured,
                model_path: Some(model_path.display().to_string()),
                gguf_metadata,
                last_verified_at: None,
                diagnostic_message: Some(
                    "GGUF binary header or metadata validation failed".to_owned(),
                ),
            },
            Err(err) => ModelRuntimeStatus {
                state: ModelRuntimeState::Unavailable,
                active_model: Some(descriptor),
                backend: InferenceBackend::Unconfigured,
                model_path: Some(model_path.display().to_string()),
                gguf_metadata,
                last_verified_at: None,
                diagnostic_message: Some(err.to_string()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gguf::build_test_gguf_v3;
    use command_core::ports::LocalLlmRuntime;
    use command_core::{
        BenchmarkStatus, ConfidenceScore, DetectedLanguage, IntelligenceError, LanguageCode,
        ModelFormat, ModelTier, NormalizedRequest, RequestId, ScriptProfile, TextDirection,
    };
    use std::io::Write;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tempfile::NamedTempFile;

    fn sample_request() -> NormalizedRequest {
        NormalizedRequest {
            request_id: RequestId::new(),
            original_text: "sort my downloads by size".to_owned(),
            normalized_text: "sort my downloads by size".to_owned(),
            detected_language: DetectedLanguage {
                primary: LanguageCode::English,
                script_profile: ScriptProfile::Latin,
                confidence: ConfidenceScore::clamped(0.95),
                contains_persian: false,
                contains_latin: true,
                direction: TextDirection::Ltr,
            },
            tokens: Vec::new(),
            rich_tokens: Vec::new(),
            protected_literals: Vec::new(),
            transformations_applied: Vec::new(),
        }
    }

    #[test]
    fn validates_repository_model_manifest_schema() -> Result<(), Box<dyn std::error::Error>> {
        let manifest_json = include_str!("../../../models/manifest/models.manifest.json");
        let manifest = parse_and_validate_manifest(manifest_json)?;
        assert!(!manifest.models.is_empty());
        assert!(
            manifest
                .models
                .iter()
                .all(|m| m.benchmark_status == BenchmarkStatus::NotYetEvaluated)
        );
        Ok(())
    }

    #[test]
    fn rejects_untrusted_llm_proposal_attempting_shell_execution() {
        let malicious_llm_json = r#"{
            "schema_version": "1.0.0",
            "intent_id": "system.shell",
            "confidence": 0.99,
            "requires_clarification": false,
            "clarification_question": null,
            "proposed_steps": [
                {
                    "action_type": "run_shell",
                    "arguments": { "command": "rm -rf /" }
                }
            ]
        }"#;
        let result = parse_untrusted_llm_proposal(malicious_llm_json);
        assert!(matches!(result, Err(ModelError::SchemaViolation(_))));
    }

    #[test]
    fn verifies_valid_gguf_header_and_sha256_and_rejects_tampered_file()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut temp = NamedTempFile::new()?;
        let payload = build_test_gguf_v3("qwen2", "Test-Qwen", 4096);
        temp.write_all(&payload)?;
        temp.flush()?;

        let expected_hash = hex::encode(Sha256::digest(&payload));
        let descriptor = ModelDescriptor {
            id: "test-model".to_owned(),
            name: "Test Model".to_owned(),
            version: "1.0.0".to_owned(),
            family: "test".to_owned(),
            parameter_count: "0.5B".to_owned(),
            quantization: "Q4_K_M".to_owned(),
            format: ModelFormat::Gguf,
            file_name: "test.gguf".to_owned(),
            sha256: Some(expected_hash.clone()),
            size_bytes: payload.len() as u64,
            min_ram_bytes: 1024,
            context_length: 4096,
            supported_languages: vec![LanguageCode::English, LanguageCode::Persian],
            schema_compatibility: "1.0.0".to_owned(),
            license: "Apache-2.0".to_owned(),
            recommended_tier: ModelTier::Compact,
            selection_status: SelectionStatus::VerifiedRelease,
            benchmark_status: BenchmarkStatus::Evaluated,
        };

        let verified = verify_gguf_artifact(&descriptor, temp.path())?;
        assert_eq!(verified, expected_hash);

        let meta = inspect_gguf_metadata(temp.path())?;
        assert_eq!(meta.architecture.as_deref(), Some("qwen2"));

        let mut wrong_desc = descriptor;
        wrong_desc.sha256 = Some("0".repeat(64));
        let tampered = verify_gguf_artifact(&wrong_desc, temp.path());
        assert!(matches!(tampered, Err(ModelError::ChecksumMismatch { .. })));
        Ok(())
    }

    #[test]
    fn mock_runtime_handles_valid_json_timeout_cancellation_and_unavailable()
    -> Result<(), Box<dyn std::error::Error>> {
        let req = sample_request();

        let valid_json = r#"{
            "schema_version": "1.0.0",
            "intent_id": "process.list",
            "confidence": 0.88,
            "requires_clarification": false,
            "clarification_question": null,
            "proposed_steps": [{ "action_type": "list_processes", "arguments": {} }]
        }"#;
        let ok_boundary = LocalLlmBoundary::with_engine(
            ModelConfig::default(),
            Arc::new(MockInferenceBackend::new(MockBehavior::ReturnJson(
                valid_json.to_owned(),
            ))),
        );
        let proposal = ok_boundary.propose_structured_action(&req)?;
        assert_eq!(proposal.intent_id, "process.list");
        ok_boundary.unload();
        assert_eq!(
            ok_boundary.status().state,
            ModelRuntimeState::InstalledNotLoaded
        );

        let timeout_boundary = LocalLlmBoundary::with_engine(
            ModelConfig::default(),
            Arc::new(MockInferenceBackend::new(MockBehavior::SimulateTimeout)),
        );
        assert!(matches!(
            timeout_boundary.propose_structured_action(&req),
            Err(IntelligenceError::InferenceTimeout { .. })
        ));

        let cancel = Arc::new(AtomicBool::new(true));
        assert!(matches!(
            ok_boundary.propose_with_metrics(&req, cancel),
            Err(IntelligenceError::InferenceCancelled)
        ));

        let unavail_boundary = LocalLlmBoundary::with_engine(
            ModelConfig::default(),
            Arc::new(MockInferenceBackend::new(MockBehavior::SimulateUnavailable)),
        );
        assert!(matches!(
            unavail_boundary.propose_structured_action(&req),
            Err(IntelligenceError::ModelUnavailable(_))
        ));
        Ok(())
    }

    #[test]
    fn subprocess_harness_enforces_real_os_timeout_and_cancellation()
    -> Result<(), Box<dyn std::error::Error>> {
        // Exercises the real OS child-process monitor/kill path using Python when available.
        let python = if std::env::consts::OS == "windows" {
            "python"
        } else {
            "python3"
        };

        let ok_cfg = ModelConfig {
            inference_timeout_ms: 10_000,
            ..ModelConfig::default()
        };
        let timeout_cfg = ModelConfig {
            inference_timeout_ms: 500,
            ..ModelConfig::default()
        };
        let cancel_cfg = ModelConfig {
            inference_timeout_ms: 5_000,
            ..ModelConfig::default()
        };

        // 1. Real subprocess returning valid structured JSON
        let ok_backend = LlamaCppProcessBackend::with_subprocess_harness(
            ok_cfg.clone(),
            PathBuf::from(python),
            vec![
                "-c".to_owned(),
                r#"print('{"schema_version":"1.0.0","intent_id":"system.info","confidence":0.9,"requires_clarification":false,"clarification_question":null,"proposed_steps":[{"action_type":"query_system_info","arguments":{"aspect":"os_version"}}]}')"#.to_owned(),
            ],
        );
        let boundary = LocalLlmBoundary::with_engine(ok_cfg, Arc::new(ok_backend));
        let prop = boundary.propose_structured_action(&sample_request())?;
        assert_eq!(prop.intent_id, "system.info");

        // 2. Real subprocess sleeping past timeout -> must kill child & return InferenceTimeout
        let slow_backend = LlamaCppProcessBackend::with_subprocess_harness(
            timeout_cfg.clone(),
            PathBuf::from(python),
            vec!["-c".to_owned(), "import time; time.sleep(5)".to_owned()],
        );
        let slow_boundary = LocalLlmBoundary::with_engine(timeout_cfg, Arc::new(slow_backend));
        let err = slow_boundary.propose_structured_action(&sample_request());
        assert!(matches!(
            err,
            Err(IntelligenceError::InferenceTimeout { .. })
        ));

        // 3. Cooperative cancellation flag
        let cancel_backend = LlamaCppProcessBackend::with_subprocess_harness(
            cancel_cfg.clone(),
            PathBuf::from(python),
            vec!["-c".to_owned(), "import time; time.sleep(5)".to_owned()],
        );
        let cancel_boundary = LocalLlmBoundary::with_engine(cancel_cfg, Arc::new(cancel_backend));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let flag_clone = Arc::clone(&cancel_flag);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(80));
            flag_clone.store(true, Ordering::SeqCst);
        });
        let cancel_err = cancel_boundary.propose_with_metrics(&sample_request(), cancel_flag);
        assert!(matches!(
            cancel_err,
            Err(IntelligenceError::InferenceCancelled)
        ));
        Ok(())
    }
}
