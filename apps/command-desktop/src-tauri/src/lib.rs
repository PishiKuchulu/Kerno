//! Tauri 2 Desktop Application & IPC Bridge for Kerno.
//!
//! Architectural & security invariants:
//! - `DesktopIpcBridge` delegates ALL business logic, NLP/semantic routing, planning,
//!   security policy evaluation, single-use approval binding, OS execution, preferences,
//!   and SQLite persistence exclusively to `command_app::CommandApplication`.
//! - Every `#[tauri::command]` handler validates input, runs blocking Rust core work on
//!   `tauri::async_runtime::spawn_blocking` (keeping the WebView UI thread responsive),
//!   and returns structured, serializable `IpcErrorDto` errors.
//! - The frontend NEVER receives shell execution capability, NEVER constructs or signs
//!   approval permits, and CANNOT bypass `PendingProposalStore` or `DefaultSecurityPolicy`.

use command_app::{
    AppError, CommandApplication, DesktopPreferencesDto, DesktopPreferencesUpdate,
    DiagnosticsSnapshotDto, DoctorReport, GgufValidationReportDto, HistoryPageDto,
    ModelManagerSnapshotDto, PlanPreviewResponse, ProposalExecutionOutcome,
    ProposalRejectionOutcome, ProposalSessionResponse, SecurityOverviewDto,
};
use command_config::CommandConfig;
use command_core::{
    AuditEvent, AuditRecord, DryRunPreviewReport, ExecutionError, ExecutionResult,
    IntelligenceResult, LanguageCode, ModelRuntimeStatus, PackageManagerInfo, PlanDigest,
    PlatformCapabilityEntry, PolicyViolationKind, RequestSource, UserRequest,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::Manager;
use uuid::Uuid;

/// Structured error DTO returned across Tauri IPC instead of opaque strings or panics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcErrorDto {
    pub code: String,
    pub category: String,
    pub message: String,
}

impl From<AppError> for IpcErrorDto {
    fn from(err: AppError) -> Self {
        let (code, category) = match &err {
            AppError::Config(_) => ("config_error", "configuration"),
            AppError::Storage(_) => ("storage_error", "storage"),
            AppError::Domain(_) => ("invalid_input", "validation"),
            AppError::Intelligence(_) => ("intelligence_error", "intelligence"),
            AppError::Model(_) => ("model_error", "model"),
            AppError::Execution(exec) => match exec {
                ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::AmbiguousDestructiveIntent,
                    ..
                } => ("clarification_required", "security"),
                ExecutionError::PolicyViolation { .. } => ("policy_violation", "security"),
                ExecutionError::UnauthorizedPlan { .. } => ("approval_required", "authorization"),
                ExecutionError::DigestMismatch { .. } => ("digest_mismatch", "authorization"),
                ExecutionError::AuthorizationExpired { .. } => {
                    ("authorization_expired", "authorization")
                }
                ExecutionError::ApprovalReplayDetected { .. } => {
                    ("approval_replay_blocked", "authorization")
                }
                ExecutionError::ElevationRequired { .. } => ("elevation_required", "security"),
                ExecutionError::UnregisteredAction { .. } => ("unregistered_action", "security"),
                ExecutionError::SymlinkEscapeBlocked { .. } => ("symlink_blocked", "security"),
                ExecutionError::DestinationConflict { .. } => {
                    ("destination_conflict", "filesystem")
                }
                ExecutionError::Cancelled => ("cancelled", "execution"),
                ExecutionError::Timeout { .. } => ("timeout", "execution"),
                ExecutionError::ResourceConflict { .. } => ("resource_conflict", "execution"),
                ExecutionError::PlatformUnsupported { .. }
                | ExecutionError::UnsupportedOnPlatform { .. } => {
                    ("platform_unsupported", "platform")
                }
                _ => ("execution_error", "execution"),
            },
        };
        Self {
            code: code.to_owned(),
            category: category.to_owned(),
            message: err.to_string(),
        }
    }
}

/// IPC payload sent by the React/TypeScript frontend to interpret or submit a command proposal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanIpcRequest {
    pub raw_text: String,
    pub locale_hint: Option<LanguageCode>,
    pub working_directory: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

