//! Formal Execution Coordinator driving `ExecutionStateMachine`, `AuthorizationService`,
//! `ResourceLockTable`, bounded multi-step execution, dry-run previews, and audit events.

use chrono::Utc;
use command_config::ExecutionLimitsConfig;
use command_core::ports::{
    AuditStore, FileSearchQuery, PlatformCapabilities, SecurityPolicyEngine,
};
use command_core::{
    ActionAuthorization, ActionPlan, ActionRisk, ApprovalProvider, AuditEvent, AuditEventKind,
    AuditRecord, AuthorizationDecision, DryRunPreviewReport, DryRunStepPreview, ExecutionError,
    ExecutionResult, ExecutionState, ExecutionStateMachine, ExecutionStatus, LanguageCode,
    LocalizedText, PolicyViolationKind, StepExecutionResult, TypedAction, canonical_action_id,
    compute_plan_digest,
};
use command_security::{AuthorizationService, DefaultSecurityPolicy, VerifiedExecutionPermit};
use command_storage::redact_sensitive_text;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

use crate::locks::ResourceLockTable;
use crate::pipeline::{
    PipelineContext, StepOutput, collect_mutating_lock_targets, ensure_dependencies_satisfied,
    execute_collect_metadata, execute_present_results, execute_sort_results, resolve_step_action,
    truncate_utf8_bytes, validate_plan_dependencies,
};

/// Security-enforced coordinator managing full execution lifecycle, state transitions,
/// single-use approval redemption, resource locks, and audit event trails.
pub struct ExecutionCoordinator<P, A> {
    policy: DefaultSecurityPolicy,
    auth_service: AuthorizationService,
    platform: P,
    audit_store: A,
    limits: ExecutionLimitsConfig,
    locks: Arc<ResourceLockTable>,
}

impl<P, A> std::fmt::Debug for ExecutionCoordinator<P, A>
where
    P: std::fmt::Debug,
    A: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecutionCoordinator")
            .field("policy", &self.policy)
            .field("platform", &self.platform)
            .field("limits", &self.limits)
            .finish()
    }
}

