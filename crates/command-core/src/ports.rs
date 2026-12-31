//! Hexagonal port traits defining module boundaries across the FARMAN workspace.
//!
//! Concrete adapters in sibling crates implement these traits; `command-core` remains
//! independent of OS APIs, storage drivers, inference backends, CLI, and GUI layers.

use crate::action::{
    ActionAuthorization, ActionPlan, AuditEvent, AuditRecord, ExecutionResult, FileMetadataReport,
    FileSearchEntry, KnownDirectory, PackageManagerInfo, ProcessEntry, SystemInfoAspect,
    SystemInfoReport,
};
use crate::error::{ExecutionError, IntelligenceError};
use crate::intent::{
    ClauseAnalysis, ExtractedEntity, InputHygieneStatus, IntentAssessment, IntentMatch,
};
use crate::model::{LlmStructuredProposal, ModelRuntimeStatus};
use crate::types::{
    DetectedLanguage, LanguageCode, LanguageDetectionResult, NormalizedRequest, TargetPlatform,
    UserRequest,
};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Detects primary language, script profile, and visual direction of user input.
pub trait LanguageDetector: Send + Sync {
    fn detect(&self, text: &str, locale_hint: Option<LanguageCode>) -> DetectedLanguage;

    fn detect_detailed(
        &self,
        text: &str,
        locale_hint: Option<LanguageCode>,
    ) -> LanguageDetectionResult {
        let detected = self.detect(text, locale_hint);
        LanguageDetectionResult {
            dominant_language: detected.primary,
            detected,
            persian_char_count: 0,
            latin_char_count: 0,
            non_literal_latin_char_count: 0,
            technical_literals_discounted: 0,
            evidence: Vec::new(),
        }
    }
}

/// Produces a non-destructive normalized copy of a `UserRequest`.
pub trait TextNormalizer: Send + Sync {
    fn normalize(&self, request: &UserRequest) -> NormalizedRequest;
}

/// Tier-1 deterministic fast NLP parser.
pub trait NlpEngine: Send + Sync {
    fn parse(&self, request: &NormalizedRequest) -> Option<IntentAssessment>;

    fn rank_candidates(&self, request: &NormalizedRequest) -> Vec<IntentMatch> {
        self.parse(request)
            .map(|a| {
                vec![IntentMatch {
                    intent: a.intent,
                    score: a.confidence.score,
                    matched_phrases: Vec::new(),
                    entities: a.entities,
                    missing_required_entities: a.missing_required_entities,
                }]
            })
            .unwrap_or_default()
    }

    /// Pre-NLP input hygiene check (BiDi controls, shell chaining, prompt injection).
    fn inspect_hygiene(&self, _request: &NormalizedRequest) -> InputHygieneStatus {
        InputHygieneStatus::Clean
    }

    /// Detects requests attempting to retrieve saved Wi-Fi, WLAN, network, or system credentials.
    fn detect_sensitive_credential_request(&self, _request: &NormalizedRequest) -> Option<String> {
        None
    }

    /// Detects non-secret network/Wi-Fi status queries (SSID, signal, connection state).
    fn is_non_secret_network_status_query(&self, _request: &NormalizedRequest) -> bool {
        false
    }

    /// Detects explicit unsupported sort criteria (e.g., `by author`, `بر اساس نویسنده`).
    fn detect_unsupported_sort_criterion(
        &self,
        _request: &NormalizedRequest,
        _entities: &[ExtractedEntity],
    ) -> Option<String> {
        None
    }

    /// Bilingual clause segmentation, negation scope analysis, and explanatory filtering.
    fn analyze_clauses(&self, request: &NormalizedRequest) -> ClauseAnalysis {
        ClauseAnalysis::single_affirmative(request.normalized_text.clone())
    }