/// IPC payload sent by the frontend after interactive user confirmation in the UI dialog
/// (legacy direct-digest API kept compatible alongside `approve_and_execute_proposal`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteIpcRequest {
    pub preview: PlanPreviewResponse,
    pub confirmed_digest: String,
    pub user_confirmed: bool,
    pub dry_run: bool,
}

/// IPC payload to approve & execute a backend-held proposal via its single-use `binding_digest`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveProposalIpcRequest {
    pub proposal_id: String,
    pub binding_digest: Option<String>,
}

/// IPC payload to reject a pending proposal and record the rejection in SQLite audit storage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RejectProposalIpcRequest {
    pub proposal_id: String,
    pub reason: Option<String>,
}

/// IPC payload for querying filtered SQLite history.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryQueryIpcRequest {
    pub search_query: Option<String>,
    pub decision_filter: Option<String>,
    pub limit: Option<usize>,
}

/// Thin desktop IPC bridge delegating all domain operations to `CommandApplication`.
#[derive(Debug)]
pub struct DesktopIpcBridge {
    app: CommandApplication,
}

impl DesktopIpcBridge {
    #[must_use]
    pub const fn new(app: CommandApplication) -> Self {
        Self { app }
    }

    /// Validates raw user text and builds a `UserRequest` tagged `RequestSource::DesktopGui`.
    fn parse_user_request(req: PlanIpcRequest) -> Result<UserRequest, AppError> {
        Ok(UserRequest::new(
            req.raw_text,
            RequestSource::DesktopGui,
            req.locale_hint,
            req.working_directory,
        )?)
    }

    fn parse_uuid(raw: &str, field: &str) -> Result<Uuid, IpcErrorDto> {
        Uuid::parse_str(raw.trim()).map_err(|_| IpcErrorDto {
            code: "invalid_uuid".to_owned(),
            category: "validation".to_owned(),
            message: format!("invalid UUID for `{field}`"),
        })
    }

    /// IPC command: `interpret_command` (intelligence pipeline without OS execution)
    pub fn interpret_command(&self, req: PlanIpcRequest) -> Result<IntelligenceResult, AppError> {
        let user_req = Self::parse_user_request(req)?;
        self.app.interpret_request(&user_req)
    }

    /// IPC command: `plan_command`
    pub fn plan_command(&self, req: PlanIpcRequest) -> Result<PlanPreviewResponse, AppError> {
        let user_req = Self::parse_user_request(req)?;
        self.app.plan_request(&user_req)
    }

    /// IPC command: `dry_run_preview` (zero-mutation trusted preview)
    pub fn dry_run_preview(&self, req: PlanIpcRequest) -> Result<DryRunPreviewReport, AppError> {
        let user_req = Self::parse_user_request(req)?;
        let (_plan, report) = self.app.preview_request(&user_req)?;
        Ok(report)
    }

    /// IPC command: `submit_proposal` (primary Phase 4+7 flow: optional session-scoped context ->
    /// interpret -> plan -> dry-run -> backend-stored `PendingProposal` + optional cryptographic `ApprovalRequest`)
    pub fn submit_proposal(
        &self,
        req: PlanIpcRequest,
    ) -> Result<ProposalSessionResponse, AppError> {
        let parsed_session = req
            .session_id
            .as_deref()
            .and_then(|raw| Uuid::parse_str(raw.trim()).ok());
        let user_req = Self::parse_user_request(req)?;
        if let Some(sid) = parsed_session {
            self.app.submit_proposal_in_session(sid, &user_req)
        } else {
            self.app.submit_proposal(&user_req)
        }
    }

    /// IPC command: `reset_conversation_session`
    pub fn reset_conversation_session(&self, session_id: &str) -> Result<bool, IpcErrorDto> {
        let sid = Self::parse_uuid(session_id, "session_id")?;
        Ok(self.app.reset_session(sid))
    }

