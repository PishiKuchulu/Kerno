//! Safe Action Execution Engine & Coordinator for FARMAN.
//!
//! Security invariants:
//! - NEVER accepts raw shell command strings or unvalidated plans.
//! - Re-verifies `ActionAuthorization` via `SecurityPolicyEngine` before executing any step.
//! - Enforces single-use approval nonce redemption via `AuditStore::consume_approval_nonce`.
//! - Supports `VerifiedExecutionPermit` from `command-security` for compile-time gating.
//! - Delegates all OS operations exclusively to `PlatformCapabilities`.
//! - Persists structured `AuditEvent` lifecycle records and `AuditRecord` summaries.

pub mod coordinator;
pub mod locks;
pub mod pipeline;

use chrono::Utc;
use command_config::ExecutionLimitsConfig;
use command_core::ports::{
    ActionExecutor, AuditStore, FileSearchQuery, PlatformCapabilities, SecurityPolicyEngine,
};
use command_core::{
    ActionAuthorization, ActionPlan, AuditRecord, ExecutionError, ExecutionResult, ExecutionStatus,
    LanguageCode, StepExecutionResult, TypedAction,
};
use command_security::VerifiedExecutionPermit;
use command_storage::redact_sensitive_text;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use uuid::Uuid;

pub use coordinator::ExecutionCoordinator;
pub use locks::{ExecutionSlotGuard, ResourceLockGuard, ResourceLockTable, normalize_resource_key};
pub use pipeline::{PipelineContext, StepOutput, execute_sort_results, validate_plan_dependencies};

/// Security-gated execution engine wiring policy verification, platform execution, and audit storage.
pub struct SafeActionExecutor<P, S, A> {
    policy: S,
    platform: P,
    audit_store: A,
    limits: ExecutionLimitsConfig,
}

impl<P, S, A> std::fmt::Debug for SafeActionExecutor<P, S, A>
where
    P: std::fmt::Debug,
    S: std::fmt::Debug,
    A: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SafeActionExecutor")
            .field("policy", &self.policy)
            .field("platform", &self.platform)
            .field("audit_store", &self.audit_store)
            .finish()
    }
}

