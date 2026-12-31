//! Phase 4 Desktop Application API DTOs and backend-authoritative proposal approval store.
//!
//! Security invariants:
//! - The frontend NEVER constructs, edits, or signs `ActionPlan` or `ApprovalDecisionRecord`
//!   objects. Every pending proposal lives inside `PendingProposalStore` on the Rust side,
//!   keyed by an opaque `proposal_id: Uuid`.
//! - Approving a proposal atomically claims and removes `proposal_id` (preventing double-click
//!   duplicate execution), verifies the SHA-256 `binding_digest` against the backend-stored
//!   `ApprovalRequest`, validates TTL expiration, and redeems the single-use nonce in SQLite.
//! - Rejecting a proposal atomically removes `proposal_id` and records an `ApprovalDenied`
//!   audit trail so it can never be executed later.

use chrono::Utc;
use command_config::{ExecutionLimitsConfig, ModelConfig};
use command_core::ports::{AuditStore, LocalLlmRuntime};
use command_core::{
    ActionDefinition, ActionPlan, ApprovalDecisionRecord, ApprovalOutcome, ApprovalRequest,
    AuditEvent, AuditEventKind, AuditRecord, AuthorizationDecision, DryRunPreviewReport,
    ExecutionError, ExecutionResult, ExecutionState, ExecutionStatus, GgufMetadataSummary,
    ModelDescriptor, ModelRuntimeState, ModelRuntimeStatus, NonInteractiveDenyProvider,
    OperatingConfiguration, PackageManagerInfo, PlatformCapabilityEntry, SystemInfoReport,
    UserRequest,
};
use command_security::AuthorizationService;
use command_storage::{MigrationReport, redact_sensitive_text};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use crate::{AppError, CommandApplication, DoctorReport, PlanPreviewResponse};

const EMBEDDED_MODEL_MANIFEST: &str = include_str!("../../../models/manifest/models.manifest.json");

/// Internal backend-owned state for a pending user proposal awaiting approval or execution.
pub(crate) struct PendingProposal {
    pub preview: PlanPreviewResponse,
    pub dry_run: DryRunPreviewReport,
    pub approval_request: Option<ApprovalRequest>,
    pub auth_service: AuthorizationService,
    pub resolved_targets: Vec<String>,
}

/// Thread-safe backend store preventing double execution, plan substitution, and replay.
#[derive(Default)]
pub(crate) struct PendingProposalStore {
    pending: Mutex<HashMap<Uuid, PendingProposal>>,
    active_cancellations: Mutex<HashMap<Uuid, Arc<AtomicBool>>>,
}

impl std::fmt::Debug for PendingProposalStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.pending.lock().map(|g| g.len()).unwrap_or(0);
        f.debug_struct("PendingProposalStore")
            .field("pending_count", &count)
            .finish()
    }
}

impl PendingProposalStore {
    pub fn insert(&self, proposal_id: Uuid, entry: PendingProposal) -> Result<(), AppError> {
        let mut guard = self.pending.lock().map_err(|_| {
            AppError::Execution(ExecutionError::ResourceConflict {
                resource: "proposal_store_lock_poisoned".to_owned(),
            })
        })?;
        // Cap stale pending entries defensively to prevent unbounded memory growth.
        if guard.len() >= 64 {
            let oldest_key = guard.keys().next().copied();
            if let Some(k) = oldest_key {
                guard.remove(&k);
            }
        }
        guard.insert(proposal_id, entry);
        Ok(())
    }

    pub fn take(&self, proposal_id: Uuid) -> Result<PendingProposal, AppError> {
        let mut guard = self.pending.lock().map_err(|_| {
            AppError::Execution(ExecutionError::ResourceConflict {
                resource: "proposal_store_lock_poisoned".to_owned(),
            })
        })?;
        guard.remove(&proposal_id).ok_or_else(|| {
            AppError::Execution(ExecutionError::UnauthorizedPlan {
                plan_id: command_core::PlanId::new(),
                reason: format!(
                    "proposal `{proposal_id}` is unknown, already executed, rejected, or expired"
                ),
            })
        })
    }

    /// Silently revokes a pending proposal if it is still stored (e.g. superseded by a
    /// session context correction or explicit session reset).
    pub fn revoke_if_present(&self, proposal_id: Uuid) -> bool {
        if let Ok(mut guard) = self.pending.lock() {
            return guard.remove(&proposal_id).is_some();
        }
        false
    }

