//! Offline TOML configuration loading and validation for FARMAN.
//!
//! Responsibility: parse, validate, and provide typed runtime configuration
//! covering language detection, NLP, confidence thresholds, routing policies,
//! local model execution limits, benchmarks, storage, and security invariants.

use command_core::LanguageCode;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Errors returned while loading or validating TOML configuration.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("invalid TOML configuration: {0}")]
    Parse(#[from] toml::de::Error),

    #[error("configuration validation error: {0}")]
    Validation(String),
}

/// Top-level FARMAN configuration loaded from TOML.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommandConfig {
    pub general: GeneralConfig,
    pub nlp: NlpConfig,
    pub intelligence: IntelligenceConfig,
    pub model: ModelConfig,
    pub execution: ExecutionLimitsConfig,
    pub benchmark: BenchmarkConfig,
    pub security: SecurityConfig,
    pub storage: StorageConfig,
}

/// Bounded safe operational limits for Stage 3 execution (cannot weaken security policy).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExecutionLimitsConfig {
    pub max_plan_steps: usize,
    pub max_concurrent_executions: usize,
    pub default_timeout_ms: u64,
    pub max_output_bytes: usize,
    pub max_search_results: usize,
    pub max_search_depth: usize,
    pub approved_app_dirs: Vec<PathBuf>,
    pub allow_package_managers: bool,
    pub audit_retention_days: u32,
}

impl Default for ExecutionLimitsConfig {
    fn default() -> Self {
        Self {
            max_plan_steps: 12,
            max_concurrent_executions: 4,
            default_timeout_ms: 15_000,
            max_output_bytes: 65_536,
            max_search_results: 500,
            max_search_depth: 8,
            approved_app_dirs: Vec::new(),
            allow_package_managers: true,
            audit_retention_days: 90,
        }
    }
}

/// General locale and operational settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub default_language: LanguageCode,
    pub offline_only: bool,
    pub dry_run_default: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            default_language: LanguageCode::English,
            offline_only: true,
            dry_run_default: true,
        }
    }
}

/// Language detection and NLP preprocessing configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NlpConfig {
    pub preserve_literal_spans: bool,
    pub strip_arabic_diacritics: bool,
    pub min_language_confidence: f32,
    pub max_input_chars: usize,
}

impl Default for NlpConfig {
    fn default() -> Self {
        Self {
            preserve_literal_spans: true,
            strip_arabic_diacritics: true,
            min_language_confidence: 0.45,
            max_input_chars: 2048,
        }
    }
}

/// Confidence routing thresholds and ambiguity margins for the hybrid intelligence pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntelligenceConfig {
    /// Minimum Fast NLP overall confidence to accept without escalating.
    pub fast_nlp_threshold: f32,
    /// Minimum Semantic Engine confidence to accept without escalating to Local LLM.
    pub semantic_threshold: f32,
    /// Minimum margin between top-1 and top-2 intent candidates before flagging ambiguity.
    pub ambiguity_margin: f32,
    /// Minimum confidence required to accept a Local LLM proposal without clarification.
    pub llm_min_confidence: f32,
    /// Enable Tier-3 Local LLM fallback when lower tiers cannot resolve a request.
    pub enable_local_llm_fallback: bool,
}

impl Default for IntelligenceConfig {
    fn default() -> Self {
        Self {
            fast_nlp_threshold: 0.80,
            semantic_threshold: 0.72,
            ambiguity_margin: 0.08,
            llm_min_confidence: 0.70,
            enable_local_llm_fallback: true,
        }
    }
}

/// Local GGUF model manifest, llama.cpp runtime binary, and CPU inference limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelConfig {
    pub manifest_path: PathBuf,
    pub weights_dir: PathBuf,
    pub active_model_id: Option<String>,
    /// Optional explicit path to verified local `llama-cli` / `llama-completion` executable.
    pub llama_cli_path: Option<PathBuf>,
    pub cpu_threads: u16,
    pub context_window: u32,
    pub max_output_tokens: u32,
    pub inference_timeout_ms: u64,
    pub require_sha256_verification: bool,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            manifest_path: PathBuf::from("models/manifest/models.manifest.json"),
            weights_dir: PathBuf::from("models/weights"),
            active_model_id: None,
            llama_cli_path: None,
            cpu_threads: 4,
            context_window: 2048,
            max_output_tokens: 512,
            inference_timeout_ms: 15_000,
            require_sha256_verification: true,
        }
    }
}