impl<P, A> ExecutionCoordinator<P, A>
where
    P: PlatformCapabilities,
    A: AuditStore,
{
    #[must_use]
    pub fn new(
        policy: DefaultSecurityPolicy,
        platform: P,
        audit_store: A,
        limits: ExecutionLimitsConfig,
    ) -> Self {
        let auth_service = AuthorizationService::new(policy.clone());
        Self {
            policy,
            auth_service,
            platform,
            audit_store,
            limits,
            locks: Arc::new(ResourceLockTable::new()),
        }
    }

    #[must_use]
    pub fn with_shared_locks(
        policy: DefaultSecurityPolicy,
        platform: P,
        audit_store: A,
        limits: ExecutionLimitsConfig,
        locks: Arc<ResourceLockTable>,
    ) -> Self {
        let auth_service = AuthorizationService::new(policy.clone());
        Self {
            policy,
            auth_service,
            platform,
            audit_store,
            limits,
            locks,
        }
    }

    #[must_use]
    pub const fn policy(&self) -> &DefaultSecurityPolicy {
        &self.policy
    }

    #[must_use]
    pub const fn authorization_service(&self) -> &AuthorizationService {
        &self.auth_service
    }

    #[must_use]
    pub const fn limits(&self) -> &ExecutionLimitsConfig {
        &self.limits
    }

    #[must_use]
    pub fn lock_table(&self) -> &Arc<ResourceLockTable> {
        &self.locks
    }

    /// Generates a genuine, zero-mutation `DryRunPreviewReport` derived from the Trusted
    /// Action Registry, security policy, and safe read-only target resolution.
    pub fn dry_run_preview(
        &self,
        plan: &ActionPlan,
    ) -> Result<DryRunPreviewReport, ExecutionError> {
        let execution_id = Uuid::new_v4();
        let mut sm = ExecutionStateMachine::new();
        sm.transition_to(ExecutionState::Validating)?;

        self.emit_event(
            execution_id,
            plan.plan_id,
            None,
            None,
            None,
            AuditEventKind::PlanReceived,
            None,
            Some(plan.overall_risk),
            "dry-run preview requested".to_owned(),
            None,
        );

        if plan.steps.len() > self.limits.max_plan_steps {
            let _ = sm.transition_to(ExecutionState::Rejected);
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::InvalidArgument,
                detail: format!(
                    "plan has {} steps, exceeding limit ({})",
                    plan.steps.len(),
                    self.limits.max_plan_steps
                ),
            });
        }
        validate_plan_dependencies(plan)?;

        let auth = self.policy.evaluate(plan)?;
        let plan_digest = compute_plan_digest(plan)?;
        sm.transition_to(ExecutionState::Validated)?;

        let host_platform = self.platform.target_platform();
        let registry = self.policy.registry();
        let mut preview_ctx = PipelineContext::new();
        let mut step_previews = Vec::with_capacity(plan.steps.len());
        let mut unsupported_reasons = Vec::new();
        let mut any_network = false;
        let mut any_privileges = false;

        for step in &plan.steps {
            let def = registry.definition_for(&step.action)?;
            let step_risk = registry.effective_risk_for(&step.action)?;
            let concrete_action = resolve_step_action(&step.action, &preview_ctx)
                .unwrap_or_else(|_| step.action.clone());

            // Safe read-only directory resolution so dry-run previews show exact concrete targets
            let mut resolved_targets: Vec<String> = concrete_action
                .referenced_paths()
                .into_iter()
                .map(ToOwned::to_owned)
                .collect();

            match &concrete_action {
                TypedAction::ResolveKnownDirectory {
                    location,
                    fallback_path,
                } => {
                    if let Ok(resolved_dir) = self
                        .platform
                        .resolve_known_directory(*location, fallback_path.as_deref())
                    {
                        preview_ctx.record_output(
                            step.step_id,
                            StepOutput::DirectoryPath(resolved_dir.clone()),
                        );
                        resolved_targets.push(resolved_dir);
                    }
                }
                TypedAction::LaunchApplication { app_id, .. } => {
                    resolved_targets.push(format!("app:{app_id}"));
                }
                TypedAction::InstallPackage { package_id, .. }
                | TypedAction::UninstallPackage { package_id } => {
                    resolved_targets.push(format!("pkg:{package_id}"));
                }
                TypedAction::OpenUrl { url } => resolved_targets.push(url.clone()),
                _ => {}
            }

            let supported_on_host =
                def.executable_in_stage3 && def.supported_platforms.contains(&host_platform);
            if !supported_on_host {
                unsupported_reasons.push(format!(
                    "action `{}` is not executable on `{host_platform:?}` in Stage 3",
                    def.action_id
                ));
            }
            if matches!(
                concrete_action,
                TypedAction::InstallPackage { .. } | TypedAction::UninstallPackage { .. }
            ) && !self.limits.allow_package_managers
            {
                unsupported_reasons.push(format!(
                    "package manager action `{}` is disabled by execution configuration",
                    def.action_id
                ));
            }

            any_network |= def.requires_network;
            any_privileges |= def.requires_privileges;

            let expected_side_effects = if step_risk == ActionRisk::ReadOnly {
                LocalizedText::new(
                    "Read-only inspection; no OS state mutation.",
                    "بررسی فقط‌خواندنی؛ بدون تغییر در وضعیت سیستم‌عامل.",
                )
            } else if def.reversible {
                LocalizedText::new(
                    format!(
                        "Modifies target reversibly via `{}` (Trash / recoverable mutation).",
                        def.action_id
                    ),
                    format!(
                        "تغییر قابل بازگشت از طریق `{}` (سطل زباله / قابل بازیابی).",
                        def.action_id
                    ),
                )
            } else {
                LocalizedText::new(
                    format!(
                        "Performs external or non-reversible operation via `{}`.",
                        def.action_id
                    ),
                    format!(
                        "انجام عملیات بیرونی یا غیرقابل بازگشت از طریق `{}`.",
                        def.action_id
                    ),
                )
            };

            step_previews.push(DryRunStepPreview {
                step_id: step.step_id,
                order: step.order,
                action_id: def.action_id.clone(),
                trusted_description: LocalizedText::new(
                    format!("{}: {}", def.action_id, step.preview_description.en),
                    format!("{}: {}", def.action_id, step.preview_description.fa),
                ),
                resolved_targets,
                risk: step_risk,
                confirmation_required: auth.decision == AuthorizationDecision::ConfirmationRequired
                    || step_risk != ActionRisk::ReadOnly,
                requires_network: def.requires_network,
                requires_privileges: def.requires_privileges,
                supported_on_host,
                expected_side_effects,
            });
        }

        sm.transition_to(ExecutionState::DryRunCompleted)?;

        self.emit_event(
            execution_id,
            plan.plan_id,
            Some(plan_digest.clone()),
            None,
            None,
            AuditEventKind::DryRunPreviewed,
            Some(auth.decision),
            Some(auth.risk_at_evaluation),
            format!(
                "dry-run preview generated for {} step(s)",
                step_previews.len()
            ),
            None,
        );

        Ok(DryRunPreviewReport {
            plan_id: plan.plan_id,
            plan_digest,
            overall_risk: auth.risk_at_evaluation,
            policy_decision: auth.decision,
            requires_confirmation: !auth.decision.permits_execution(),
            requires_network: any_network,
            requires_privileges: any_privileges,
            steps: step_previews,
            unsupported_reasons,
        })
    }

    /// Runs the complete Stage 3 pipeline: validation -> security evaluation ->
    /// explicit authorization via `ApprovalProvider` -> single-use nonce consumption ->
    /// locked step-by-step execution -> structured audit persistence.
    pub fn execute_with_approval(
        &self,
        plan: ActionPlan,
        provider: &dyn ApprovalProvider,
        raw_request_for_audit: &str,
        detected_language: LanguageCode,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<(ExecutionResult, ExecutionStateMachine), ExecutionError> {
        let execution_id = Uuid::new_v4();
        let mut sm = ExecutionStateMachine::new();
        sm.transition_to(ExecutionState::Validating)?;

        self.emit_event(
            execution_id,
            plan.plan_id,
            None,
            None,
            None,
            AuditEventKind::PlanReceived,
            None,
            Some(plan.overall_risk),
            "execution request received".to_owned(),
            None,
        );

        if plan.steps.len() > self.limits.max_plan_steps {
            let err = ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::InvalidArgument,
                detail: format!(
                    "plan step count {} exceeds max_plan_steps ({})",
                    plan.steps.len(),
                    self.limits.max_plan_steps
                ),
            };
            let _ = sm.transition_to(ExecutionState::Rejected);
            self.record_rejection_audit(
                execution_id,
                &plan,
                raw_request_for_audit,
                detected_language,
                AuthorizationDecision::BlockedByPolicy,
                AuditEventKind::ValidationFailed,
                &err,
            );
            return Err(err);
        }

        if let Err(err) = validate_plan_dependencies(&plan) {
            let _ = sm.transition_to(ExecutionState::Failed);
            self.record_rejection_audit(
                execution_id,
                &plan,
                raw_request_for_audit,
                detected_language,
                AuthorizationDecision::Denied,
                AuditEventKind::ValidationFailed,
                &err,
            );
            return Err(err);
        }

        let eval = match self.policy.evaluate(&plan) {
            Ok(auth) => auth,
            Err(err) => {
                let _ = sm.transition_to(ExecutionState::Rejected);
                self.record_rejection_audit(
                    execution_id,
                    &plan,
                    raw_request_for_audit,
                    detected_language,
                    AuthorizationDecision::BlockedByPolicy,
                    AuditEventKind::PermissionDenied,
                    &err,
                );
                return Err(err);
            }
        };

        if eval.decision == AuthorizationDecision::ClarificationRequired {
            let err = ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::AmbiguousDestructiveIntent,
                detail: "ambiguous plan requires clarification before execution".to_owned(),
            };
            let _ = sm.transition_to(ExecutionState::RequiresClarification);
            self.record_rejection_audit(
                execution_id,
                &plan,
                raw_request_for_audit,
                detected_language,
                AuthorizationDecision::ClarificationRequired,
                AuditEventKind::ValidationFailed,
                &err,
            );
            return Err(err);
        }

        sm.transition_to(ExecutionState::Validated)?;
        self.emit_event(
            execution_id,
            plan.plan_id,
            Some(eval.plan_digest.clone()),
            None,
            None,
            AuditEventKind::SecurityEvaluated,
            Some(eval.decision),
            Some(eval.risk_at_evaluation),
            eval.reason.clone(),
            None,
        );

        let permit = match eval.decision {
            AuthorizationDecision::AutoPermitted => {
                let permit = self.policy.issue_auto_permit(plan)?;
                sm.transition_to(ExecutionState::Authorized)?;
                permit
            }
            AuthorizationDecision::ConfirmationRequired => {
                sm.transition_to(ExecutionState::AwaitingApproval)?;
                let targets = self.collect_approval_targets(&plan);
                let approval_req = self
                    .auth_service
                    .create_approval_request(&plan, targets.clone())?;

                self.emit_event(
                    execution_id,
                    plan.plan_id,
                    Some(approval_req.plan_digest.clone()),
                    approval_req.action_ids.first().cloned(),
                    approval_req.step_ids.first().copied(),
                    AuditEventKind::ApprovalRequested,
                    Some(AuthorizationDecision::ConfirmationRequired),
                    Some(approval_req.risk),
                    approval_req.trusted_description.en.clone(),
                    None,
                );

                let decision_rec = provider.request_approval(&approval_req);
                match self.auth_service.verify_and_issue_permit(
                    plan.clone(),
                    &approval_req,
                    &decision_rec,
                    &targets,
                ) {
                    Ok(permit) => {
                        self.emit_event(
                            execution_id,
                            permit.plan().plan_id,
                            Some(permit.plan_digest().clone()),
                            approval_req.action_ids.first().cloned(),
                            approval_req.step_ids.first().copied(),
                            AuditEventKind::ApprovalGranted,
                            Some(AuthorizationDecision::ExplicitlyConfirmed),
                            Some(permit.authorization().risk_at_evaluation),
                            format!("explicit approval granted (nonce={})", approval_req.nonce),
                            None,
                        );
                        sm.transition_to(ExecutionState::Authorized)?;
                        permit
                    }
                    Err(err) => {
                        let (next_state, event_kind) = match &err {
                            ExecutionError::AuthorizationExpired { .. } => {
                                (ExecutionState::Expired, AuditEventKind::ApprovalDenied)
                            }
                            ExecutionError::Cancelled => {
                                (ExecutionState::Cancelled, AuditEventKind::ApprovalDenied)
                            }
                            ExecutionError::ApprovalReplayDetected { .. } => {
                                (ExecutionState::Rejected, AuditEventKind::ReplayBlocked)
                            }
                            _ => (ExecutionState::Rejected, AuditEventKind::ApprovalDenied),
                        };
                        let _ = sm.transition_to(next_state);
                        self.record_rejection_audit(
                            execution_id,
                            &plan,
                            raw_request_for_audit,
                            detected_language,
                            AuthorizationDecision::Denied,
                            event_kind,
                            &err,
                        );
                        return Err(err);
                    }
                }
            }
            AuthorizationDecision::Denied | AuthorizationDecision::BlockedByPolicy => {
                let err = ExecutionError::UnauthorizedPlan {
                    plan_id: plan.plan_id,
                    reason: eval.reason,
                };
                let _ = sm.transition_to(ExecutionState::Rejected);
                self.record_rejection_audit(
                    execution_id,
                    &plan,
                    raw_request_for_audit,
                    detected_language,
                    eval.decision,
                    AuditEventKind::PermissionDenied,
                    &err,
                );
                return Err(err);
            }
            AuthorizationDecision::ExplicitlyConfirmed
            | AuthorizationDecision::ClarificationRequired => {
                let err = ExecutionError::UnauthorizedPlan {
                    plan_id: plan.plan_id,
                    reason: "unexpected authorization decision during initial evaluation"
                        .to_owned(),
                };
                let _ = sm.transition_to(ExecutionState::Rejected);
                return Err(err);
            }
        };

        self.run_authorized_plan(
            &permit,
            &mut sm,
            execution_id,
            raw_request_for_audit,
            detected_language,
            false,
            cancel_token,
        )
        .map(|res| (res, sm))
    }

    /// Executes an already-issued `VerifiedExecutionPermit` with full state machine tracking,
    /// durable single-use nonce consumption, duplicate execution ID protection, and locking.
    pub fn execute_permitted_coordinated(
        &self,
        permit: &VerifiedExecutionPermit,
        execution_id: Uuid,
        raw_request_for_audit: &str,
        detected_language: LanguageCode,
        dry_run: bool,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<(ExecutionResult, ExecutionStateMachine), ExecutionError> {
        let mut sm = ExecutionStateMachine::new();
        sm.transition_to(ExecutionState::Validating)?;
        validate_plan_dependencies(permit.plan())?;
        self.policy
            .verify_authorization(permit.plan(), permit.authorization())?;
        sm.transition_to(ExecutionState::Validated)?;
        sm.transition_to(ExecutionState::Authorized)?;

        let result = self.run_authorized_plan(
            permit,
            &mut sm,
            execution_id,
            raw_request_for_audit,
            detected_language,
            dry_run,
            cancel_token,
        )?;
        Ok((result, sm))
    }

    #[allow(clippy::too_many_arguments)]
    fn run_authorized_plan(
        &self,
        permit: &VerifiedExecutionPermit,
        sm: &mut ExecutionStateMachine,
        execution_id: Uuid,
        raw_request_for_audit: &str,
        detected_language: LanguageCode,
        dry_run: bool,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<ExecutionResult, ExecutionError> {
        let plan = permit.plan();
        let authorization = permit.authorization();

        // 1. Re-verify authorization immediately prior to execution (catches expiry/tampering)
        if let Err(err) = self.policy.verify_authorization(plan, authorization) {
            if matches!(err, ExecutionError::AuthorizationExpired { .. }) {
                let _ = sm.transition_to(ExecutionState::Expired);
            }
            return Err(err);
        }

        // 2. Dry-run short-circuit (zero OS mutation, zero nonce consumption)
        if dry_run {
            sm.transition_to(ExecutionState::DryRunCompleted)?;
            let now = Utc::now();
            let step_results = plan
                .steps
                .iter()
                .map(|step| StepExecutionResult {
                    step_id: step.step_id,
                    order: step.order,
                    succeeded: true,
                    summary: format!("[dry-run] {}", step.preview_description.en),
                    error_message: None,
                })
                .collect();
            let result = ExecutionResult {
                execution_id,
                plan_id: plan.plan_id,
                authorization_id: authorization.authorization_id,
                status: ExecutionStatus::DryRunPreview,
                step_results,
                started_at: now,
                finished_at: now,
                duration_ms: 0,
            };
            self.persist_summary_audit(
                plan,
                authorization,
                raw_request_for_audit,
                detected_language,
                Some(result.status),
                None,
            )?;
            return Ok(result);
        }

        // 3. Reject duplicate execution IDs (UI retry / replay defense)
        self.locks.register_execution_id(execution_id)?;

        // 4. Durable single-use approval nonce consumption in SQLite AuditStore
        if let Some(nonce) = permit.approval_nonce() {
            let freshly_consumed = self.audit_store.consume_approval_nonce(nonce)?;
            if !freshly_consumed {
                self.emit_event(
                    execution_id,
                    plan.plan_id,
                    Some(permit.plan_digest().clone()),
                    None,
                    None,
                    AuditEventKind::ReplayBlocked,
                    Some(authorization.decision),
                    Some(authorization.risk_at_evaluation),
                    format!("approval nonce {nonce} already consumed"),
                    Some("approval_replay".to_owned()),
                );
                return Err(ExecutionError::ApprovalReplayDetected { nonce });
            }
        }

        // 5. Acquire bounded concurrency slot + sorted deadlock-free resource locks
        let _slot_guard = self
            .locks
            .acquire_execution_slot(self.limits.max_concurrent_executions)?;
        let lock_targets = collect_mutating_lock_targets(plan);
        let _resource_guard = self.locks.acquire_resources(&lock_targets)?;

        // 6. Transition Authorized -> Running and execute step-by-step in dependency order
        sm.transition_to(ExecutionState::Running)?;
        self.emit_event(
            execution_id,
            plan.plan_id,
            Some(permit.plan_digest().clone()),
            None,
            None,
            AuditEventKind::ExecutionStarted,
            Some(authorization.decision),
            Some(authorization.risk_at_evaluation),
            format!("starting {} step(s)", plan.steps.len()),
            None,
        );

        let started_at = Utc::now();
        let mut ctx = PipelineContext::new();
        let mut step_results = Vec::with_capacity(plan.steps.len());
        let mut any_failed = false;
        let mut was_cancelled = false;
        let mut first_error_msg: Option<String> = None;

        for step in &plan.steps {
            if cancel_token.load(Ordering::SeqCst) {
                was_cancelled = true;
                self.emit_event(
                    execution_id,
                    plan.plan_id,
                    Some(permit.plan_digest().clone()),
                    Some(canonical_action_id(&step.action).to_owned()),
                    Some(step.step_id),
                    AuditEventKind::ExecutionCancelled,
                    Some(authorization.decision),
                    Some(step.risk),
                    "cancelled before step execution".to_owned(),
                    Some("cancelled".to_owned()),
                );
                break;
            }

            if let Err(err) = ensure_dependencies_satisfied(&step.depends_on, &ctx) {
                any_failed = true;
                first_error_msg = Some(err.to_string());
                step_results.push(StepExecutionResult {
                    step_id: step.step_id,
                    order: step.order,
                    succeeded: false,
                    summary: step.preview_description.en.clone(),
                    error_message: Some(err.to_string()),
                });
                break;
            }

            let action_id = canonical_action_id(&step.action).to_owned();
            match self.execute_single_step(step.step_id, &step.action, &mut ctx, &cancel_token) {
                Ok(summary) => {
                    let bounded_summary =
                        truncate_utf8_bytes(&summary, self.limits.max_output_bytes);
                    self.emit_event(
                        execution_id,
                        plan.plan_id,
                        Some(permit.plan_digest().clone()),
                        Some(action_id),
                        Some(step.step_id),
                        AuditEventKind::StepCompleted,
                        Some(authorization.decision),
                        Some(step.risk),
                        bounded_summary.clone(),
                        None,
                    );
                    step_results.push(StepExecutionResult {
                        step_id: step.step_id,
                        order: step.order,
                        succeeded: true,
                        summary: bounded_summary,
                        error_message: None,
                    });
                }
                Err(err) => {
                    if matches!(err, ExecutionError::Cancelled) {
                        was_cancelled = true;
                        self.emit_event(
                            execution_id,
                            plan.plan_id,
                            Some(permit.plan_digest().clone()),
                            Some(action_id),
                            Some(step.step_id),
                            AuditEventKind::ExecutionCancelled,
                            Some(authorization.decision),
                            Some(step.risk),
                            "step cancelled".to_owned(),
                            Some("cancelled".to_owned()),
                        );
                    } else {
                        any_failed = true;
                        let kind = match &err {
                            ExecutionError::Timeout { .. } => AuditEventKind::ExecutionTimedOut,
                            ExecutionError::PlatformUnsupported { .. } => {
                                AuditEventKind::UnsupportedOperation
                            }
                            ExecutionError::ElevationRequired { .. }
                            | ExecutionError::PolicyViolation { .. } => {
                                AuditEventKind::PermissionDenied
                            }
                            _ => AuditEventKind::StepFailed,
                        };
                        self.emit_event(
                            execution_id,
                            plan.plan_id,
                            Some(permit.plan_digest().clone()),
                            Some(action_id),
                            Some(step.step_id),
                            kind,
                            Some(authorization.decision),
                            Some(step.risk),
                            step.preview_description.en.clone(),
                            Some(err.to_string()),
                        );
                    }
                    first_error_msg = Some(err.to_string());
                    step_results.push(StepExecutionResult {
                        step_id: step.step_id,
                        order: step.order,
                        succeeded: false,
                        summary: step.preview_description.en.clone(),
                        error_message: Some(err.to_string()),
                    });
                    // Stop safely on essential step failure — never execute dependent steps
                    break;
                }
            }
        }

        let finished_at = Utc::now();
        let duration_ms = u64::try_from((finished_at - started_at).num_milliseconds()).unwrap_or(0);
        let any_succeeded = step_results.iter().any(|s| s.succeeded);

        let (status, terminal_state, final_event) = if was_cancelled {
            (
                ExecutionStatus::Aborted,
                ExecutionState::Cancelled,
                AuditEventKind::ExecutionCancelled,
            )
        } else if any_failed {
            if any_succeeded {
                (
                    ExecutionStatus::PartiallySucceeded,
                    ExecutionState::PartiallyCompleted,
                    AuditEventKind::ExecutionPartiallyCompleted,
                )
            } else {
                (
                    ExecutionStatus::Failed,
                    ExecutionState::Failed,
                    AuditEventKind::StepFailed,
                )
            }
        } else {
            (
                ExecutionStatus::Succeeded,
                ExecutionState::Completed,
                AuditEventKind::ExecutionCompleted,
            )
        };

        sm.transition_to(terminal_state)?;
        self.emit_event(
            execution_id,
            plan.plan_id,
            Some(permit.plan_digest().clone()),
            None,
            None,
            final_event,
            Some(authorization.decision),
            Some(authorization.risk_at_evaluation),
            format!("execution finished with status `{status:?}` in {duration_ms}ms"),
            first_error_msg.clone(),
        );

        self.persist_summary_audit(
            plan,
            authorization,
            raw_request_for_audit,
            detected_language,
            Some(status),
            first_error_msg,
        )?;

        Ok(ExecutionResult {
            execution_id,
            plan_id: plan.plan_id,
            authorization_id: authorization.authorization_id,
            status,
            step_results,
            started_at,
            finished_at,
            duration_ms,
        })
    }

    fn execute_single_step(
        &self,
        step_id: command_core::StepId,
        raw_action: &TypedAction,
        ctx: &mut PipelineContext,
        cancel_token: &Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        // Resolve `$step:<uuid>` placeholders and immediately re-validate concrete action!
        let concrete = resolve_step_action(raw_action, ctx)?;
        self.policy.validate_action(&concrete)?;
        self.revalidate_runtime_targets(&concrete)?;

        let def = self.policy.registry().definition_for(&concrete)?;
        let step_timeout_ms = def
            .timeout_ms
            .min(self.limits.default_timeout_ms.max(def.timeout_ms));

        match &concrete {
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
                        "step `{}` produced no file entries for metadata collection",
                        from_step_id.0
                    ))
                })?;
                let enriched = execute_collect_metadata(
                    &self.platform,
                    source,
                    step_timeout_ms,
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
                        "step `{}` produced no file entries to sort",
                        from_step_id.0
                    ))
                })?;
                let sorted = execute_sort_results(source, *field, *direction, *limit);
                let count = sorted.len();
                ctx.record_output(step_id, StepOutput::FileEntries(sorted));
                Ok(format!(
                    "sorted {count} result(s) in memory by {field:?} ({direction:?})"
                ))
            }
            TypedAction::PresentResults { from_step_id } => {
                let source = ctx.get_entries(*from_step_id).ok_or_else(|| {
                    ExecutionError::InvalidActionArguments(format!(
                        "step `{}` produced no results to present",
                        from_step_id.0
                    ))
                })?;
                let formatted = execute_present_results(source, self.limits.max_output_bytes);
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
            TypedAction::DeletePathPermanently { path, .. } => {
                Err(ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::ForbiddenAction,
                    detail: format!("permanent deletion of `{path}` is denied by default"),
                })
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
                if !self.limits.allow_package_managers {
                    return Err(ExecutionError::PolicyViolation {
                        kind: PolicyViolationKind::ForbiddenAction,
                        detail: "package manager operations are disabled by configuration"
                            .to_owned(),
                    });
                }
                let out = self.platform.install_package(
                    package_id,
                    source_hint.as_deref(),
                    step_timeout_ms,
                    Arc::clone(cancel_token),
                )?;
                ctx.record_output(step_id, StepOutput::Text(out.clone()));
                Ok(out)
            }
            TypedAction::UninstallPackage { package_id } => {
                if !self.limits.allow_package_managers {
                    return Err(ExecutionError::PolicyViolation {
                        kind: PolicyViolationKind::ForbiddenAction,
                        detail: "package manager operations are disabled by configuration"
                            .to_owned(),
                    });
                }
                let out = self.platform.uninstall_package(
                    package_id,
                    step_timeout_ms,
                    Arc::clone(cancel_token),
                )?;
                ctx.record_output(step_id, StepOutput::Text(out.clone()));
                Ok(out)
            }
            TypedAction::ListProcesses { filter } => {
                let entries = self.platform.list_process_entries(filter.as_deref())?;
                ctx.mark_succeeded(step_id);
                Ok(format!("listed {} running process(es)", entries.len()))
            }
            TypedAction::TerminateProcess { pid, .. } => Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::ForbiddenAction,
                detail: format!("terminating process {pid} is denied by default"),
            }),
            TypedAction::QuerySystemInfo { aspect } => {
                let summary = self.platform.query_system_info(*aspect)?;
                ctx.record_output(step_id, StepOutput::Text(summary.clone()));
                Ok(summary)
            }
            TypedAction::OpenUrl { url } => {
                self.platform.open_url(url)?;
                ctx.mark_succeeded(step_id);
                Ok(format!("opened `{url}`"))
            }
        }
    }

    /// Re-verifies real filesystem targets immediately before EVERY read-only and mutating
    /// filesystem operation to defend against NTFS junctions, symlink escapes, intermediate
    /// reparse-point components, protected OS targets, boundary violations, and TOCTOU races.
    fn revalidate_runtime_targets(&self, action: &TypedAction) -> Result<(), ExecutionError> {
        let allowed_roots = &self.policy.settings().allowed_roots;
        let check = |raw: &str,
                     allow_nonexistent_leaf: bool,
                     is_mutating: bool|
         -> Result<(), ExecutionError> {
            let p = Path::new(raw);
            let exists_or_symlink = std::fs::symlink_metadata(p).is_ok();
            let parent_exists = p
                .parent()
                .is_some_and(|parent| !parent.as_os_str().is_empty() && parent.exists());
            if !allowed_roots.is_empty() || exists_or_symlink || parent_exists {
                command_security::path_policy::verify_runtime_target_within_boundary_mode(
                    p,
                    allowed_roots,
                    allow_nonexistent_leaf,
                    is_mutating,
                )?;
            }
            Ok(())
        };

        match action {
            TypedAction::ReadFileMetadata { path } => check(path, false, false),
            TypedAction::ListDirectory { path, .. } => check(path, false, false),
            TypedAction::SearchFiles { root_path, .. } => check(root_path, false, false),
            TypedAction::CreateDirectory { path } => check(path, true, true),
            TypedAction::TrashPath { path } => check(path, false, true),
            TypedAction::DeletePathPermanently { path, .. } => check(path, false, true),
            TypedAction::CopyPath {
                source,
                destination,
                ..
            } => {
                check(source, false, false)?;
                check(destination, true, true)
            }
            TypedAction::MovePath {
                source,
                destination,
                ..
            } => {
                check(source, false, true)?;
                check(destination, true, true)
            }
            _ => Ok(()),
        }
    }

    fn collect_approval_targets(&self, plan: &ActionPlan) -> Vec<String> {
        let mut targets = Vec::new();
        for step in &plan.steps {
            for p in step.action.referenced_paths() {
                targets.push(p.to_owned());
            }
            match &step.action {
                TypedAction::LaunchApplication { app_id, .. } => {
                    targets.push(format!("app:{app_id}"));
                }
                TypedAction::InstallPackage { package_id, .. }
                | TypedAction::UninstallPackage { package_id } => {
                    targets.push(format!("pkg:{package_id}"));
                }
                TypedAction::OpenUrl { url } => targets.push(url.clone()),
                _ => {}
            }
        }
        targets
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_event(
        &self,
        execution_id: Uuid,
        plan_id: command_core::PlanId,
        plan_digest: Option<command_core::PlanDigest>,
        action_id: Option<String>,
        step_id: Option<command_core::StepId>,
        kind: AuditEventKind,
        policy_decision: Option<AuthorizationDecision>,
        risk: Option<ActionRisk>,
        outcome_summary: String,
        error_category: Option<String>,
    ) {
        let event = AuditEvent {
            event_id: Uuid::new_v4(),
            execution_id,
            plan_id,
            plan_digest,
            action_id,
            step_id,
            kind,
            timestamp: Utc::now(),
            platform: self.platform.target_platform(),
            policy_decision,
            risk,
            outcome_summary: redact_sensitive_text(&outcome_summary),
            error_category: error_category.map(|e| redact_sensitive_text(&e)),
        };
        let _ = self.audit_store.record_event(&event);
    }

    #[allow(clippy::too_many_arguments)]
    fn record_rejection_audit(
        &self,
        execution_id: Uuid,
        plan: &ActionPlan,
        raw_request_for_audit: &str,
        detected_language: LanguageCode,
        decision: AuthorizationDecision,
        event_kind: AuditEventKind,
        err: &ExecutionError,
    ) {
        let digest = compute_plan_digest(plan).ok();
        self.emit_event(
            execution_id,
            plan.plan_id,
            digest.clone(),
            plan.steps
                .first()
                .map(|s| canonical_action_id(&s.action).to_owned()),
            plan.steps.first().map(|s| s.step_id),
            event_kind,
            Some(decision),
            Some(plan.overall_risk),
            "execution denied or failed validation".to_owned(),
            Some(err.to_string()),
        );

        let record = AuditRecord {
            record_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            request_id: plan.request_id,
            detected_language,
            request_redacted: redact_sensitive_text(raw_request_for_audit),
            intent_id: Some(plan.intent.id.clone()),
            intelligence_layer: Some(plan.intent.source_layer),
            plan_id: Some(plan.plan_id),
            plan_digest: digest,
            overall_risk: Some(plan.overall_risk),
            authorization_decision: decision,
            execution_status: Some(ExecutionStatus::Aborted),
            error_code: Some(redact_sensitive_text(&err.to_string())),
            platform: self.platform.target_platform(),
        };
        let _ = self.audit_store.record(&record);
    }

    fn persist_summary_audit(
        &self,
        plan: &ActionPlan,
        authorization: &ActionAuthorization,
        raw_request_for_audit: &str,
        detected_language: LanguageCode,
        status: Option<ExecutionStatus>,
        error_code: Option<String>,
    ) -> Result<(), ExecutionError> {
        let audit = AuditRecord {
            record_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            request_id: plan.request_id,
            detected_language,
            request_redacted: redact_sensitive_text(raw_request_for_audit),
            intent_id: Some(plan.intent.id.clone()),
            intelligence_layer: Some(plan.intent.source_layer),
            plan_id: Some(plan.plan_id),
            plan_digest: Some(authorization.plan_digest.clone()),
            overall_risk: Some(authorization.risk_at_evaluation),
            authorization_decision: authorization.decision,
            execution_status: status,
            error_code: error_code.map(|e| redact_sensitive_text(&e)),
            platform: self.platform.target_platform(),
        };
        self.audit_store.record(&audit)
    }
}