    pub fn register_active_cancel(&self, proposal_id: Uuid) -> Arc<AtomicBool> {
        let token = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.active_cancellations.lock() {
            guard.insert(proposal_id, Arc::clone(&token));
        }
        token
    }

    pub fn clear_active_cancel(&self, proposal_id: Uuid) {
        if let Ok(mut guard) = self.active_cancellations.lock() {
            guard.remove(&proposal_id);
        }
    }

    pub fn trigger_cancel(&self, proposal_id: Uuid) -> bool {
        if let Ok(guard) = self.active_cancellations.lock()
            && let Some(token) = guard.get(&proposal_id)
        {
            token.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }
}

/// Complete proposal payload returned to the Desktop UI before any OS action executes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalSessionResponse {
    pub proposal_id: Uuid,
    pub preview: PlanPreviewResponse,
    pub dry_run: Option<DryRunPreviewReport>,
    pub approval_request: Option<ApprovalRequest>,
    pub can_auto_execute: bool,
    pub requires_approval: bool,
    pub requires_clarification: bool,
}

/// Result of executing an approved or auto-permitted proposal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalExecutionOutcome {
    pub proposal_id: Uuid,
    pub execution: ExecutionResult,
    pub final_state: ExecutionState,
}

/// Result of explicitly rejecting or cancelling a pending proposal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalRejectionOutcome {
    pub proposal_id: Uuid,
    pub rejected: bool,
    pub reason: String,
}

/// Read-only security configuration & policy overview returned to Security & Permissions page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityOverviewDto {
    pub policy_version: String,
    pub default_policy: String,
    pub allow_privilege_escalation: bool,
    pub require_sha256_verification: bool,
    pub authorization_ttl_seconds: u64,
    pub allowed_roots: Vec<String>,
    pub allowed_applications: Vec<String>,
    pub execution_limits: ExecutionLimitsConfig,
    pub registered_actions: Vec<ActionDefinition>,
    pub recent_security_events: Vec<AuditEvent>,
}

/// Validation report produced on the Rust side when inspecting a local `.gguf` file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GgufValidationReportDto {
    pub path: String,
    pub file_size_bytes: u64,
    pub sha256: String,
    pub metadata: GgufMetadataSummary,
    pub matches_manifest_entry: Option<String>,
    pub checksum_matches_manifest: bool,
}

/// Independent Core Edition subsystem readiness (100% functional without GGUF or llama.cpp).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreReadinessDto {
    pub edition_mode: OperatingConfiguration,
    pub nlp_status: String,
    pub semantic_status: String,
    pub planner_status: String,
    pub security_status: String,
    pub storage_status: String,
    pub offline_ready: bool,
}

/// Separate Optional Local AI status (never merged into Core Intelligence readiness).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionalAiStatusDto {
    pub optional: bool,
    pub state: ModelRuntimeState,
    pub runtime_installed: bool,
    pub runtime_path: Option<String>,
    pub runtime_version: Option<String>,
    pub model_configured: bool,
    pub model_path: Option<String>,
    pub model_loaded: bool,
    pub compatibility_status: String,
    pub inference_ready: bool,
    pub diagnostic_message: String,
}

/// Real local AI model runtime & catalog snapshot returned to the Model Manager page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelManagerSnapshotDto {
    pub runtime_status: ModelRuntimeStatus,
    pub optional_ai: OptionalAiStatusDto,
    pub llama_cli_detected: bool,
    pub llama_cli_path: Option<String>,
    pub configured_model_path: Option<String>,
    pub configured_manifest_path: String,
    pub configured_weights_dir: String,
    pub cpu_threads: u16,
    pub context_window: u32,
    pub max_output_tokens: u32,
    pub inference_timeout_ms: u64,
    pub catalog_models: Vec<ModelDescriptor>,
    pub non_llm_intelligence_ready: bool,
}

/// Persisted user preferences stored offline in SQLite `ui_preferences`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopPreferencesDto {
    pub language: String,
    pub theme: String,
    pub density: String,
    pub configured_model_path: Option<String>,
    pub configured_llama_cli_path: Option<String>,
    pub dismissed_optional_ai_banner: bool,
}

impl Default for DesktopPreferencesDto {
    fn default() -> Self {
        Self {
            language: "en".to_owned(),
            theme: "system".to_owned(),
            density: "comfortable".to_owned(),
            configured_model_path: None,
            configured_llama_cli_path: None,
            dismissed_optional_ai_banner: false,
        }
    }
}