/// Repeatable benchmark execution settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BenchmarkConfig {
    pub warmup_iterations: usize,
    pub measured_iterations: usize,
    pub fast_nlp_p95_target_ms: u64,
}

impl Default for BenchmarkConfig {
    fn default() -> Self {
        Self {
            warmup_iterations: 5,
            measured_iterations: 30,
            fast_nlp_p95_target_ms: 50,
        }
    }
}

/// Security policy configuration (fail-closed defaults).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    /// Allowed workspace/user root directories; empty defaults to strict restricted policy.
    pub allowed_roots: Vec<PathBuf>,
    /// Explicitly allowlisted application identifiers for `LaunchApplication`.
    pub allowed_applications: Vec<String>,
    /// Lifetime in seconds for interactive confirmation tokens before expiration.
    pub authorization_ttl_seconds: u64,
    /// Permanently block privilege escalation attempts (cannot be disabled).
    pub allow_privilege_escalation: bool,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            allowed_roots: Vec::new(),
            allowed_applications: Vec::new(),
            authorization_ttl_seconds: 120,
            allow_privilege_escalation: false,
        }
    }
}

/// Offline SQLite storage settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageConfig {
    pub audit_db_path: PathBuf,
    pub max_history_entries: usize,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            audit_db_path: PathBuf::from("kerno_audit.sqlite"),
            max_history_entries: 10_000,
        }
    }
}