    /// IPC command: `approve_and_execute_proposal` (atomically claims backend proposal,
    /// validates SHA-256 binding digest & single-use SQLite nonce, executes safely)
    pub fn approve_and_execute_proposal(
        &self,
        req: ApproveProposalIpcRequest,
    ) -> Result<ProposalExecutionOutcome, IpcErrorDto> {
        let id = Self::parse_uuid(&req.proposal_id, "proposal_id")?;
        self.app
            .approve_and_execute_proposal(id, req.binding_digest.as_deref())
            .map_err(IpcErrorDto::from)
    }

    /// IPC command: `reject_proposal` (removes pending proposal & persists audit record)
    pub fn reject_proposal(
        &self,
        req: RejectProposalIpcRequest,
    ) -> Result<ProposalRejectionOutcome, IpcErrorDto> {
        let id = Self::parse_uuid(&req.proposal_id, "proposal_id")?;
        self.app
            .reject_proposal(id, req.reason)
            .map_err(IpcErrorDto::from)
    }

    /// IPC command: `cancel_proposal_execution`
    pub fn cancel_proposal_execution(&self, proposal_id: &str) -> Result<bool, IpcErrorDto> {
        let id = Self::parse_uuid(proposal_id, "proposal_id")?;
        Ok(self.app.cancel_proposal_execution(id))
    }

    /// IPC command: `execute_planned_command`
    pub fn execute_planned_command(
        &self,
        req: ExecuteIpcRequest,
    ) -> Result<ExecutionResult, AppError> {
        let digest = PlanDigest::from_hex(req.confirmed_digest)?;
        self.app
            .execute_plan(&req.preview, &digest, req.user_confirmed, req.dry_run)
    }

    /// IPC command: `get_security_overview`
    pub fn get_security_overview(&self) -> Result<SecurityOverviewDto, AppError> {
        self.app.get_security_overview()
    }

    /// IPC command: `get_model_manager_snapshot`
    pub fn get_model_manager_snapshot(&self) -> Result<ModelManagerSnapshotDto, AppError> {
        self.app.get_model_manager_snapshot()
    }

    /// IPC command: `validate_local_gguf`
    pub fn validate_local_gguf(&self, path: &str) -> Result<GgufValidationReportDto, AppError> {
        self.app.validate_local_gguf(path)
    }

    /// IPC command: `load_local_model`
    pub fn load_local_model(&self) -> Result<ModelRuntimeStatus, AppError> {
        self.app.load_local_model()
    }

    /// IPC command: `unload_local_model`
    #[must_use]
    pub fn unload_local_model(&self) -> ModelRuntimeStatus {
        self.app.unload_local_model()
    }

    /// IPC command: `remove_configured_model` (unloads & removes from config without deleting disk file)
    pub fn remove_configured_model(&self) -> Result<ModelManagerSnapshotDto, AppError> {
        self.app.remove_configured_model()
    }

    /// IPC command: `get_preferences`
    pub fn get_preferences(&self) -> Result<DesktopPreferencesDto, AppError> {
        self.app.get_preferences()
    }

    /// IPC command: `update_preferences`
    pub fn update_preferences(
        &self,
        update: DesktopPreferencesUpdate,
    ) -> Result<DesktopPreferencesDto, AppError> {
        self.app.update_preferences(update)
    }

    /// IPC command: `query_history`
    pub fn query_history(&self, req: HistoryQueryIpcRequest) -> Result<HistoryPageDto, AppError> {
        self.app.query_history(
            req.search_query.as_deref(),
            req.decision_filter.as_deref(),
            req.limit.unwrap_or(100),
        )
    }

    /// IPC command: `get_diagnostics`
    pub fn get_diagnostics(&self) -> Result<DiagnosticsSnapshotDto, AppError> {
        self.app.get_diagnostics()
    }

    /// IPC command: `list_capabilities`
    #[must_use]
    pub fn list_capabilities(&self) -> Vec<PlatformCapabilityEntry> {
        self.app.discover_capabilities()
    }

    /// IPC command: `discover_package_managers`
    #[must_use]
    pub fn discover_package_managers(&self) -> Vec<PackageManagerInfo> {
        self.app.discover_package_managers()
    }

    /// IPC command: `get_model_status`
    #[must_use]
    pub fn get_model_status(&self) -> ModelRuntimeStatus {
        self.app.model_status()
    }