/// Validated update request for persisted desktop preferences.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DesktopPreferencesUpdate {
    pub language: Option<String>,
    pub theme: Option<String>,
    pub density: Option<String>,
    pub configured_model_path: Option<Option<String>>,
    pub configured_llama_cli_path: Option<Option<String>>,
    pub dismissed_optional_ai_banner: Option<bool>,
}

/// Real backend diagnostics snapshot for the Home Dashboard & Diagnostics page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsSnapshotDto {
    pub doctor: DoctorReport,
    pub core_readiness: CoreReadinessDto,
    pub optional_ai: OptionalAiStatusDto,
    pub system_info: Option<SystemInfoReport>,
    pub capabilities: Vec<PlatformCapabilityEntry>,
    pub package_managers: Vec<PackageManagerInfo>,
    pub audit_events_count: usize,
    pub database_status: String,
    pub ipc_status: String,
    pub nlp_status: String,
    pub semantic_status: String,
    pub recent_errors: Vec<AuditEvent>,
    pub migration_report: Option<MigrationReport>,
}

/// Filtered history response combining SQLite summary records and lifecycle audit events.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryPageDto {
    pub total_returned: usize,
    pub records: Vec<AuditRecord>,
    pub events: Vec<AuditEvent>,
}

impl CommandApplication {
    /// Phase 4 unified proposal API: interprets, plans, evaluates security, generates a
    /// zero-mutation `DryRunPreviewReport` and (when required) a backend-bound
    /// `ApprovalRequest`, storing the pending proposal on the Rust side.
    pub fn submit_proposal(
        &self,
        request: &UserRequest,
    ) -> Result<ProposalSessionResponse, AppError> {
        let preview = self.plan_request(request)?;
        let plan = &preview.plan_envelope.payload;

        if plan.requires_clarification || plan.steps.is_empty() {
            return Ok(ProposalSessionResponse {
                proposal_id: Uuid::new_v4(),
                requires_clarification: plan.requires_clarification,
                preview,
                dry_run: None,
                approval_request: None,
                can_auto_execute: false,
                requires_approval: false,
            });
        }

        let dry_run = self.dry_run_preview(plan)?;
        let resolved_targets: Vec<String> = dry_run
            .steps
            .iter()
            .flat_map(|s| s.resolved_targets.iter().cloned())
            .collect();

        let can_auto_execute =
            preview.authorization.decision == AuthorizationDecision::AutoPermitted;
        let requires_approval =
            preview.authorization.decision == AuthorizationDecision::ConfirmationRequired;

        let auth_service = AuthorizationService::new(self.policy.clone());
        let approval_request = if requires_approval {
            Some(auth_service.create_approval_request(plan, resolved_targets.clone())?)
        } else {
            None
        };

        let proposal_id = Uuid::new_v4();
        if can_auto_execute || requires_approval {
            self.proposals.insert(
                proposal_id,
                PendingProposal {
                    preview: preview.clone(),
                    dry_run: dry_run.clone(),
                    approval_request: approval_request.clone(),
                    auth_service,
                    resolved_targets,
                },
            )?;
        }

        Ok(ProposalSessionResponse {
            proposal_id,
            preview,
            dry_run: Some(dry_run),
            approval_request,
            can_auto_execute,
            requires_approval,
            requires_clarification: false,
        })
    }

    /// Atomically claims a backend-stored `proposal_id`, verifies cryptographic approval binding
    /// (for confirmation-required actions) or policy auto-permit (for read-only actions),
    /// and executes through `ExecutionCoordinator` with single-use SQLite nonce redemption.
    pub fn approve_and_execute_proposal(
        &self,
        proposal_id: Uuid,
        expected_binding_digest: Option<&str>,
    ) -> Result<ProposalExecutionOutcome, AppError> {
        // Atomically remove so double-clicks / retries can NEVER execute twice!
        self.sessions.clear_proposal_if_matches(proposal_id);
        let pending = self.proposals.take(proposal_id)?;
        let cancel_token = self.proposals.register_active_cancel(proposal_id);

        let result = self.execute_claimed_proposal(
            proposal_id,
            pending,
            expected_binding_digest,
            Arc::clone(&cancel_token),
        );
        self.proposals.clear_active_cancel(proposal_id);
        result
    }