impl CommandConfig {
    /// Parses and validates a configuration from a TOML string.
    pub fn from_toml_str(input: &str) -> Result<Self, ConfigError> {
        let cfg: Self = toml::from_str(input)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Loads and validates a configuration from a TOML file on disk.
    pub fn load_from_file(path: &Path) -> Result<Self, ConfigError> {
        let content = fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml_str(&content)
    }

    /// Enforces security and operational invariants on the loaded configuration.
    pub fn validate(&self) -> Result<(), ConfigError> {
        validate_unit_interval(
            self.intelligence.fast_nlp_threshold,
            "intelligence.fast_nlp_threshold",
        )?;
        validate_unit_interval(
            self.intelligence.semantic_threshold,
            "intelligence.semantic_threshold",
        )?;
        validate_unit_interval(
            self.intelligence.ambiguity_margin,
            "intelligence.ambiguity_margin",
        )?;
        validate_unit_interval(
            self.intelligence.llm_min_confidence,
            "intelligence.llm_min_confidence",
        )?;
        validate_unit_interval(
            self.nlp.min_language_confidence,
            "nlp.min_language_confidence",
        )?;

        if self.nlp.max_input_chars < 32 || self.nlp.max_input_chars > 32_768 {
            return Err(ConfigError::Validation(
                "nlp.max_input_chars must be between 32 and 32768".to_owned(),
            ));
        }
        if self.model.cpu_threads == 0 || self.model.cpu_threads > 128 {
            return Err(ConfigError::Validation(
                "model.cpu_threads must be between 1 and 128".to_owned(),
            ));
        }
        if self.model.context_window < 256 || self.model.context_window > 32_768 {
            return Err(ConfigError::Validation(
                "model.context_window must be between 256 and 32768".to_owned(),
            ));
        }
        if self.model.max_output_tokens < 32 || self.model.max_output_tokens > 4096 {
            return Err(ConfigError::Validation(
                "model.max_output_tokens must be between 32 and 4096".to_owned(),
            ));
        }
        if self.model.inference_timeout_ms < 500 || self.model.inference_timeout_ms > 120_000 {
            return Err(ConfigError::Validation(
                "model.inference_timeout_ms must be between 500 and 120000 ms".to_owned(),
            ));
        }
        if !self.model.require_sha256_verification {
            return Err(ConfigError::Validation(
                "model.require_sha256_verification cannot be disabled by configuration".to_owned(),
            ));
        }
        if self.security.allow_privilege_escalation {
            return Err(ConfigError::Validation(
                "security.allow_privilege_escalation is permanently forbidden".to_owned(),
            ));
        }
        if self.security.authorization_ttl_seconds == 0
            || self.security.authorization_ttl_seconds > 3600
        {
            return Err(ConfigError::Validation(
                "security.authorization_ttl_seconds must be between 1 and 3600".to_owned(),
            ));
        }
        if self.benchmark.measured_iterations == 0 {
            return Err(ConfigError::Validation(
                "benchmark.measured_iterations must be at least 1".to_owned(),
            ));
        }
        if self.execution.max_plan_steps == 0 || self.execution.max_plan_steps > 32 {
            return Err(ConfigError::Validation(
                "execution.max_plan_steps must be between 1 and 32".to_owned(),
            ));
        }
        if self.execution.max_concurrent_executions == 0
            || self.execution.max_concurrent_executions > 16
        {
            return Err(ConfigError::Validation(
                "execution.max_concurrent_executions must be between 1 and 16".to_owned(),
            ));
        }
        if self.execution.default_timeout_ms < 500 || self.execution.default_timeout_ms > 120_000 {
            return Err(ConfigError::Validation(
                "execution.default_timeout_ms must be between 500 and 120000 ms".to_owned(),
            ));
        }
        if self.execution.max_output_bytes < 1024 || self.execution.max_output_bytes > 1_048_576 {
            return Err(ConfigError::Validation(
                "execution.max_output_bytes must be between 1024 and 1048576 bytes".to_owned(),
            ));
        }
        if self.execution.max_search_results == 0 || self.execution.max_search_results > 5_000 {
            return Err(ConfigError::Validation(
                "execution.max_search_results must be between 1 and 5000".to_owned(),
            ));
        }
        if self.execution.max_search_depth == 0 || self.execution.max_search_depth > 32 {
            return Err(ConfigError::Validation(
                "execution.max_search_depth must be between 1 and 32".to_owned(),
            ));
        }
        Ok(())
    }
}

fn validate_unit_interval(value: f32, field: &str) -> Result<(), ConfigError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(ConfigError::Validation(format!(
            "{field} must be finite and within [0.0, 1.0]"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid_and_offline_first() -> Result<(), ConfigError> {
        let cfg = CommandConfig::default();
        cfg.validate()?;
        assert!(cfg.general.offline_only);
        assert!(cfg.model.require_sha256_verification);
        assert!(!cfg.security.allow_privilege_escalation);
        assert_eq!(cfg.model.context_window, 2048);
        Ok(())
    }

    #[test]
    fn rejects_privilege_escalation_and_invalid_model_limits() {
        assert!(
            CommandConfig::from_toml_str("[security]\nallow_privilege_escalation = true\n")
                .is_err()
        );
        assert!(
            CommandConfig::from_toml_str("[model]\nrequire_sha256_verification = false\n").is_err()
        );
        assert!(CommandConfig::from_toml_str("[model]\ninference_timeout_ms = 50\n").is_err());
        assert!(CommandConfig::from_toml_str("[model]\ncontext_window = 64\n").is_err());
    }

    #[test]
    fn parses_bilingual_persian_config() -> Result<(), ConfigError> {
        let toml_input = r#"
[general]
default_language = "fa"
offline_only = true

[intelligence]
fast_nlp_threshold = 0.85
semantic_threshold = 0.75
ambiguity_margin = 0.10

[model]
context_window = 4096
max_output_tokens = 256
inference_timeout_ms = 10000
"#;
        let cfg = CommandConfig::from_toml_str(toml_input)?;
        assert_eq!(cfg.general.default_language, LanguageCode::Persian);
        assert_eq!(cfg.model.context_window, 4096);
        Ok(())
    }
}