impl<P, S, A> SafeActionExecutor<P, S, A>
where
    P: PlatformCapabilities,
    S: SecurityPolicyEngine,
    A: AuditStore,
{
    #[must_use]
    pub fn new(policy: S, platform: P, audit_store: A) -> Self {
        Self {
            policy,
            platform,
            audit_store,
            limits: ExecutionLimitsConfig::default(),
        }
    }

    #[must_use]
    pub const fn with_limits(
        policy: S,
        platform: P,
        audit_store: A,
        limits: ExecutionLimitsConfig,
    ) -> Self {
        Self {
            policy,
            platform,
            audit_store,
            limits,
        }
    }

    /// Executes a `VerifiedExecutionPermit` issued by `command-security`, re-verifying
    /// digest/expiration and redeeming its single-use approval nonce immediately before
    /// invoking `PlatformCapabilities`.
    pub fn execute_permitted(
        &self,
        permit: &VerifiedExecutionPermit,
        raw_request_for_audit: &str,
        detected_language: LanguageCode,
        dry_run: bool,
    ) -> Result<ExecutionResult, ExecutionError> {
        if !dry_run
            && let Some(nonce) = permit.approval_nonce()
            && !self.audit_store.consume_approval_nonce(nonce)?
        {
            return Err(ExecutionError::ApprovalReplayDetected { nonce });
        }

        let result = self.execute_inner(permit.plan(), permit.authorization(), dry_run);

        let (exec_status, error_code) = match &result {
            Ok(res) => (Some(res.status), None),
            Err(err) => (Some(ExecutionStatus::Failed), Some(err.to_string())),
        };

        let audit = AuditRecord {
            record_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            request_id: permit.plan().request_id,
            detected_language,
            request_redacted: redact_sensitive_text(raw_request_for_audit),
            intent_id: Some(permit.plan().intent.id.clone()),
            intelligence_layer: Some(permit.plan().intent.source_layer),
            plan_id: Some(permit.plan().plan_id),
            plan_digest: Some(permit.plan_digest().clone()),
            overall_risk: Some(permit.plan().overall_risk),
            authorization_decision: permit.authorization().decision,
            execution_status: exec_status,
            error_code: error_code.map(|e| redact_sensitive_text(&e)),
            platform: self.platform.target_platform(),
        };
        self.audit_store.record(&audit)?;

        result
    }

    fn execute_inner(
        &self,
        plan: &ActionPlan,
        authorization: &ActionAuthorization,
        dry_run: bool,
    ) -> Result<ExecutionResult, ExecutionError> {
        validate_plan_dependencies(plan)?;
        self.policy.verify_authorization(plan, authorization)?;

        let started_at = Utc::now();
        let mut step_results = Vec::with_capacity(plan.steps.len());
        let mut ctx = PipelineContext::new();
        let cancel_token = Arc::new(AtomicBool::new(false));
        let mut any_failed = false;

        for step in &plan.steps {
            if dry_run {
                step_results.push(StepExecutionResult {
                    step_id: step.step_id,
                    order: step.order,
                    succeeded: true,
                    summary: format!("[dry-run] {}", step.preview_description.en),
                    error_message: None,
                });
                continue;
            }

            let concrete = match pipeline::resolve_step_action(&step.action, &ctx) {
                Ok(c) => c,
                Err(err) => {
                    any_failed = true;
                    step_results.push(StepExecutionResult {
                        step_id: step.step_id,
                        order: step.order,
                        succeeded: false,
                        summary: step.preview_description.en.clone(),
                        error_message: Some(err.to_string()),
                    });
                    break;
                }
            };

            match self.dispatch_action(step.step_id, &concrete, &mut ctx, &cancel_token) {
                Ok(summary) => step_results.push(StepExecutionResult {
                    step_id: step.step_id,
                    order: step.order,
                    succeeded: true,
                    summary: pipeline::truncate_utf8_bytes(&summary, self.limits.max_output_bytes),
                    error_message: None,
                }),
                Err(err) => {
                    any_failed = true;
                    step_results.push(StepExecutionResult {
                        step_id: step.step_id,
                        order: step.order,
                        succeeded: false,
                        summary: step.preview_description.en.clone(),
                        error_message: Some(err.to_string()),
                    });
                    break;
                }
            }
        }

        let finished_at = Utc::now();
        let duration_ms = u64::try_from((finished_at - started_at).num_milliseconds()).unwrap_or(0);
        let status = if dry_run {
            ExecutionStatus::DryRunPreview
        } else if any_failed {
            if step_results.iter().any(|s| s.succeeded) {
                ExecutionStatus::PartiallySucceeded
            } else {
                ExecutionStatus::Failed
            }
        } else {
            ExecutionStatus::Succeeded
        };

        Ok(ExecutionResult {
            execution_id: Uuid::new_v4(),
            plan_id: plan.plan_id,
            authorization_id: authorization.authorization_id,
            status,
            step_results,
            started_at,
            finished_at,
            duration_ms,
        })
    }

    fn dispatch_action(
        &self,
        step_id: command_core::StepId,
        action: &TypedAction,
        ctx: &mut PipelineContext,
        cancel_token: &Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        match action {
            TypedAction::ResolveKnownDirectory {
                location,
                fallback_path,
            } => {
                let resolved = self
                    .platform
                    .resolve_known_directory(*location, fallback_path.as_deref())?;
                ctx.record_output(step_id, StepOutput::DirectoryPath(resolved.clone()));
                Ok(format!("resolved `{location:?}` to `{resolved}`"))
            }
            TypedAction::ListDirectory {
                path,
                include_hidden,
            } => {
                let entries = self.platform.list_directory(path, *include_hidden)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("listed {} entries in `{path}`", entries.len()))
            }
            TypedAction::SearchFiles {
                root_path,
                extension,
                pattern,
                min_size_bytes,
                max_size_bytes,
                recursive,
                ..
            } => {
                let query = FileSearchQuery {
                    root_path: root_path.clone(),
                    extension: extension.clone(),
                    pattern: pattern.clone(),
                    min_size_bytes: *min_size_bytes,
                    max_size_bytes: *max_size_bytes,
                    recursive: *recursive,
                    max_results: self.limits.max_search_results,
                    max_depth: self.limits.max_search_depth,
                    timeout_ms: self.limits.default_timeout_ms,
                    cancel_token: Arc::clone(cancel_token),
                };
                let entries = self.platform.search_files(&query)?;
                let count = entries.len();
                ctx.record_output(step_id, StepOutput::FileEntries(entries));
                Ok(format!("found {count} file(s) in `{root_path}`"))
            }
            TypedAction::ReadFileMetadata { path } => {
                let meta = self.platform.read_file_metadata(path)?;
                ctx.record_output(step_id, StepOutput::Text(meta.clone()));
                Ok(meta)
            }
            TypedAction::CollectFileMetadata { from_step_id } => {
                let source = ctx.get_entries(*from_step_id).ok_or_else(|| {
                    ExecutionError::InvalidActionArguments(format!(
                        "missing source step `{}` for metadata collection",
                        from_step_id.0
                    ))
                })?;
                let enriched = pipeline::execute_collect_metadata(
                    &self.platform,
                    source,
                    self.limits.default_timeout_ms,
                    cancel_token,
                )?;
                let count = enriched.len();
                ctx.record_output(step_id, StepOutput::FileEntries(enriched));
                Ok(format!("collected metadata for {count} file(s)"))
            }
            TypedAction::SortResults {
                from_step_id,
                field,
                direction,
                limit,
            } => {
                let source = ctx.get_entries(*from_step_id).ok_or_else(|| {
                    ExecutionError::InvalidActionArguments(format!(
                        "missing source step `{}` for sort",
                        from_step_id.0
                    ))
                })?;
                let sorted = execute_sort_results(source, *field, *direction, *limit);
                let count = sorted.len();
                ctx.record_output(step_id, StepOutput::FileEntries(sorted));
                Ok(format!("sorted {count} result(s) in memory"))
            }
            TypedAction::PresentResults { from_step_id } => {
                let source = ctx.get_entries(*from_step_id).ok_or_else(|| {
                    ExecutionError::InvalidActionArguments(format!(
                        "missing source step `{}` for presentation",
                        from_step_id.0
                    ))
                })?;
                let formatted =
                    pipeline::execute_present_results(source, self.limits.max_output_bytes);
                ctx.record_output(step_id, StepOutput::Text(formatted.clone()));
                Ok(formatted)
            }
            TypedAction::CreateDirectory { path } => {
                self.platform.create_directory(path)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("created directory `{path}`"))
            }
            TypedAction::CopyPath {
                source,
                destination,
                overwrite,
            } => {
                self.platform.copy_path(source, destination, *overwrite)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("copied `{source}` to `{destination}`"))
            }
            TypedAction::MovePath {
                source,
                destination,
                overwrite,
            } => {
                self.platform.move_path(source, destination, *overwrite)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("moved `{source}` to `{destination}`"))
            }
            TypedAction::TrashPath { path } => {
                self.platform.trash_path(path)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("moved `{path}` to OS Trash / Recycle Bin"))
            }
            TypedAction::DeletePathPermanently { path, recursive } => {
                self.platform.delete_path_permanently(path, *recursive)?;
                Ok(format!("permanently deleted `{path}`"))
            }
            TypedAction::LaunchApplication { app_id, args } => {
                let pid = self.platform.launch_application(app_id, args)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("launched `{app_id}` (pid={pid})"))
            }
            TypedAction::InstallPackage {
                package_id,
                source_hint,
            } => {
                let out = self.platform.install_package(
                    package_id,
                    source_hint.as_deref(),
                    self.limits.default_timeout_ms,
                    Arc::clone(cancel_token),
                )?;
                ctx.record_output(step_id, StepOutput::Text(out.clone()));
                Ok(out)
            }
            TypedAction::UninstallPackage { package_id } => {
                let out = self.platform.uninstall_package(
                    package_id,
                    self.limits.default_timeout_ms,
                    Arc::clone(cancel_token),
                )?;
                ctx.record_output(step_id, StepOutput::Text(out.clone()));
                Ok(out)
            }
            TypedAction::ListProcesses { filter } => {
                let procs = self.platform.list_processes(filter.as_deref())?;
                ctx.mark_succeeded(step_id);
                Ok(format!("listed {} processes", procs.len()))
            }
            TypedAction::TerminateProcess { pid, force } => {
                self.platform.terminate_process(*pid, *force)?;
                Ok(format!("terminated process {pid}"))
            }
            TypedAction::QuerySystemInfo { aspect } => self.platform.query_system_info(*aspect),
            TypedAction::OpenUrl { url } => {
                self.platform.open_url(url)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("opened `{url}`"))
            }
        }
    }
}

impl<P, S, A> ActionExecutor for SafeActionExecutor<P, S, A>
where
    P: PlatformCapabilities,
    S: SecurityPolicyEngine,
    A: AuditStore,
{
    fn execute(
        &self,
        plan: &ActionPlan,
        authorization: &ActionAuthorization,
        dry_run: bool,
    ) -> Result<ExecutionResult, ExecutionError> {
        self.execute_inner(plan, authorization, dry_run)
    }
}