    /// Builds a derived clause-scoped `NormalizedRequest` while preserving `original_text` verbatim.
    fn derive_clause_request(
        &self,
        base: &NormalizedRequest,
        clause_text: &str,
    ) -> NormalizedRequest {
        let mut derived = base.clone();
        derived.normalized_text = clause_text.to_owned();
        derived.tokens = clause_text.split_whitespace().map(str::to_owned).collect();
        derived
    }

    /// Extracts structured entities from a `NormalizedRequest` (including derived clause requests).
    fn extract_entities_from(&self, _request: &NormalizedRequest) -> Vec<ExtractedEntity> {
        Vec::new()
    }
}

/// Tier-2 offline semantic intent engine.
pub trait SemanticEngine: Send + Sync {
    fn match_intent(&self, request: &NormalizedRequest) -> Option<IntentAssessment>;

    fn rank_candidates(&self, request: &NormalizedRequest) -> Vec<IntentMatch> {
        self.match_intent(request)
            .map(|a| {
                vec![IntentMatch {
                    intent: a.intent,
                    score: a.confidence.score,
                    matched_phrases: Vec::new(),
                    entities: a.entities,
                    missing_required_entities: a.missing_required_entities,
                }]
            })
            .unwrap_or_default()
    }
}

/// Tier-3 local LLM inference boundary (returns untrusted structured proposals only).
pub trait LocalLlmRuntime: Send + Sync {
    fn status(&self) -> ModelRuntimeStatus;

    fn propose_structured_action(
        &self,
        request: &NormalizedRequest,
    ) -> Result<LlmStructuredProposal, IntelligenceError>;
}

/// Synthesizes and validates typed `ActionPlan`s from intelligence assessments.
pub trait ActionPlanner: Send + Sync {
    fn build_plan(
        &self,
        request: &NormalizedRequest,
        assessment: IntentAssessment,
    ) -> Result<ActionPlan, ExecutionError>;
}

/// Evaluates an `ActionPlan` against security policy rules.
pub trait SecurityPolicyEngine: Send + Sync {
    fn evaluate(&self, plan: &ActionPlan) -> Result<ActionAuthorization, ExecutionError>;

    fn verify_authorization(
        &self,
        plan: &ActionPlan,
        authorization: &ActionAuthorization,
    ) -> Result<(), ExecutionError>;
}

/// Executes a security-verified `ActionPlan` through platform capabilities.
pub trait ActionExecutor: Send + Sync {
    fn execute(
        &self,
        plan: &ActionPlan,
        authorization: &ActionAuthorization,
        dry_run: bool,
    ) -> Result<ExecutionResult, ExecutionError>;
}

/// Bounded parameters for `PlatformCapabilities::search_files`.
#[derive(Debug, Clone)]
pub struct FileSearchQuery {
    pub root_path: String,
    pub extension: Option<String>,
    pub pattern: Option<String>,
    pub min_size_bytes: Option<u64>,
    pub max_size_bytes: Option<u64>,
    pub recursive: bool,
    pub max_results: usize,
    pub max_depth: usize,
    pub timeout_ms: u64,
    pub cancel_token: Arc<AtomicBool>,
}

/// Isolated operating-system capability interface implemented per OS inside `command-platform`.
///
/// Every method takes explicit typed arguments — never an arbitrary shell command string.
pub trait PlatformCapabilities: Send + Sync {
    fn target_platform(&self) -> TargetPlatform;

    fn resolve_known_directory(
        &self,
        location: KnownDirectory,
        fallback_path: Option<&str>,
    ) -> Result<String, ExecutionError> {
        let _ = (location, fallback_path);
        Err(ExecutionError::PlatformUnsupported {
            operation: "resolve_known_directory".to_owned(),
            platform: format!("{:?}", self.target_platform()),
        })
    }

    fn list_directory(
        &self,
        path: &str,
        include_hidden: bool,
    ) -> Result<Vec<String>, ExecutionError>;

    fn search_files(
        &self,
        query: &FileSearchQuery,
    ) -> Result<Vec<FileSearchEntry>, ExecutionError> {
        let _ = query;
        Err(ExecutionError::PlatformUnsupported {
            operation: "search_files".to_owned(),
            platform: format!("{:?}", self.target_platform()),
        })
    }