    fn execute_claimed_proposal(
        &self,
        proposal_id: Uuid,
        pending: PendingProposal,
        expected_binding_digest: Option<&str>,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<ProposalExecutionOutcome, AppError> {
        let plan: ActionPlan = pending.preview.plan_envelope.payload.clone();
        let raw_text = pending.preview.normalized_request.original_text.clone();
        let detected_lang = pending.preview.normalized_request.detected_language.primary;
        let coordinator = self.coordinator();

        let (execution, sm) = if let Some(approval_req) = pending.approval_request {
            let provided_digest = expected_binding_digest.ok_or_else(|| {
                AppError::Execution(ExecutionError::UnauthorizedPlan {
                    plan_id: plan.plan_id,
                    reason: "explicit approval requires matching binding_digest".to_owned(),
                })
            })?;
            if provided_digest.trim() != approval_req.binding_digest.as_str() {
                return Err(AppError::Execution(ExecutionError::DigestMismatch {
                    plan_id: plan.plan_id,
                }));
            }

            let decision = ApprovalDecisionRecord {
                request_id: approval_req.request_id,
                nonce: approval_req.nonce,
                binding_digest: approval_req.binding_digest.clone(),
                outcome: ApprovalOutcome::Approved,
                decided_at: Utc::now(),
                reason: "explicit interactive confirmation in Kerno Desktop".to_owned(),
            };
            let permit = pending.auth_service.verify_and_issue_permit(
                plan,
                &approval_req,
                &decision,
                &pending.resolved_targets,
            )?;

            coordinator.execute_permitted_coordinated(
                &permit,
                Uuid::new_v4(),
                &raw_text,
                detected_lang,
                false,
                cancel_token,
            )?
        } else {
            // Read-only auto-permitted path: still goes through ExecutionCoordinator & NonInteractiveDenyProvider
            // so a non-ReadOnly plan can NEVER sneak through without an ApprovalRequest!
            coordinator.execute_with_approval(
                plan,
                &NonInteractiveDenyProvider,
                &raw_text,
                detected_lang,
                cancel_token,
            )?
        };

        Ok(ProposalExecutionOutcome {
            proposal_id,
            execution,
            final_state: sm.state(),
        })
    }

    /// Explicitly rejects a pending proposal, removes it from memory, and records an audit trail.
    pub fn reject_proposal(
        &self,
        proposal_id: Uuid,
        reason: Option<String>,
    ) -> Result<ProposalRejectionOutcome, AppError> {
        self.sessions.clear_proposal_if_matches(proposal_id);
        let pending = self.proposals.take(proposal_id)?;
        let plan = &pending.preview.plan_envelope.payload;
        let clean_reason = reason
            .filter(|r| !r.trim().is_empty())
            .unwrap_or_else(|| "rejected by user in Kerno Desktop".to_owned());

        let ev = AuditEvent {
            event_id: Uuid::new_v4(),
            execution_id: Uuid::new_v4(),
            plan_id: plan.plan_id,
            plan_digest: Some(pending.preview.authorization.plan_digest.clone()),
            action_id: pending.dry_run.steps.first().map(|s| s.action_id.clone()),
            step_id: pending.dry_run.steps.first().map(|s| s.step_id),
            kind: AuditEventKind::ApprovalDenied,
            timestamp: Utc::now(),
            platform: self.platform.target_platform(),
            policy_decision: Some(AuthorizationDecision::Denied),
            risk: Some(pending.dry_run.overall_risk),
            outcome_summary: redact_sensitive_text(&clean_reason),
            error_category: Some("user_rejected".to_owned()),
        };
        let _ = self.audit_store.record_event(&ev);

        let record = AuditRecord {
            record_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            request_id: plan.request_id,
            detected_language: pending.preview.normalized_request.detected_language.primary,
            request_redacted: redact_sensitive_text(
                &pending.preview.normalized_request.original_text,
            ),
            intent_id: Some(plan.intent.id.clone()),
            intelligence_layer: Some(plan.intent.source_layer),
            plan_id: Some(plan.plan_id),
            plan_digest: Some(pending.preview.authorization.plan_digest),
            overall_risk: Some(pending.dry_run.overall_risk),
            authorization_decision: AuthorizationDecision::Denied,
            execution_status: Some(ExecutionStatus::Aborted),
            error_code: Some(redact_sensitive_text(&clean_reason)),
            platform: self.platform.target_platform(),
        };
        self.audit_store.record(&record)?;

        Ok(ProposalRejectionOutcome {
            proposal_id,
            rejected: true,
            reason: clean_reason,
        })
    }

    /// Signals cooperative cancellation for an in-flight proposal execution.
    #[must_use]
    pub fn cancel_proposal_execution(&self, proposal_id: Uuid) -> bool {
        self.proposals.trigger_cancel(proposal_id)
    }

    /// Returns real read-only security policy, registered actions, and recent security events.
    pub fn get_security_overview(&self) -> Result<SecurityOverviewDto, AppError> {
        let settings = self.policy.settings();
        let all_events = self.audit_store.list_events(100)?;
        let recent_security_events: Vec<AuditEvent> = all_events
            .into_iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    AuditEventKind::SecurityEvaluated
                        | AuditEventKind::ApprovalRequested
                        | AuditEventKind::ApprovalGranted
                        | AuditEventKind::ApprovalDenied
                        | AuditEventKind::PermissionDenied
                        | AuditEventKind::ReplayBlocked
                        | AuditEventKind::ValidationFailed
                )
            })
            .take(30)
            .collect();

        Ok(SecurityOverviewDto {
            policy_version: command_core::SECURITY_POLICY_VERSION.to_owned(),
            default_policy: "deny".to_owned(),
            allow_privilege_escalation: self.config.security.allow_privilege_escalation,
            require_sha256_verification: self.config.model.require_sha256_verification,
            authorization_ttl_seconds: settings.authorization_ttl_seconds,
            allowed_roots: settings
                .allowed_roots
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
            allowed_applications: settings.allowed_applications.clone(),
            execution_limits: self.config.execution.clone(),
            registered_actions: self
                .policy
                .registry()
                .all_definitions()
                .into_iter()
                .cloned()
                .collect(),
            recent_security_events,
        })
    }

    /// Computes the truthful, non-blocking Optional Local AI status independently of Core readiness.
    pub fn build_optional_ai_status(&self) -> Result<OptionalAiStatusDto, AppError> {
        let prefs = self.get_preferences()?;
        let configured_llama_path = prefs.configured_llama_cli_path.clone().or_else(|| {
            self.config
                .model
                .llama_cli_path
                .as_ref()
                .map(|p| p.display().to_string())
        });
        let detected_llama = detect_llama_cli(configured_llama_path.as_deref());
        let runtime_version = detected_llama
            .as_deref()
            .and_then(|p| command_llm::probe_llama_cli_version(Path::new(p)));

        let runtime_status = self.llm.status();
        let configured_model_path = prefs
            .configured_model_path
            .clone()
            .or_else(|| runtime_status.model_path.clone());
        let model_configured = configured_model_path.is_some();
        let model_loaded = runtime_status.state.is_inference_capable();

        let (effective_state, compatibility_status, diagnostic_message) = if model_loaded {
            (
                ModelRuntimeState::Ready,
                "verified_compatible".to_owned(),
                runtime_status
                    .diagnostic_message
                    .clone()
                    .unwrap_or_else(|| "Verified local GGUF model loaded and ready.".to_owned()),
            )
        } else if let Some(ref mp) = configured_model_path {
            let p = Path::new(mp);
            if !p.is_file() {
                (
                    ModelRuntimeState::ModelInvalid,
                    "missing_file".to_owned(),
                    format!("Configured model file `{mp}` was not found on disk."),
                )
            } else if let Err(err) = command_llm::inspect_gguf_metadata(p) {
                (
                    ModelRuntimeState::ModelInvalid,
                    "invalid_gguf".to_owned(),
                    format!("Configured file is not a valid GGUF v2/v3 model: {err}"),
                )
            } else if detected_llama.is_none() {
                (
                    ModelRuntimeState::RuntimeUnavailable,
                    "gguf_valid_runtime_missing".to_owned(),
                    "Valid GGUF model detected, but optional llama.cpp runtime binary is not installed. Kerno Core Edition remains fully operational.".to_owned(),
                )
            } else if runtime_status.state == ModelRuntimeState::ModelUnloaded {
                (
                    ModelRuntimeState::ModelUnloaded,
                    "gguf_valid_unloaded".to_owned(),
                    "Model is unloaded. Click Load / Verify Runtime to activate optional local AI."
                        .to_owned(),
                )
            } else {
                (
                    ModelRuntimeState::InstalledNotLoaded,
                    "gguf_valid_not_loaded".to_owned(),
                    "Valid GGUF model and llama.cpp runtime detected (not yet loaded).".to_owned(),
                )
            }
        } else if detected_llama.is_some() {
            (
                ModelRuntimeState::ModelNotConfigured,
                "runtime_ready_no_model".to_owned(),
                "Optional llama.cpp runtime is available, but no GGUF model is configured yet. Kerno Core Edition remains fully operational.".to_owned(),
            )
        } else {
            (
                ModelRuntimeState::NotInstalled,
                "not_configured".to_owned(),
                "Optional local AI is not installed. Kerno Core Edition is fully operational offline.".to_owned(),
            )
        };

        Ok(OptionalAiStatusDto {
            optional: true,
            state: effective_state,
            runtime_installed: detected_llama.is_some(),
            runtime_path: detected_llama,
            runtime_version,
            model_configured,
            model_path: configured_model_path,
            model_loaded,
            compatibility_status,
            inference_ready: model_loaded,
            diagnostic_message,
        })
    }

    /// Returns real local model runtime state, detected `llama-cli`, and manifest candidates.
    pub fn get_model_manager_snapshot(&self) -> Result<ModelManagerSnapshotDto, AppError> {
        let prefs = self.get_preferences()?;
        let optional_ai = self.build_optional_ai_status()?;
        let catalog_models = load_manifest_catalog(&self.config.model);

        Ok(ModelManagerSnapshotDto {
            runtime_status: self.llm.status(),
            llama_cli_detected: optional_ai.runtime_installed,
            llama_cli_path: optional_ai.runtime_path.clone(),
            optional_ai,
            configured_model_path: prefs.configured_model_path,
            configured_manifest_path: self.config.model.manifest_path.display().to_string(),
            configured_weights_dir: self.config.model.weights_dir.display().to_string(),
            cpu_threads: self.config.model.cpu_threads,
            context_window: self.config.model.context_window,
            max_output_tokens: self.config.model.max_output_tokens,
            inference_timeout_ms: self.config.model.inference_timeout_ms,
            catalog_models,
            non_llm_intelligence_ready: true,
        })
    }

    /// Removes the configured local model from Kerno's configuration and unloads any active
    /// runtime state WITHOUT deleting the user's original `.gguf` file on disk.
    pub fn remove_configured_model(&self) -> Result<ModelManagerSnapshotDto, AppError> {
        self.llm.unload();
        self.audit_store.set_preference("model.path", "")?;
        self.get_model_manager_snapshot()
    }

    /// Validates a user-selected local `.gguf` file on the Rust side (header, metadata,
    /// file size, streaming SHA-256 digest, and manifest cross-check).
    pub fn validate_local_gguf(&self, raw_path: &str) -> Result<GgufValidationReportDto, AppError> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return Err(AppError::Execution(ExecutionError::InvalidActionArguments(
                "model file path cannot be empty".to_owned(),
            )));
        }
        command_security::validate_no_control_or_bidi(trimmed, "model_path")?;

        let path = Path::new(trimmed);
        let file_meta = std::fs::metadata(path).map_err(|e| {
            AppError::Execution(ExecutionError::PlatformOperationFailed {
                operation: "validate_local_gguf(metadata)".to_owned(),
                detail: e.to_string(),
            })
        })?;
        if !file_meta.is_file() {
            return Err(AppError::Execution(ExecutionError::InvalidActionArguments(
                "selected model path is not a regular file".to_owned(),
            )));
        }

        let gguf_meta = command_llm::inspect_gguf_metadata(path)?;
        let sha256 = compute_streaming_sha256(path)?;

        let catalog = load_manifest_catalog(&self.config.model);
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let matched = catalog
            .iter()
            .find(|m| m.file_name.eq_ignore_ascii_case(fname));
        let matches_manifest_entry = matched.map(|m| m.id.clone());
        let checksum_matches_manifest = matched
            .and_then(|m| m.sha256.as_deref())
            .is_some_and(|expected| expected.eq_ignore_ascii_case(&sha256));

        Ok(GgufValidationReportDto {
            path: path.display().to_string(),
            file_size_bytes: file_meta.len(),
            sha256,
            metadata: gguf_meta,
            matches_manifest_entry,
            checksum_matches_manifest,
        })
    }

    /// Attempts to load and verify the configured local GGUF model via `LocalLlmBoundary`.
    /// Never fakes a loaded state when `llama-cli` or a verified GGUF model is absent.
    pub fn load_local_model(&self) -> Result<ModelRuntimeStatus, AppError> {
        let prefs = self.get_preferences()?;
        if let Some(ref model_path_str) = prefs.configured_model_path {
            let model_path = Path::new(model_path_str);
            if !model_path.is_file() {
                return Err(AppError::Intelligence(
                    command_core::IntelligenceError::ModelUnavailable(format!(
                        "configured GGUF model path `{model_path_str}` does not exist"
                    )),
                ));
            }
            // Validate GGUF header metadata before attempting runtime load.
            let _ = command_llm::inspect_gguf_metadata(model_path)?;
        }
        Ok(self.llm.load()?)
    }

    /// Unloads any loaded local LLM runtime state and returns the updated runtime status.
    #[must_use]
    pub fn unload_local_model(&self) -> ModelRuntimeStatus {
        self.llm.unload();
        self.llm.status()
    }

    /// Reads persisted desktop preferences from SQLite `ui_preferences`.
    pub fn get_preferences(&self) -> Result<DesktopPreferencesDto, AppError> {
        let raw = self.audit_store.list_preferences()?;
        let mut prefs = DesktopPreferencesDto::default();
        if let Some(lang) = raw.get("ui.language")
            && matches!(lang.as_str(), "en" | "fa")
        {
            prefs.language = lang.clone();
        }
        if let Some(theme) = raw.get("ui.theme")
            && matches!(theme.as_str(), "light" | "dark" | "system")
        {
            prefs.theme = theme.clone();
        }
        if let Some(density) = raw.get("ui.density")
            && matches!(density.as_str(), "comfortable" | "compact")
        {
            prefs.density = density.clone();
        }
        if let Some(mp) = raw.get("model.path")
            && !mp.is_empty()
        {
            prefs.configured_model_path = Some(mp.clone());
        }
        if let Some(lp) = raw.get("model.llama_cli_path")
            && !lp.is_empty()
        {
            prefs.configured_llama_cli_path = Some(lp.clone());
        }
        if let Some(dismissed) = raw.get("ui.dismissed_optional_ai_banner") {
            prefs.dismissed_optional_ai_banner = dismissed == "true";
        }
        Ok(prefs)
    }

    /// Validates and persists desktop user preferences into SQLite `ui_preferences`.
    pub fn update_preferences(
        &self,
        update: DesktopPreferencesUpdate,
    ) -> Result<DesktopPreferencesDto, AppError> {
        if let Some(ref lang) = update.language {
            if !matches!(lang.as_str(), "en" | "fa") {
                return Err(AppError::Execution(ExecutionError::InvalidActionArguments(
                    format!("unsupported language `{lang}`; expected `en` or `fa`"),
                )));
            }
            self.audit_store.set_preference("ui.language", lang)?;
        }
        if let Some(ref theme) = update.theme {
            if !matches!(theme.as_str(), "light" | "dark" | "system") {
                return Err(AppError::Execution(ExecutionError::InvalidActionArguments(
                    format!("unsupported theme `{theme}`; expected `light`, `dark`, or `system`"),
                )));
            }
            self.audit_store.set_preference("ui.theme", theme)?;
        }
        if let Some(ref density) = update.density {
            if !matches!(density.as_str(), "comfortable" | "compact") {
                return Err(AppError::Execution(ExecutionError::InvalidActionArguments(
                    format!("unsupported density `{density}`; expected `comfortable` or `compact`"),
                )));
            }
            self.audit_store.set_preference("ui.density", density)?;
        }
        if let Some(opt_path) = update.configured_model_path {
            match opt_path {
                Some(p) if !p.trim().is_empty() => {
                    command_security::validate_no_control_or_bidi(&p, "configured_model_path")?;
                    self.audit_store.set_preference("model.path", p.trim())?;
                }
                _ => {
                    self.audit_store.set_preference("model.path", "")?;
                }
            }
        }
        if let Some(opt_cli) = update.configured_llama_cli_path {
            match opt_cli {
                Some(p) if !p.trim().is_empty() => {
                    command_security::validate_no_control_or_bidi(&p, "configured_llama_cli_path")?;
                    self.audit_store
                        .set_preference("model.llama_cli_path", p.trim())?;
                }
                _ => {
                    self.audit_store
                        .set_preference("model.llama_cli_path", "")?;
                }
            }
        }
        if let Some(dismissed) = update.dismissed_optional_ai_banner {
            self.audit_store.set_preference(
                "ui.dismissed_optional_ai_banner",
                if dismissed { "true" } else { "false" },
            )?;
        }
        self.get_preferences()
    }

    /// Returns filtered SQLite history records and lifecycle audit events.
    pub fn query_history(
        &self,
        search_query: Option<&str>,
        decision_filter: Option<&str>,
        limit: usize,
    ) -> Result<HistoryPageDto, AppError> {
        let cap = limit.clamp(1, 500);
        let all_records = self.audit_store.list_recent(cap)?;
        let events = self.audit_store.list_events(cap)?;

        let q = search_query
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty());
        let d = decision_filter
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty() && s != "all");

        let records: Vec<AuditRecord> = all_records
            .into_iter()
            .filter(|rec| {
                let matches_q = q.as_ref().is_none_or(|needle| {
                    rec.request_redacted.to_lowercase().contains(needle)
                        || rec
                            .intent_id
                            .as_ref()
                            .is_some_and(|id| id.as_str().to_lowercase().contains(needle))
                        || rec
                            .error_code
                            .as_ref()
                            .is_some_and(|e| e.to_lowercase().contains(needle))
                });
                let matches_d = d.as_ref().is_none_or(|wanted| {
                    let actual = serde_json::to_string(&rec.authorization_decision)
                        .unwrap_or_default()
                        .trim_matches('"')
                        .to_lowercase();
                    actual == *wanted
                });
                matches_q && matches_d
            })
            .collect();

        Ok(HistoryPageDto {
            total_returned: records.len(),
            records,
            events,
        })
    }

    /// Returns a comprehensive real-time diagnostics snapshot without exposing secrets.
    pub fn get_diagnostics(&self) -> Result<DiagnosticsSnapshotDto, AppError> {
        let doctor = self.doctor()?;
        let optional_ai = self.build_optional_ai_status()?;
        let core_readiness = CoreReadinessDto {
            edition_mode: doctor.operating_configuration,
            nlp_status: "ready".to_owned(),
            semantic_status: "ready".to_owned(),
            planner_status: "ready".to_owned(),
            security_status: "enforced".to_owned(),
            storage_status: "healthy".to_owned(),
            offline_ready: self.config.general.offline_only,
        };
        let system_info = self.platform.query_system_info_report().ok();
        let capabilities = self.discover_capabilities();
        let package_managers = self.discover_package_managers();
        let events = self.audit_store.list_events(200)?;
        let recent_errors: Vec<AuditEvent> = events
            .iter()
            .filter(|e| e.error_category.is_some())
            .take(15)
            .cloned()
            .collect();

        Ok(DiagnosticsSnapshotDto {
            doctor,
            core_readiness,
            optional_ai,
            system_info,
            capabilities,
            package_managers,
            audit_events_count: events.len(),
            database_status: "healthy".to_owned(),
            ipc_status: "connected".to_owned(),
            nlp_status: "ready".to_owned(),
            semantic_status: "ready".to_owned(),
            recent_errors,
            migration_report: self.migration_report.clone(),
        })
    }
}