    /// IPC command: `get_doctor_report`
    pub fn get_doctor_report(&self) -> Result<DoctorReport, AppError> {
        self.app.doctor()
    }

    /// IPC command: `list_audit_history`
    pub fn list_audit_history(&self, limit: usize) -> Result<Vec<AuditRecord>, AppError> {
        self.app.list_history(limit)
    }

    /// IPC command: `list_audit_events`
    pub fn list_audit_events(&self, limit: usize) -> Result<Vec<AuditEvent>, AppError> {
        self.app.list_audit_events(limit)
    }
}

/// Shared Tauri managed state wrapper.
struct SharedBridge(Arc<DesktopIpcBridge>);

async fn run_blocking<T, F>(bridge: Arc<DesktopIpcBridge>, task: F) -> Result<T, IpcErrorDto>
where
    T: Send + 'static,
    F: FnOnce(&DesktopIpcBridge) -> Result<T, IpcErrorDto> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || task(&bridge))
        .await
        .map_err(|e| IpcErrorDto {
            code: "task_join_error".to_owned(),
            category: "runtime".to_owned(),
            message: format!("background worker error: {e}"),
        })?
}

#[tauri::command]
async fn submit_proposal(
    state: tauri::State<'_, SharedBridge>,
    request: PlanIpcRequest,
) -> Result<ProposalSessionResponse, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, move |b| {
        b.submit_proposal(request).map_err(IpcErrorDto::from)
    })
    .await
}

#[tauri::command]
async fn approve_and_execute_proposal(
    state: tauri::State<'_, SharedBridge>,
    request: ApproveProposalIpcRequest,
) -> Result<ProposalExecutionOutcome, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, move |b| b.approve_and_execute_proposal(request)).await
}

#[tauri::command]
async fn reject_proposal(
    state: tauri::State<'_, SharedBridge>,
    request: RejectProposalIpcRequest,
) -> Result<ProposalRejectionOutcome, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, move |b| b.reject_proposal(request)).await
}

#[tauri::command]
async fn cancel_proposal_execution(
    state: tauri::State<'_, SharedBridge>,
    proposal_id: String,
) -> Result<bool, IpcErrorDto> {
    state.0.cancel_proposal_execution(&proposal_id)
}

#[tauri::command]
async fn get_diagnostics(
    state: tauri::State<'_, SharedBridge>,
) -> Result<DiagnosticsSnapshotDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| b.get_diagnostics().map_err(IpcErrorDto::from)).await
}

#[tauri::command]
async fn get_security_overview(
    state: tauri::State<'_, SharedBridge>,
) -> Result<SecurityOverviewDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| {
        b.get_security_overview().map_err(IpcErrorDto::from)
    })
    .await
}

#[tauri::command]
async fn get_model_manager_snapshot(
    state: tauri::State<'_, SharedBridge>,
) -> Result<ModelManagerSnapshotDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| {
        b.get_model_manager_snapshot().map_err(IpcErrorDto::from)
    })
    .await
}

#[tauri::command]
async fn validate_local_gguf(
    state: tauri::State<'_, SharedBridge>,
    path: String,
) -> Result<GgufValidationReportDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, move |b| {
        b.validate_local_gguf(&path).map_err(IpcErrorDto::from)
    })
    .await
}

#[tauri::command]
async fn load_local_model(
    state: tauri::State<'_, SharedBridge>,
) -> Result<ModelRuntimeStatus, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| b.load_local_model().map_err(IpcErrorDto::from)).await
}

#[tauri::command]
async fn unload_local_model(
    state: tauri::State<'_, SharedBridge>,
) -> Result<ModelRuntimeStatus, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| Ok(b.unload_local_model())).await
}

#[tauri::command]
async fn remove_configured_model(
    state: tauri::State<'_, SharedBridge>,
) -> Result<ModelManagerSnapshotDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| {
        b.remove_configured_model().map_err(IpcErrorDto::from)
    })
    .await
}

#[tauri::command]
async fn query_history(
    state: tauri::State<'_, SharedBridge>,
    request: HistoryQueryIpcRequest,
) -> Result<HistoryPageDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, move |b| {
        b.query_history(request).map_err(IpcErrorDto::from)
    })
    .await
}

