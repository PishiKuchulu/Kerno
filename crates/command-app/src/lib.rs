//! Shared Application API / Composition Root for Kerno.
//!
//! Both `apps/command-cli` and `apps/command-desktop` MUST route all user requests
//! through `CommandApplication` so neither presentation layer can bypass normalization,
//! intelligence routing, planning, trusted action registry checks, security evaluation,
//! single-use approval confirmation, resource locking, or audit logging.

pub mod desktop_api;
pub mod session;

use chrono::Utc;
use command_config::CommandConfig;
use command_core::ports::{
    AuditStore, FileSearchQuery, LocalLlmRuntime, Localizer, PlatformCapabilities,
    SecurityPolicyEngine,
};
use command_core::{
    ActionAuthorization, ActionPlan, ApprovalProvider, AuditEvent, AuditRecord,
    CONTRACT_SCHEMA_VERSION, ContractEnvelope, ContractKind, DryRunPreviewReport, ExecutionError,
    ExecutionResult, ExecutionStateMachine, FileMetadataReport, FileSearchEntry,
    IntelligenceResult, KnownDirectory, ModelRuntimeStatus, NonInteractiveDenyProvider,
    NormalizedRequest, OperatingConfiguration, PackageManagerInfo, PlanDigest,
    PlatformCapabilityEntry, ProcessEntry, SystemInfoReport, TargetPlatform, UserRequest,
};
use command_executor::{ExecutionCoordinator, ResourceLockTable, SafeActionExecutor};
use command_i18n::BilingualCatalog;
use command_llm::{InferenceEngine, LocalLlmBoundary};
use command_nlp::{BilingualNormalizer, FastNlpParser};
use command_planner::{IntelligenceRouter, RoutingThresholds};
use command_platform::{
    DryRunPlatform, current_platform, native_platform, platform_capability_matrix,
};
use command_security::{DefaultSecurityPolicy, PolicySettings};
use command_semantic::OfflineSemanticEngine;
use command_storage::{MigrationReport, SqliteAuditStore, StorageError, redact_sensitive_text};
pub use desktop_api::{
    CoreReadinessDto, DesktopPreferencesDto, DesktopPreferencesUpdate, DiagnosticsSnapshotDto,
    GgufValidationReportDto, HistoryPageDto, ModelManagerSnapshotDto, OptionalAiStatusDto,
    ProposalExecutionOutcome, ProposalRejectionOutcome, ProposalSessionResponse,
    SecurityOverviewDto,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use thiserror::Error;
use uuid::Uuid;

/// Application-level errors surfaced to CLI and Desktop IPC surfaces.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("configuration error: {0}")]
    Config(#[from] command_config::ConfigError),

    #[error("storage error: {0}")]
    Storage(#[from] StorageError),

    #[error("execution/security error: {0}")]
    Execution(#[from] ExecutionError),

    #[error("domain error: {0}")]
    Domain(#[from] command_core::DomainError),

    #[error("intelligence error: {0}")]
    Intelligence(#[from] command_core::IntelligenceError),

    #[error("local model error: {0}")]
    Model(#[from] command_llm::ModelError),
}

/// Complete planning & security preview returned before any execution occurs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanPreviewResponse {
    pub normalized_request: NormalizedRequest,
    pub plan_envelope: ContractEnvelope<ActionPlan>,
    pub authorization: ActionAuthorization,
    pub localized_notice: String,
    pub intelligence: IntelligenceResult,
}

/// Diagnostic snapshot returned by `doctor` across CLI and Desktop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub product_name: String,
    pub app_version: String,
    pub contract_schema_version: String,
    pub operating_configuration: OperatingConfiguration,
    pub core_ready: bool,
    pub platform: TargetPlatform,
    pub offline_only: bool,
    pub dry_run_default: bool,
    pub intent_registry_count: usize,
    pub registered_actions_count: usize,
    pub semantic_exemplar_count: usize,
    pub package_managers_detected: usize,
    pub model_status: ModelRuntimeStatus,
    pub audit_records_count: usize,
}

/// Composition root unifying all Kerno intelligence, security, execution, and storage layers.
pub struct CommandApplication {
    config: CommandConfig,
    catalog: BilingualCatalog,
    normalizer: BilingualNormalizer,
    nlp: FastNlpParser,
    semantic: OfflineSemanticEngine,
    llm: LocalLlmBoundary,
    router: IntelligenceRouter,
    policy: DefaultSecurityPolicy,
    platform: Box<dyn PlatformCapabilities>,
    audit_store: SqliteAuditStore,
    locks: Arc<ResourceLockTable>,
    proposals: desktop_api::PendingProposalStore,
    sessions: session::SessionContextStore,
    migration_report: Option<MigrationReport>,
}

impl std::fmt::Debug for CommandApplication {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandApplication")
            .field("config", &self.config)
            .field("platform", &self.platform.target_platform())
            .finish()
    }
}

impl CommandApplication {
    /// Initializes Kerno with persistent local SQLite storage and native platform capabilities.
    pub fn initialize(config: CommandConfig) -> Result<Self, AppError> {
        config.validate()?;
        let audit_store = SqliteAuditStore::open(&config.storage.audit_db_path)?;
        let llm = LocalLlmBoundary::new(config.model.clone());
        Ok(Self::build(config, native_platform(), audit_store, llm))
    }

    /// Initializes Kerno with real native platform capabilities and an ephemeral in-memory
    /// SQLite audit store (suitable for read-only CLI inspection & isolated native tests).
    pub fn initialize_native_ephemeral(config: CommandConfig) -> Result<Self, AppError> {
        config.validate()?;
        let audit_store = SqliteAuditStore::in_memory()?;
        let llm = LocalLlmBoundary::new(config.model.clone());
        Ok(Self::build(config, native_platform(), audit_store, llm))
    }

    /// Initializes an isolated in-memory dry-run instance for tests and headless inspection.
    pub fn initialize_ephemeral(config: CommandConfig) -> Result<Self, AppError> {
        config.validate()?;
        let audit_store = SqliteAuditStore::in_memory()?;
        let platform = Box::new(DryRunPlatform::new(current_platform()));
        let llm = LocalLlmBoundary::new(config.model.clone());
        Ok(Self::build(config, platform, audit_store, llm))
    }

    /// Initializes an ephemeral instance backed by a custom provider-neutral `InferenceEngine`
    /// (for deterministic mock or alternate backend integration tests).
    pub fn initialize_ephemeral_with_engine(
        config: CommandConfig,
        engine: Arc<dyn InferenceEngine>,
    ) -> Result<Self, AppError> {
        config.validate()?;
        let audit_store = SqliteAuditStore::in_memory()?;
        let platform = Box::new(DryRunPlatform::new(current_platform()));
        let llm = LocalLlmBoundary::with_engine(config.model.clone(), engine);
        Ok(Self::build(config, platform, audit_store, llm))
    }

    fn build(
        config: CommandConfig,
        platform: Box<dyn PlatformCapabilities>,
        audit_store: SqliteAuditStore,
        llm: LocalLlmBoundary,
    ) -> Self {
        let policy = DefaultSecurityPolicy::new(PolicySettings {
            allowed_roots: config.security.allowed_roots.clone(),
            allowed_applications: config.security.allowed_applications.clone(),
            authorization_ttl_seconds: config.security.authorization_ttl_seconds,
            max_plan_steps: config.execution.max_plan_steps,
        });
        let router = IntelligenceRouter::new(RoutingThresholds {
            fast_nlp_min_confidence: config.intelligence.fast_nlp_threshold,
            semantic_min_confidence: config.intelligence.semantic_threshold,
            ambiguity_margin: config.intelligence.ambiguity_margin,
            llm_min_confidence: config.intelligence.llm_min_confidence,
            allow_local_llm_fallback: config.intelligence.enable_local_llm_fallback,
        });
        Self {
            config,
            catalog: BilingualCatalog::built_in(),
            normalizer: BilingualNormalizer::new(),
            nlp: FastNlpParser::new(),
            semantic: OfflineSemanticEngine::built_in(),
            llm,
            router,
            policy,
            platform,
            audit_store,
            locks: Arc::new(ResourceLockTable::new()),
            proposals: desktop_api::PendingProposalStore::default(),
            sessions: session::SessionContextStore::default(),
            migration_report: None,
        }
    }

    /// Attaches the startup legacy-to-Kerno migration report for diagnostics visibility.
    #[must_use]
    pub fn with_migration_report(mut self, report: MigrationReport) -> Self {
        self.migration_report = Some(report);
        self
    }

    fn coordinator(&self) -> ExecutionCoordinator<PlatformRef<'_>, AuditStoreRef<'_>> {
        ExecutionCoordinator::with_shared_locks(
            self.policy.clone(),
            PlatformRef(self.platform.as_ref()),
            AuditStoreRef(&self.audit_store),
            self.config.execution.clone(),
            Arc::clone(&self.locks),
        )
    }

    /// Stage-2 core intelligence API: preprocesses, detects language, normalizes, extracts
    /// entities, routes across Fast NLP / Semantic / Local LLM / Clarification, plans, and
    /// validates the proposal WITHOUT executing any operating-system action.
    pub fn interpret_request(&self, request: &UserRequest) -> Result<IntelligenceResult, AppError> {
        if request.raw_text.chars().count() > self.config.nlp.max_input_chars {
            return Err(AppError::Intelligence(
                command_core::IntelligenceError::InvalidInput(format!(
                    "request exceeds max_input_chars ({})",
                    self.config.nlp.max_input_chars
                )),
            ));
        }

        let t_pre = Instant::now();
        let t_lang = Instant::now();
        let (lang_detail, normalized) = self.normalizer.normalize_with_details(request);
        let lang_and_norm_us = u64::try_from(t_lang.elapsed().as_micros()).unwrap_or(0);
        let preprocess_us = u64::try_from(t_pre.elapsed().as_micros()).unwrap_or(0);

        let t_ent = Instant::now();
        let entities = self.nlp.extract_entities(&normalized);
        let entity_extract_us = u64::try_from(t_ent.elapsed().as_micros()).unwrap_or(0);

        Ok(self.router.interpret(
            normalized,
            lang_detail,
            entities,
            preprocess_us,
            lang_and_norm_us / 2,
            lang_and_norm_us - (lang_and_norm_us / 2),
            entity_extract_us,
            &self.nlp,
            &self.semantic,
            &self.llm,
        ))
    }

    /// Session-scoped interpretation supporting safe follow-up slot completion and explicit
    /// target corrections while preserving strict cross-session isolation and TTL expiry.
    pub fn interpret_in_session(
        &self,
        session_id: Uuid,
        request: &UserRequest,
    ) -> Result<IntelligenceResult, AppError> {
        let resolution = self
            .sessions
            .resolve_follow_up(session_id, &request.raw_text);
        let effective_req = match resolution {
            session::ContextResolution::Standalone => request.clone(),
            session::ContextResolution::SlotCompleted {
                rewritten_command, ..
            } => UserRequest::new(
                rewritten_command,
                request.source,
                request.locale_hint,
                request.working_directory.clone(),
            )?,
            session::ContextResolution::CorrectedProposal {
                rewritten_command,
                invalidated_proposal_id,
                ..
            } => {
                if let Some(old_pid) = invalidated_proposal_id {
                    self.proposals.revoke_if_present(old_pid);
                }
                UserRequest::new(
                    rewritten_command,
                    request.source,
                    request.locale_hint,
                    request.working_directory.clone(),
                )?
            }
        };

        let result = self.interpret_request(&effective_req)?;
        if let Some(ref plan) = result.plan {
            self.sessions.record_turn(
                session_id,
                result.status,
                plan.intent.family,
                &request.raw_text,
                result.normalized_request.detected_language.primary,
                plan.target_entities.clone(),
                result.ambiguity.missing_entities.clone(),
                None,
            );
        }
        Ok(result)
    }

    /// Session-scoped proposal submission: applies safe follow-up slot completion or explicit
    /// target/action correction, ALWAYS revokes any superseded prior pending proposal/approval
    /// in this session (preserving strict isolation across distinct sessions), and issues a fresh
    /// backend-stored `ProposalSessionResponse`.
    pub fn submit_proposal_in_session(
        &self,
        session_id: Uuid,
        request: &UserRequest,
    ) -> Result<ProposalSessionResponse, AppError> {
        let resolution = self
            .sessions
            .resolve_follow_up(session_id, &request.raw_text);
        let effective_req = match resolution {
            session::ContextResolution::Standalone => {
                // Full-sentence corrections (e.g. "No, delete draft.txt instead.", "Actually install Firefox.")
                // or any superseding command in the same session MUST revoke the session's prior
                // unexecuted proposal so stale approvals can NEVER remain live (`CTX-CORR-12/14`, P1-2).
                if let Some(old_pid) = self.sessions.take_active_proposal(session_id) {
                    self.proposals.revoke_if_present(old_pid);
                }
                request.clone()
            }
            session::ContextResolution::SlotCompleted {
                rewritten_command, ..
            } => UserRequest::new(
                rewritten_command,
                request.source,
                request.locale_hint,
                request.working_directory.clone(),
            )?,
            session::ContextResolution::CorrectedProposal {
                rewritten_command,
                invalidated_proposal_id,
                ..
            } => {
                if let Some(old_pid) = invalidated_proposal_id {
                    self.proposals.revoke_if_present(old_pid);
                }
                UserRequest::new(
                    rewritten_command,
                    request.source,
                    request.locale_hint,
                    request.working_directory.clone(),
                )?
            }
        };

        let response = self.submit_proposal(&effective_req)?;
        let plan = &response.preview.plan_envelope.payload;
        let exec_pid = if response.can_auto_execute || response.requires_approval {
            Some(response.proposal_id)
        } else {
            None
        };
        self.sessions.record_turn(
            session_id,
            response.preview.intelligence.status,
            plan.intent.family,
            &request.raw_text,
            response
                .preview
                .normalized_request
                .detected_language
                .primary,
            plan.target_entities.clone(),
            response
                .preview
                .intelligence
                .ambiguity
                .missing_entities
                .clone(),
            exec_pid,
        );
        Ok(response)
    }

    /// Explicitly resets a conversation session, clearing pending slots and revoking any
    /// unexecuted pending proposal bound to that session.
    pub fn reset_session(&self, session_id: Uuid) -> bool {
        let (existed, maybe_pid) = self.sessions.reset_session(session_id);
        if let Some(pid) = maybe_pid {
            self.proposals.revoke_if_present(pid);
        }
        existed
    }

    /// Normalizes, interprets, plans, and security-evaluates a `UserRequest` without executing any action.
    pub fn plan_request(&self, request: &UserRequest) -> Result<PlanPreviewResponse, AppError> {
        let intelligence = self.interpret_request(request)?;
        let normalized = intelligence.normalized_request.clone();
        let plan = intelligence.plan.clone().ok_or_else(|| {
            AppError::Intelligence(command_core::IntelligenceError::PlannerFailure(
                "intelligence pipeline returned no action plan".to_owned(),
            ))
        })?;

        let authorization = if plan.steps.is_empty() && !plan.requires_clarification {
            let digest = command_core::compute_plan_digest(&plan)?;
            ActionAuthorization {
                authorization_id: Uuid::new_v4(),
                plan_id: plan.plan_id,
                plan_digest: digest,
                decision: command_core::AuthorizationDecision::Denied,
                risk_at_evaluation: plan.overall_risk,
                granted_by: command_core::AuthorizationActor::PolicyEngine,
                granted_at: Utc::now(),
                expires_at: None,
                reason: "unsupported intent has no executable steps".to_owned(),
            }
        } else {
            self.policy.evaluate(&plan)?
        };

        let notice_key = if plan.requires_clarification {
            "plan.clarification_required"
        } else if plan.status == command_core::PlanStatus::UnsupportedIntent {
            "plan.unsupported"
        } else if authorization.decision.permits_execution() {
            "app.ready"
        } else {
            "security.confirmation_required"
        };
        let localized_notice = self
            .catalog
            .translate(notice_key, normalized.detected_language.primary);

        let audit = AuditRecord {
            record_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            request_id: request.request_id,
            detected_language: normalized.detected_language.primary,
            request_redacted: redact_sensitive_text(&request.raw_text),
            intent_id: Some(plan.intent.id.clone()),
            intelligence_layer: Some(plan.intent.source_layer),
            plan_id: Some(plan.plan_id),
            plan_digest: Some(authorization.plan_digest.clone()),
            overall_risk: Some(plan.overall_risk),
            authorization_decision: authorization.decision,
            execution_status: None,
            error_code: None,
            platform: self.platform.target_platform(),
        };
        self.audit_store.record(&audit)?;

        let plan_envelope = ContractEnvelope::new(
            ContractKind::ActionPlan,
            request.request_id.0,
            "command-app",
            plan,
        );

        Ok(PlanPreviewResponse {
            normalized_request: normalized,
            plan_envelope,
            authorization,
            localized_notice,
            intelligence,
        })
    }

    /// Stage-3 zero-mutation dry-run preview generated strictly from the Trusted Action Registry,
    /// policy engine, and safe read-only target resolution.
    pub fn dry_run_preview(&self, plan: &ActionPlan) -> Result<DryRunPreviewReport, AppError> {
        Ok(self.coordinator().dry_run_preview(plan)?)
    }

    /// Interprets, plans, and produces a Stage-3 zero-mutation `DryRunPreviewReport`.
    pub fn preview_request(
        &self,
        request: &UserRequest,
    ) -> Result<(PlanPreviewResponse, DryRunPreviewReport), AppError> {
        let plan_preview = self.plan_request(request)?;
        let dry_run = self.dry_run_preview(&plan_preview.plan_envelope.payload)?;
        Ok((plan_preview, dry_run))
    }

    /// Executes an already-planned `ActionPlan` via `ExecutionCoordinator` with an explicit
    /// `ApprovalProvider` and cooperative cancellation token.
    pub fn execute_plan_with_approval(
        &self,
        preview: &PlanPreviewResponse,
        provider: &dyn ApprovalProvider,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<(ExecutionResult, ExecutionStateMachine), AppError> {
        let coordinator = self.coordinator();
        let outcome = coordinator.execute_with_approval(
            preview.plan_envelope.payload.clone(),
            provider,
            &preview.normalized_request.original_text,
            preview.normalized_request.detected_language.primary,
            cancel_token,
        )?;
        Ok(outcome)
    }

    /// Safe non-interactive execution entrypoint: auto-executes read-only validated plans and
    /// denies any confirmation-required plan via `NonInteractiveDenyProvider`.
    pub fn execute_plan_non_interactive(
        &self,
        preview: &PlanPreviewResponse,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<(ExecutionResult, ExecutionStateMachine), AppError> {
        self.execute_plan_with_approval(preview, &NonInteractiveDenyProvider, cancel_token)
    }

    /// Executes an already-planned `ActionPlan` after verifying policy and (when required)
    /// explicit user confirmation bound to `expected_digest`.
    pub fn execute_plan(
        &self,
        preview: &PlanPreviewResponse,
        expected_digest: &PlanDigest,
        user_confirmed: bool,
        dry_run: bool,
    ) -> Result<ExecutionResult, AppError> {
        let plan = preview.plan_envelope.payload.clone();
        let permit = if preview.authorization.decision.permits_execution() {
            self.policy.issue_auto_permit(plan)?
        } else {
            self.policy
                .confirm_and_issue_permit(plan, expected_digest, user_confirmed)?
        };

        let executor = SafeActionExecutor::with_limits(
            self.policy.clone(),
            PlatformRef(self.platform.as_ref()),
            AuditStoreRef(&self.audit_store),
            self.config.execution.clone(),
        );
        let result = executor.execute_permitted(
            &permit,
            &preview.normalized_request.original_text,
            preview.normalized_request.detected_language.primary,
            dry_run,
        )?;
        Ok(result)
    }

    /// Returns the honest per-OS capability support matrix for all registered actions.
    #[must_use]
    pub fn discover_capabilities(&self) -> Vec<PlatformCapabilityEntry> {
        platform_capability_matrix()
    }

    /// Discovers installed package managers safely on the current host platform.
    #[must_use]
    pub fn discover_package_managers(&self) -> Vec<PackageManagerInfo> {
        self.platform.discover_package_managers()
    }

    /// Returns the current local GGUF model status without invoking external network services.
    #[must_use]
    pub fn model_status(&self) -> ModelRuntimeStatus {
        self.llm.status()
    }

    /// Inspects a local `.gguf` artifact header and binary metadata offline without loading weights.
    pub fn inspect_gguf_file(
        &self,
        path: &std::path::Path,
    ) -> Result<command_core::GgufMetadataSummary, AppError> {
        Ok(command_llm::inspect_gguf_metadata(path)?)
    }

    /// Returns recent locally stored summary audit records.
    pub fn list_history(&self, limit: usize) -> Result<Vec<AuditRecord>, AppError> {
        Ok(self.audit_store.list_recent(limit)?)
    }

    /// Returns recent fine-grained execution lifecycle audit events.
    pub fn list_audit_events(&self, limit: usize) -> Result<Vec<AuditEvent>, AppError> {
        Ok(self.audit_store.list_events(limit)?)
    }

    /// Produces a structured local diagnostics report for CLI and Desktop surfaces.
    pub fn doctor(&self) -> Result<DoctorReport, AppError> {
        let history = self.audit_store.list_recent(1000)?;
        let managers = self.platform.discover_package_managers();
        let model_status = self.llm.status();
        let operating_configuration = model_status.operating_configuration();
        Ok(DoctorReport {
            product_name: "Kerno".to_owned(),
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            contract_schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
            operating_configuration,
            core_ready: true,
            platform: self.platform.target_platform(),
            offline_only: self.config.general.offline_only,
            dry_run_default: self.config.general.dry_run_default,
            intent_registry_count: self.nlp.intent_registry().definitions().len(),
            registered_actions_count: self.policy.registry().all_definitions().len(),
            semantic_exemplar_count: self.semantic.corpus_size(),
            package_managers_detected: managers.iter().filter(|m| m.available).count(),
            model_status,
            audit_records_count: history.len(),
        })
    }
}

struct PlatformRef<'a>(&'a dyn PlatformCapabilities);

impl PlatformCapabilities for PlatformRef<'_> {
    fn target_platform(&self) -> TargetPlatform {
        self.0.target_platform()
    }
    fn resolve_known_directory(
        &self,
        location: KnownDirectory,
        fallback_path: Option<&str>,
    ) -> Result<String, ExecutionError> {
        self.0.resolve_known_directory(location, fallback_path)
    }
    fn list_directory(
        &self,
        path: &str,
        include_hidden: bool,
    ) -> Result<Vec<String>, ExecutionError> {
        self.0.list_directory(path, include_hidden)
    }
    fn search_files(
        &self,
        query: &FileSearchQuery,
    ) -> Result<Vec<FileSearchEntry>, ExecutionError> {
        self.0.search_files(query)
    }
    fn read_file_metadata(&self, path: &str) -> Result<String, ExecutionError> {
        self.0.read_file_metadata(path)
    }
    fn read_file_metadata_report(&self, path: &str) -> Result<FileMetadataReport, ExecutionError> {
        self.0.read_file_metadata_report(path)
    }
    fn create_directory(&self, path: &str) -> Result<(), ExecutionError> {
        self.0.create_directory(path)
    }
    fn copy_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        self.0.copy_path(source, destination, overwrite)
    }
    fn move_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        self.0.move_path(source, destination, overwrite)
    }
    fn trash_path(&self, path: &str) -> Result<(), ExecutionError> {
        self.0.trash_path(path)
    }
    fn delete_path_permanently(&self, path: &str, recursive: bool) -> Result<(), ExecutionError> {
        self.0.delete_path_permanently(path, recursive)
    }
    fn launch_application(&self, app_id: &str, args: &[String]) -> Result<u32, ExecutionError> {
        self.0.launch_application(app_id, args)
    }
    fn list_processes(&self, filter: Option<&str>) -> Result<Vec<String>, ExecutionError> {
        self.0.list_processes(filter)
    }
    fn list_process_entries(
        &self,
        filter: Option<&str>,
    ) -> Result<Vec<ProcessEntry>, ExecutionError> {
        self.0.list_process_entries(filter)
    }
    fn terminate_process(&self, pid: u32, force: bool) -> Result<(), ExecutionError> {
        self.0.terminate_process(pid, force)
    }
    fn query_system_info(
        &self,
        aspect: command_core::SystemInfoAspect,
    ) -> Result<String, ExecutionError> {
        self.0.query_system_info(aspect)
    }
    fn query_system_info_report(&self) -> Result<SystemInfoReport, ExecutionError> {
        self.0.query_system_info_report()
    }
    fn discover_package_managers(&self) -> Vec<PackageManagerInfo> {
        self.0.discover_package_managers()
    }
    fn install_package(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        self.0
            .install_package(package_id, source_hint, timeout_ms, cancel_token)
    }
    fn uninstall_package(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        self.0
            .uninstall_package(package_id, timeout_ms, cancel_token)
    }
    fn open_url(&self, url: &str) -> Result<(), ExecutionError> {
        self.0.open_url(url)
    }
}

struct AuditStoreRef<'a>(&'a SqliteAuditStore);