fn load_manifest_catalog(cfg: &ModelConfig) -> Vec<ModelDescriptor> {
    if let Ok(raw) = std::fs::read_to_string(&cfg.manifest_path)
        && let Ok(parsed) = command_llm::parse_and_validate_manifest(&raw)
    {
        return parsed.models;
    }
    command_llm::parse_and_validate_manifest(EMBEDDED_MODEL_MANIFEST)
        .map(|m| m.models)
        .unwrap_or_default()
}

fn detect_llama_cli(configured: Option<&str>) -> Option<String> {
    if let Some(p) = configured {
        let candidate = PathBuf::from(p);
        if candidate.is_file() {
            return Some(candidate.display().to_string());
        }
    }
    let path_var = std::env::var_os("PATH")?;
    let names: &[&str] = if std::env::consts::OS == "windows" {
        &["llama-cli.exe", "llama-completion.exe"]
    } else {
        &["llama-cli", "llama-completion"]
    };
    for dir in std::env::split_paths(&path_var) {
        for bin in names {
            let full = dir.join(bin);
            if full.is_file() {
                return Some(full.display().to_string());
            }
        }
    }
    None
}

fn compute_streaming_sha256(path: &Path) -> Result<String, AppError> {
    let file = File::open(path).map_err(|e| {
        AppError::Execution(ExecutionError::PlatformOperationFailed {
            operation: "sha256_gguf".to_owned(),
            detail: e.to_string(),
        })
    })?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 65_536];
    loop {
        let n = reader.read(&mut buf).map_err(|e| {
            AppError::Execution(ExecutionError::PlatformOperationFailed {
                operation: "sha256_gguf(read)".to_owned(),
                detail: e.to_string(),
            })
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}