#[tauri::command]
async fn get_preferences(
    state: tauri::State<'_, SharedBridge>,
) -> Result<DesktopPreferencesDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| b.get_preferences().map_err(IpcErrorDto::from)).await
}

#[tauri::command]
async fn update_preferences(
    state: tauri::State<'_, SharedBridge>,
    update: DesktopPreferencesUpdate,
) -> Result<DesktopPreferencesDto, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, move |b| {
        b.update_preferences(update).map_err(IpcErrorDto::from)
    })
    .await
}

#[tauri::command]
async fn list_capabilities(
    state: tauri::State<'_, SharedBridge>,
) -> Result<Vec<PlatformCapabilityEntry>, IpcErrorDto> {
    Ok(state.0.list_capabilities())
}

#[tauri::command]
async fn discover_package_managers(
    state: tauri::State<'_, SharedBridge>,
) -> Result<Vec<PackageManagerInfo>, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| Ok(b.discover_package_managers())).await
}

#[tauri::command]
async fn get_model_status(
    state: tauri::State<'_, SharedBridge>,
) -> Result<ModelRuntimeStatus, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| Ok(b.get_model_status())).await
}

#[tauri::command]
async fn get_doctor_report(
    state: tauri::State<'_, SharedBridge>,
) -> Result<DoctorReport, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, |b| b.get_doctor_report().map_err(IpcErrorDto::from)).await
}

#[tauri::command]
async fn reset_conversation_session(
    state: tauri::State<'_, SharedBridge>,
    session_id: String,
) -> Result<bool, IpcErrorDto> {
    let bridge = Arc::clone(&state.0);
    run_blocking(bridge, move |b| b.reset_conversation_session(&session_id)).await
}