impl AuditStore for AuditStoreRef<'_> {
    fn record(&self, entry: &AuditRecord) -> Result<(), ExecutionError> {
        self.0.record(entry)
    }
    fn list_recent(&self, limit: usize) -> Result<Vec<AuditRecord>, ExecutionError> {
        self.0.list_recent(limit)
    }
    fn record_event(&self, event: &AuditEvent) -> Result<(), ExecutionError> {
        self.0.record_event(event)
    }
    fn list_events(&self, limit: usize) -> Result<Vec<AuditEvent>, ExecutionError> {
        self.0.list_events(limit)
    }
    fn consume_approval_nonce(&self, nonce: Uuid) -> Result<bool, ExecutionError> {
        self.0.consume_approval_nonce(nonce)
    }
    fn get_preference(&self, key: &str) -> Result<Option<String>, ExecutionError> {
        self.0.get_preference(key)
    }
    fn set_preference(&self, key: &str, value: &str) -> Result<(), ExecutionError> {
        self.0.set_preference(key, value)
    }
    fn list_preferences(
        &self,
    ) -> Result<std::collections::BTreeMap<String, String>, ExecutionError> {
        self.0.list_preferences()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use command_core::{
        ExecutionState, ExecutionStatus, IntelligenceRoute, LanguageCode, PlanStatus, RequestSource,
    };

    #[test]
    fn end_to_end_offline_plan_and_dry_run_for_persian_and_english()
    -> Result<(), Box<dyn std::error::Error>> {
        let app = CommandApplication::initialize_ephemeral(CommandConfig::default())?;

        let fa_req = UserRequest::new(
            "اطلاعات سیستم را نشان بده",
            RequestSource::Cli,
            Some(LanguageCode::Persian),
            None,
        )?;
        let (preview, dry_run) = app.preview_request(&fa_req)?;
        assert_eq!(
            preview.plan_envelope.payload.intent.id.as_str(),
            "system.info"
        );
        assert_eq!(
            preview.normalized_request.detected_language.primary,
            LanguageCode::Persian
        );
        assert_eq!(preview.intelligence.route, IntelligenceRoute::FastNlp);
        assert_eq!(preview.intelligence.status, PlanStatus::Interpreted);
        assert!(!dry_run.requires_confirmation);
        assert!(!dry_run.steps.is_empty());

        let result = app.execute_plan(&preview, &preview.authorization.plan_digest, false, true)?;
        assert_eq!(result.status, ExecutionStatus::DryRunPreview);

        let (exec_res, sm) =
            app.execute_plan_non_interactive(&preview, Arc::new(AtomicBool::new(false)))?;
        assert_eq!(exec_res.status, ExecutionStatus::Succeeded);
        assert_eq!(sm.state(), ExecutionState::Completed);

        let history = app.list_history(10)?;
        assert!(history.len() >= 3);
        let events = app.list_audit_events(20)?;
        assert!(!events.is_empty());
        Ok(())
    }
}