    fn read_file_metadata(&self, path: &str) -> Result<String, ExecutionError>;

    fn read_file_metadata_report(&self, path: &str) -> Result<FileMetadataReport, ExecutionError> {
        let _ = path;
        Err(ExecutionError::PlatformUnsupported {
            operation: "read_file_metadata_report".to_owned(),
            platform: format!("{:?}", self.target_platform()),
        })
    }

    fn create_directory(&self, path: &str) -> Result<(), ExecutionError>;

    fn copy_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError>;

    fn move_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError>;

    fn trash_path(&self, path: &str) -> Result<(), ExecutionError>;

    fn delete_path_permanently(&self, path: &str, recursive: bool) -> Result<(), ExecutionError>;

    fn launch_application(&self, app_id: &str, args: &[String]) -> Result<u32, ExecutionError>;

    fn list_processes(&self, filter: Option<&str>) -> Result<Vec<String>, ExecutionError>;

    fn list_process_entries(
        &self,
        filter: Option<&str>,
    ) -> Result<Vec<ProcessEntry>, ExecutionError> {
        let _ = filter;
        Err(ExecutionError::PlatformUnsupported {
            operation: "list_process_entries".to_owned(),
            platform: format!("{:?}", self.target_platform()),
        })
    }

    fn terminate_process(&self, pid: u32, force: bool) -> Result<(), ExecutionError>;

    fn query_system_info(&self, aspect: SystemInfoAspect) -> Result<String, ExecutionError>;

    fn query_system_info_report(&self) -> Result<SystemInfoReport, ExecutionError> {
        Err(ExecutionError::PlatformUnsupported {
            operation: "query_system_info_report".to_owned(),
            platform: format!("{:?}", self.target_platform()),
        })
    }

    fn discover_package_managers(&self) -> Vec<PackageManagerInfo> {
        Vec::new()
    }

    fn install_package(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let _ = (package_id, source_hint, timeout_ms, cancel_token);
        Err(ExecutionError::PlatformUnsupported {
            operation: "install_package".to_owned(),
            platform: format!("{:?}", self.target_platform()),
        })
    }

    fn uninstall_package(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        let _ = (package_id, timeout_ms, cancel_token);
        Err(ExecutionError::PlatformUnsupported {
            operation: "uninstall_package".to_owned(),
            platform: format!("{:?}", self.target_platform()),
        })
    }

    fn open_url(&self, url: &str) -> Result<(), ExecutionError>;
}

/// Offline persistence repository for immutable audit records, lifecycle events, and replay nonces.
pub trait AuditStore: Send + Sync {
    fn record(&self, entry: &AuditRecord) -> Result<(), ExecutionError>;

    fn list_recent(&self, limit: usize) -> Result<Vec<AuditRecord>, ExecutionError>;

    fn record_event(&self, _event: &AuditEvent) -> Result<(), ExecutionError> {
        Ok(())
    }

    fn list_events(&self, _limit: usize) -> Result<Vec<AuditEvent>, ExecutionError> {
        Ok(Vec::new())
    }

    fn consume_approval_nonce(&self, _nonce: uuid::Uuid) -> Result<bool, ExecutionError> {
        Ok(true)
    }

    fn get_preference(&self, _key: &str) -> Result<Option<String>, ExecutionError> {
        Ok(None)
    }

    fn set_preference(&self, _key: &str, _value: &str) -> Result<(), ExecutionError> {
        Ok(())
    }

    fn list_preferences(
        &self,
    ) -> Result<std::collections::BTreeMap<String, String>, ExecutionError> {
        Ok(std::collections::BTreeMap::new())
    }
}

/// Localized string catalog supporting Persian (`fa`) and English (`en`).
pub trait Localizer: Send + Sync {
    fn translate(&self, key: &str, lang: LanguageCode) -> String;
}