/// Initializes persistent SQLite storage in the OS app-data folder (safely migrating
/// any legacy FARMAN/COMMAND database without overwriting existing Kerno data or deleting
/// legacy files) and launches the native Tauri 2 Kerno Desktop application.
pub fn run() {
    let app_result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let mut config = CommandConfig::default();
            let mut migration_report = None;
            if let Ok(app_data_dir) = app.path().app_data_dir() {
                let _ = std::fs::create_dir_all(&app_data_dir);
                let target_db = app_data_dir.join("kerno_desktop.sqlite");
                let mut legacy_candidates = Vec::new();
                if let Some(roaming_root) = app_data_dir.parent() {
                    legacy_candidates.push(
                        roaming_root
                            .join("local.farman.desktop")
                            .join("farman_desktop.sqlite"),
                    );
                    legacy_candidates.push(
                        roaming_root
                            .join("local.command.desktop")
                            .join("command_desktop.sqlite"),
                    );
                }
                if let Ok(report) =
                    command_storage::migrate_legacy_database(&target_db, &legacy_candidates)
                {
                    migration_report = Some(report);
                }
                config.storage.audit_db_path = target_db;
            }
            let mut core_app = match CommandApplication::initialize(config.clone()) {
                Ok(initialized) => initialized,
                Err(_) => CommandApplication::initialize_native_ephemeral(config)?,
            };
            if let Some(report) = migration_report {
                core_app = core_app.with_migration_report(report);
            }
            app.manage(SharedBridge(Arc::new(DesktopIpcBridge::new(core_app))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            submit_proposal,
            reset_conversation_session,
            approve_and_execute_proposal,
            reject_proposal,
            cancel_proposal_execution,
            get_diagnostics,
            get_security_overview,
            get_model_manager_snapshot,
            validate_local_gguf,
            load_local_model,
            unload_local_model,
            remove_configured_model,
            query_history,
            get_preferences,
            update_preferences,
            list_capabilities,
            discover_package_managers,
            get_model_status,
            get_doctor_report,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = app_result {
        eprintln!("Kerno Desktop runtime error: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use command_core::{ExecutionState, ExecutionStatus, ModelRuntimeState};
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn desktop_ipc_bridge_plans_previews_and_dry_runs_via_shared_core()
    -> Result<(), Box<dyn std::error::Error>> {
        let app = CommandApplication::initialize_ephemeral(CommandConfig::default())?;
        let bridge = DesktopIpcBridge::new(app);

        let dry_report = bridge.dry_run_preview(PlanIpcRequest {
            raw_text: "show system info".to_owned(),
            locale_hint: Some(LanguageCode::English),
            working_directory: None,
            session_id: None,
        })?;
        assert!(!dry_report.requires_confirmation);
        assert!(!dry_report.steps.is_empty());

        let preview = bridge.plan_command(PlanIpcRequest {
            raw_text: "show system info".to_owned(),
            locale_hint: Some(LanguageCode::English),
            working_directory: None,
            session_id: None,
        })?;
        let digest = preview.authorization.plan_digest.as_str().to_owned();

        let result = bridge.execute_planned_command(ExecuteIpcRequest {
            preview,
            confirmed_digest: digest,
            user_confirmed: false,
            dry_run: true,
        })?;
        assert_eq!(result.status, ExecutionStatus::DryRunPreview);
        assert!(!bridge.list_capabilities().is_empty());
        Ok(())
    }

    #[test]
    fn scenario_i_desktop_ipc_and_cli_share_identical_policy_risk_and_contracts()
    -> Result<(), Box<dyn std::error::Error>> {
        let cli_app = CommandApplication::initialize_ephemeral(CommandConfig::default())?;
        let gui_bridge = DesktopIpcBridge::new(CommandApplication::initialize_ephemeral(
            CommandConfig::default(),
        )?);

        for (raw, lang) in [
            ("show system info", Some(LanguageCode::English)),
            (
                "فایل‌های PDF پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن.",
                Some(LanguageCode::Persian),
            ),
            ("Delete report.pdf", Some(LanguageCode::English)),
            ("Clean up my computer.", Some(LanguageCode::English)),
        ] {
            let cli_req = UserRequest::new(raw, RequestSource::Cli, lang, None)?;
            let cli_plan = cli_app.plan_request(&cli_req)?;
            let gui_plan = gui_bridge.plan_command(PlanIpcRequest {
                raw_text: raw.to_owned(),
                locale_hint: lang,
                working_directory: None,
                session_id: None,
            })?;

            assert_eq!(
                cli_plan.plan_envelope.payload.intent.id, gui_plan.plan_envelope.payload.intent.id,
                "intent mismatch for `{raw}`"
            );
            assert_eq!(
                cli_plan.plan_envelope.payload.overall_risk,
                gui_plan.plan_envelope.payload.overall_risk,
                "risk mismatch for `{raw}`"
            );
            assert_eq!(
                cli_plan.authorization.decision, gui_plan.authorization.decision,
                "authorization decision mismatch for `{raw}`"
            );
            assert_eq!(
                cli_plan.plan_envelope.payload.steps.len(),
                gui_plan.plan_envelope.payload.steps.len(),
                "step count mismatch for `{raw}`"
            );
        }
        Ok(())
    }

    #[test]
    fn phase4_ipc_end_to_end_persian_english_approval_rejection_replay_and_preferences()
    -> Result<(), Box<dyn std::error::Error>> {
        let sandbox = TempDir::new()?;
        let db_path = sandbox.path().join("desktop_phase4.sqlite");
        let target_file = sandbox.path().join("disposable_desktop_test.txt");
        fs::write(&target_file, b"Phase 4 isolated desktop test")?;

        let mut cfg = CommandConfig::default();
        cfg.storage.audit_db_path = db_path.clone();
        cfg.security.allowed_roots = vec![sandbox.path().to_path_buf()];

        let bridge = DesktopIpcBridge::new(CommandApplication::initialize(cfg)?);

        // 1. Persian read-only command E2E through submit_proposal -> approve_and_execute_proposal
        let fa_prop = bridge.submit_proposal(PlanIpcRequest {
            raw_text: "اطلاعات سیستم را نشان بده".to_owned(),
            locale_hint: Some(LanguageCode::Persian),
            working_directory: None,
            session_id: None,
        })?;
        assert!(fa_prop.can_auto_execute);
        assert!(!fa_prop.requires_approval);
        let fa_exec = bridge
            .approve_and_execute_proposal(ApproveProposalIpcRequest {
                proposal_id: fa_prop.proposal_id.to_string(),
                binding_digest: None,
            })
            .map_err(|e| e.message)?;
        assert_eq!(fa_exec.execution.status, ExecutionStatus::Succeeded);
        assert_eq!(fa_exec.final_state, ExecutionState::Completed);

        // Duplicate click on already-executed proposal MUST fail closed!
        let dup = bridge.approve_and_execute_proposal(ApproveProposalIpcRequest {
            proposal_id: fa_prop.proposal_id.to_string(),
            binding_digest: None,
        });
        assert!(dup.is_err());

        // 2. Destructive English command -> rejection MUST NOT delete file & MUST block later execution
        let reject_prop = bridge.submit_proposal(PlanIpcRequest {
            raw_text: format!("Delete \"{}\"", target_file.display()),
            locale_hint: Some(LanguageCode::English),
            working_directory: None,
            session_id: None,
        })?;
        assert!(reject_prop.requires_approval);
        assert!(reject_prop.approval_request.is_some());
        let rej_out = bridge
            .reject_proposal(RejectProposalIpcRequest {
                proposal_id: reject_prop.proposal_id.to_string(),
                reason: Some("user clicked reject".to_owned()),
            })
            .map_err(|e| e.message)?;
        assert!(rej_out.rejected);
        assert!(target_file.exists(), "rejected action MUST NOT mutate file");
        assert!(
            bridge
                .approve_and_execute_proposal(ApproveProposalIpcRequest {
                    proposal_id: reject_prop.proposal_id.to_string(),
                    binding_digest: reject_prop
                        .approval_request
                        .as_ref()
                        .map(|r| r.binding_digest.as_str().to_owned()),
                })
                .is_err()
        );

        // 3. Destructive command with tampered binding_digest MUST fail closed
        let tamper_prop = bridge.submit_proposal(PlanIpcRequest {
            raw_text: format!("Delete \"{}\"", target_file.display()),
            locale_hint: Some(LanguageCode::English),
            working_directory: None,
            session_id: None,
        })?;
        let tamper_err = bridge.approve_and_execute_proposal(ApproveProposalIpcRequest {
            proposal_id: tamper_prop.proposal_id.to_string(),
            binding_digest: Some("0".repeat(64)),
        });
        assert!(tamper_err.is_err());
        assert!(target_file.exists());

        // 4. Valid explicit approval bound to exact SHA-256 binding_digest moves temp file to Trash
        let ok_prop = bridge.submit_proposal(PlanIpcRequest {
            raw_text: format!("Delete \"{}\"", target_file.display()),
            locale_hint: Some(LanguageCode::English),
            working_directory: None,
            session_id: None,
        })?;
        let digest = ok_prop
            .approval_request
            .as_ref()
            .map(|r| r.binding_digest.as_str().to_owned());
        let ok_exec = bridge
            .approve_and_execute_proposal(ApproveProposalIpcRequest {
                proposal_id: ok_prop.proposal_id.to_string(),
                binding_digest: digest,
            })
            .map_err(|e| e.message)?;
        assert_eq!(ok_exec.execution.status, ExecutionStatus::Succeeded);
        assert!(!target_file.exists());

        // 5. History, Security overview, Diagnostics, Model Manager, and SQLite Preferences persistence
        let hist = bridge.query_history(HistoryQueryIpcRequest {
            search_query: Some("اطلاعات".to_owned()),
            decision_filter: None,
            limit: Some(20),
        })?;
        assert!(!hist.records.is_empty());

        let sec = bridge.get_security_overview()?;
        assert_eq!(sec.registered_actions.len(), 19);
        assert!(!sec.allow_privilege_escalation);

        let diag = bridge.get_diagnostics()?;
        assert_eq!(diag.doctor.product_name, "Kerno");
        assert_eq!(diag.database_status, "healthy");
        assert_eq!(diag.ipc_status, "connected");

        let model_snap = bridge.get_model_manager_snapshot()?;
        assert_eq!(
            model_snap.runtime_status.state,
            ModelRuntimeState::NotInstalled
        );
        assert!(model_snap.non_llm_intelligence_ready);
        // Attempting to load when no verified model is installed MUST fail closed truthfully
        assert!(bridge.load_local_model().is_err());
        let unloaded = bridge.unload_local_model();
        assert_eq!(unloaded.state, ModelRuntimeState::NotInstalled);

        let saved = bridge.update_preferences(DesktopPreferencesUpdate {
            language: Some("fa".to_owned()),
            theme: Some("dark".to_owned()),
            density: Some("compact".to_owned()),
            ..DesktopPreferencesUpdate::default()
        })?;
        assert_eq!(saved.language, "fa");
        assert_eq!(saved.theme, "dark");
        assert_eq!(saved.density, "compact");
        // Invalid preference value MUST fail validation
        assert!(
            bridge
                .update_preferences(DesktopPreferencesUpdate {
                    language: Some("zz".to_owned()),
                    ..DesktopPreferencesUpdate::default()
                })
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn phase7_session_context_slot_completion_correction_invalidation_and_isolation()
    -> Result<(), Box<dyn std::error::Error>> {
        let app = CommandApplication::initialize_ephemeral(CommandConfig::default())?;
        let bridge = DesktopIpcBridge::new(app);
        let session_a = Uuid::new_v4().to_string();
        let session_b = Uuid::new_v4().to_string();

        // Turn 1 (Session A): incomplete Persian folder creation -> requires clarification
        let t1 = bridge.submit_proposal(PlanIpcRequest {
            raw_text: "یک پوشه جدید بساز".to_owned(),
            locale_hint: Some(LanguageCode::Persian),
            working_directory: None,
            session_id: Some(session_a.clone()),
        })?;
        assert!(t1.requires_clarification);
        assert!(t1.preview.plan_envelope.payload.steps.is_empty());

        // Session B MUST remain completely isolated from Session A's pending slot!
        let b_iso = bridge.submit_proposal(PlanIpcRequest {
            raw_text: "Projects".to_owned(),
            locale_hint: None,
            working_directory: None,
            session_id: Some(session_b.clone()),
        })?;
        assert!(b_iso.preview.plan_envelope.payload.steps.is_empty());

        // Turn 2 (Session A): follow-up slot answer completes the folder creation proposal!
        let t2 = bridge.submit_proposal(PlanIpcRequest {
            raw_text: "Projects".to_owned(),
            locale_hint: None,
            working_directory: None,
            session_id: Some(session_a.clone()),
        })?;
        assert!(!t2.requires_clarification);
        assert!(t2.requires_approval);
        assert_eq!(
            t2.preview.plan_envelope.payload.intent.id.as_str(),
            "file.create_dir"
        );
        let old_proposal_id = t2.proposal_id.to_string();
        let old_digest = t2
            .approval_request
            .as_ref()
            .map(|r| r.binding_digest.as_str().to_owned());

        // Turn 3 (Session A): Persian correction invalidates old proposal & creates fresh approval!
        let t3 = bridge.submit_proposal(PlanIpcRequest {
            raw_text: "نه، اسمش Reports باشه".to_owned(),
            locale_hint: Some(LanguageCode::Persian),
            working_directory: None,
            session_id: Some(session_a.clone()),
        })?;
        assert!(t3.requires_approval);
        assert_ne!(t3.proposal_id, t2.proposal_id);
        let new_digest = t3
            .approval_request
            .as_ref()
            .map(|r| r.binding_digest.as_str().to_owned());
        assert_ne!(old_digest, new_digest);

        // Old superseded proposal MUST be rejected if anyone tries to approve it!
        assert!(
            bridge
                .approve_and_execute_proposal(ApproveProposalIpcRequest {
                    proposal_id: old_proposal_id,
                    binding_digest: old_digest,
                })
                .is_err()
        );

        // Session reset revokes the revised pending proposal as well!
        assert!(bridge.reset_conversation_session(&session_a).is_ok());
        assert!(
            bridge
                .approve_and_execute_proposal(ApproveProposalIpcRequest {
                    proposal_id: t3.proposal_id.to_string(),
                    binding_digest: new_digest,
                })
                .is_err()
        );

        Ok(())
    }
}
