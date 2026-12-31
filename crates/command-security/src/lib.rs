//! Authoritative Security & Policy Engine for FARMAN.
//!
//! Mandatory security invariants enforced by this crate:
//! 1. Default-deny: only actions registered in `TrustedActionRegistry` are permitted;
//!    `fs.delete_permanently` and `proc.terminate` are `DeniedByDefault`.
//! 2. Risk is calculated independently by the Trusted Action Registry and policy engine —
//!    an LLM-provided or caller-provided lower risk can NEVER downgrade policy.
//! 3. Path traversal, protected OS paths, UNC shares, ADS, reserved device names,
//!    BiDi spoofing, symlink boundary escapes, special files, shell metacharacters,
//!    option injection, and privilege escalation are blocked fail-closed.
//! 4. High-risk and mutating actions require explicit single-use user confirmation
//!    bound cryptographically (SHA-256) to exact plan, parameters, targets, and nonce.
//! 5. Only `DefaultSecurityPolicy` / `AuthorizationService` can construct a
//!    `VerifiedExecutionPermit`.

pub mod authorization;
pub mod path_policy;
pub mod registry;

use chrono::{Duration, Utc};
use command_core::ports::SecurityPolicyEngine;
use command_core::{
    ActionAuthorization, ActionPlan, ActionRisk, AuthorizationActor, AuthorizationDecision,
    AuthorizationLevel, ExecutionError, PlanDigest, PolicyViolationKind, TypedAction,
    compute_plan_digest,
};
use std::path::PathBuf;
use uuid::Uuid;

pub use authorization::{
    AuthorizationService, TestApprovalProvider, compute_approval_binding_digest, plan_action_ids,
};
pub use path_policy::{
    strip_windows_verbatim_prefix, validate_no_control_or_bidi, validate_static_path,
    verify_runtime_target_within_boundary,
};
pub use registry::TrustedActionRegistry;

/// Policy settings governing allowed paths, applications, and confirmation lifetimes.
#[derive(Debug, Clone)]
pub struct PolicySettings {
    pub allowed_roots: Vec<PathBuf>,
    pub allowed_applications: Vec<String>,
    pub authorization_ttl_seconds: u64,
    pub max_plan_steps: usize,
}

impl Default for PolicySettings {
    fn default() -> Self {
        Self {
            allowed_roots: Vec::new(),
            allowed_applications: Vec::new(),
            authorization_ttl_seconds: 120,
            max_plan_steps: 12,
        }
    }
}

/// Sealed execution permit constructible ONLY inside `command-security`.
///
/// Prevents callers from passing unvalidated, unapproved, or tampered plans into `command-executor`.
#[derive(Debug, Clone)]
pub struct VerifiedExecutionPermit {
    plan: ActionPlan,
    authorization: ActionAuthorization,
    approval_nonce: Option<Uuid>,
}

impl VerifiedExecutionPermit {
    pub(crate) const fn from_verified(
        plan: ActionPlan,
        authorization: ActionAuthorization,
        approval_nonce: Option<Uuid>,
    ) -> Self {
        Self {
            plan,
            authorization,
            approval_nonce,
        }
    }

    #[must_use]
    pub const fn plan(&self) -> &ActionPlan {
        &self.plan
    }

    #[must_use]
    pub const fn authorization(&self) -> &ActionAuthorization {
        &self.authorization
    }

    #[must_use]
    pub const fn plan_digest(&self) -> &PlanDigest {
        &self.authorization.plan_digest
    }

    #[must_use]
    pub const fn approval_nonce(&self) -> Option<Uuid> {
        self.approval_nonce
    }
}

/// Fail-closed default-deny security policy engine implementing `SecurityPolicyEngine`.
#[derive(Debug, Clone)]
pub struct DefaultSecurityPolicy {
    settings: PolicySettings,
    registry: TrustedActionRegistry,
}

impl DefaultSecurityPolicy {
    #[must_use]
    pub fn new(settings: PolicySettings) -> Self {
        Self {
            settings,
            registry: TrustedActionRegistry::built_in(),
        }
    }

    #[must_use]
    pub const fn settings(&self) -> &PolicySettings {
        &self.settings
    }

    #[must_use]
    pub const fn registry(&self) -> &TrustedActionRegistry {
        &self.registry
    }

    #[must_use]
    pub const fn authorization_ttl_seconds(&self) -> u64 {
        self.settings.authorization_ttl_seconds
    }

    /// Validates every step of an `ActionPlan` against the Trusted Action Registry,
    /// intent compatibility, path/argument rules, and dynamic risk escalation.
    ///
    /// Never trusts `plan.overall_risk` or `step.risk` to downgrade security.
    pub fn validate_plan(&self, plan: &ActionPlan) -> Result<ActionRisk, ExecutionError> {
        if plan.steps.is_empty() && !plan.requires_clarification {
            return Err(ExecutionError::InvalidActionArguments(
                "action plan contains zero steps and does not request clarification".to_owned(),
            ));
        }

        if plan.steps.len() > self.settings.max_plan_steps {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::InvalidArgument,
                detail: format!(
                    "action plan has {} steps, exceeding max_plan_steps ({})",
                    plan.steps.len(),
                    self.settings.max_plan_steps
                ),
            });
        }

        let mut effective_risk = ActionRisk::ReadOnly;
        for step in &plan.steps {
            let def = self.registry.definition_for(&step.action)?;
            self.registry
                .verify_intent_compatibility(plan.intent.id.as_str(), &step.action)?;

            // Authoritative risk is NEVER downgraded by caller/LLM values
            let step_auth_risk = self.registry.effective_risk_for(&step.action)?;
            effective_risk = effective_risk.max(step_auth_risk).max(step.risk);

            if def.authorization_level == AuthorizationLevel::DeniedByDefault {
                return Err(ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::ForbiddenAction,
                    detail: format!(
                        "action `{}` is denied by default in Stage 3 security policy",
                        def.action_id
                    ),
                });
            }

            self.validate_action(&step.action)?;
        }

        // Preserve any explicit caller-side higher risk (e.g. Forbidden) while ignoring lower claims
        effective_risk = effective_risk.max(plan.overall_risk);

        if effective_risk.is_forbidden() {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::ForbiddenAction,
                detail: "action plan includes a forbidden risk level".to_owned(),
            });
        }

        Ok(effective_risk)
    }

    /// Evaluates a plan and, if auto-permitted by policy (read-only & unambiguous),
    /// issues a `VerifiedExecutionPermit`. Mutating or high-risk plans return
    /// `ExecutionError::UnauthorizedPlan` until explicitly confirmed.
    pub fn issue_auto_permit(
        &self,
        plan: ActionPlan,
    ) -> Result<VerifiedExecutionPermit, ExecutionError> {
        let auth = self.evaluate(&plan)?;
        if !auth.decision.permits_execution() {
            return Err(ExecutionError::UnauthorizedPlan {
                plan_id: plan.plan_id,
                reason: auth.reason,
            });
        }
        Ok(VerifiedExecutionPermit::from_verified(plan, auth, None))
    }

    /// Records explicit interactive user confirmation bound to the exact `expected_digest`
    /// and returns a time-bounded `VerifiedExecutionPermit`.
    pub fn confirm_and_issue_permit(
        &self,
        plan: ActionPlan,
        expected_digest: &PlanDigest,
        user_confirmed: bool,
    ) -> Result<VerifiedExecutionPermit, ExecutionError> {
        let effective_risk = self.validate_plan(&plan)?;
        let actual_digest = compute_plan_digest(&plan)?;

        if &actual_digest != expected_digest {
            return Err(ExecutionError::DigestMismatch {
                plan_id: plan.plan_id,
            });
        }

        if plan.requires_clarification {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::AmbiguousDestructiveIntent,
                detail: "cannot confirm an ambiguous plan before clarification".to_owned(),
            });
        }

        if !user_confirmed {
            return Err(ExecutionError::Cancelled);
        }

        let now = Utc::now();
        let ttl = i64::try_from(self.settings.authorization_ttl_seconds).unwrap_or(120);
        let nonce = Uuid::new_v4();
        let authorization = ActionAuthorization {
            authorization_id: Uuid::new_v4(),
            plan_id: plan.plan_id,
            plan_digest: actual_digest,
            decision: AuthorizationDecision::ExplicitlyConfirmed,
            risk_at_evaluation: effective_risk,
            granted_by: AuthorizationActor::InteractiveUser,
            granted_at: now,
            expires_at: Some(now + Duration::seconds(ttl)),
            reason: "explicit interactive user confirmation bound to plan digest".to_owned(),
        };

        Ok(VerifiedExecutionPermit::from_verified(
            plan,
            authorization,
            Some(nonce),
        ))
    }

    /// Validates a single `TypedAction` statically (re-callable immediately before step execution
    /// after symbolic `$step:<id>` paths have been resolved).
    pub fn validate_action(&self, action: &TypedAction) -> Result<(), ExecutionError> {
        let is_mutating = !matches!(
            action,
            TypedAction::ResolveKnownDirectory { .. }
                | TypedAction::ListDirectory { .. }
                | TypedAction::SearchFiles { .. }
                | TypedAction::ReadFileMetadata { .. }
                | TypedAction::CollectFileMetadata { .. }
                | TypedAction::SortResults { .. }
                | TypedAction::PresentResults { .. }
                | TypedAction::ListProcesses { .. }
                | TypedAction::QuerySystemInfo { .. }
        );

        for raw_path in action.referenced_paths() {
            validate_static_path(raw_path, &self.settings.allowed_roots, is_mutating)?;
        }

        match action {
            TypedAction::LaunchApplication { app_id, args } => {
                Self::validate_no_injection(app_id, "app_id")?;
                Self::reject_option_injection(app_id, "app_id")?;
                Self::reject_privilege_escalation(app_id)?;
                for arg in args {
                    Self::validate_no_injection(arg, "application argument")?;
                    Self::reject_privilege_escalation(arg)?;
                }
                if !self
                    .settings
                    .allowed_applications
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(app_id))
                {
                    return Err(ExecutionError::PolicyViolation {
                        kind: PolicyViolationKind::ForbiddenAction,
                        detail: format!("application `{app_id}` is not in the explicit allowlist"),
                    });
                }
            }
            TypedAction::OpenUrl { url } => {
                Self::validate_no_injection(url, "url")?;
                let lower = url.to_ascii_lowercase();
                if !(lower.starts_with("https://") || lower.starts_with("http://")) {
                    return Err(ExecutionError::PolicyViolation {
                        kind: PolicyViolationKind::DisallowedUrlScheme,
                        detail: format!(
                            "URL `{url}` must use an allowlisted http:// or https:// scheme"
                        ),
                    });
                }
            }
            TypedAction::ListProcesses { filter: Some(f) } => {
                Self::validate_no_injection(f, "process filter")?;
            }
            TypedAction::TerminateProcess { pid, .. } => {
                return Err(ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::ForbiddenAction,
                    detail: format!(
                        "process termination (pid={pid}) is denied by default in Stage 3"
                    ),
                });
            }
            TypedAction::InstallPackage {
                package_id,
                source_hint,
            } => {
                Self::validate_package_identifier(package_id)?;
                if let Some(src) = source_hint {
                    Self::validate_no_injection(src, "package source_hint")?;
                    Self::reject_option_injection(src, "package source_hint")?;
                }
            }
            TypedAction::UninstallPackage { package_id } => {
                Self::validate_package_identifier(package_id)?;
            }
            TypedAction::SearchFiles {
                extension, pattern, ..
            } => {
                if let Some(ext) = extension {
                    Self::validate_no_injection(ext, "file extension")?;
                    Self::reject_option_injection(ext, "file extension")?;
                }
                if let Some(pat) = pattern {
                    Self::validate_no_injection(pat, "search pattern")?;
                }
            }
            TypedAction::DeletePathPermanently { path, .. } => {
                return Err(ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::ForbiddenAction,
                    detail: format!(
                        "permanent deletion of `{path}` is denied by default; use safe Trash instead"
                    ),
                });
            }
            TypedAction::ResolveKnownDirectory { .. }
            | TypedAction::ListDirectory { .. }
            | TypedAction::ReadFileMetadata { .. }
            | TypedAction::CollectFileMetadata { .. }
            | TypedAction::SortResults { .. }
            | TypedAction::PresentResults { .. }
            | TypedAction::CreateDirectory { .. }
            | TypedAction::CopyPath { .. }
            | TypedAction::MovePath { .. }
            | TypedAction::TrashPath { .. }
            | TypedAction::ListProcesses { filter: None }
            | TypedAction::QuerySystemInfo { .. } => {}
        }

        Ok(())
    }

    /// Strictly validates package identifiers (prevents option injection `-flag`, path separators,
    /// shell metacharacters, and privilege-escalation binary names).
    pub fn validate_package_identifier(package_id: &str) -> Result<(), ExecutionError> {
        let trimmed = package_id.trim();
        if trimmed.is_empty() || trimmed.len() > 128 {
            return Err(ExecutionError::InvalidActionArguments(
                "package_id must be 1..=128 characters".to_owned(),
            ));
        }
        Self::validate_no_injection(trimmed, "package_id")?;
        Self::reject_option_injection(trimmed, "package_id")?;
        Self::reject_privilege_escalation(trimmed)?;

        if !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+' | b'@'))
        {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::InvalidArgument,
                detail: format!("package_id `{trimmed}` contains disallowed characters"),
            });
        }
        Ok(())
    }

    fn validate_no_injection(value: &str, field: &str) -> Result<(), ExecutionError> {
        validate_no_control_or_bidi(value, field)?;
        let forbidden_tokens = [";", "&&", "||", "|", "`", "$(", ">", "<"];
        if forbidden_tokens.iter().any(|tok| value.contains(tok)) {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::ShellMetacharacterInjection,
                detail: format!("disallowed shell metacharacter in {field}: `{value}`"),
            });
        }
        Ok(())
    }

    fn reject_option_injection(value: &str, field: &str) -> Result<(), ExecutionError> {
        if value.trim_start().starts_with('-') {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::OptionInjection,
                detail: format!("leading `-` option-injection rejected in {field}: `{value}`"),
            });
        }
        Ok(())
    }

    fn reject_privilege_escalation(value: &str) -> Result<(), ExecutionError> {
        let lower = value.to_ascii_lowercase();
        let escalation_binaries = ["sudo", "su", "doas", "runas", "pkexec", "gsudo"];
        let base = lower
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&lower)
            .trim_end_matches(".exe");
        if escalation_binaries.contains(&base) {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::PrivilegeEscalationAttempt,
                detail: format!("privilege escalation binary `{value}` is forbidden"),
            });
        }
        Ok(())
    }
}

impl SecurityPolicyEngine for DefaultSecurityPolicy {
    fn evaluate(&self, plan: &ActionPlan) -> Result<ActionAuthorization, ExecutionError> {
        let effective_risk = self.validate_plan(plan)?;
        let digest = compute_plan_digest(plan)?;
        let now = Utc::now();

        if plan.requires_clarification {
            return Ok(ActionAuthorization {
                authorization_id: Uuid::new_v4(),
                plan_id: plan.plan_id,
                plan_digest: digest,
                decision: AuthorizationDecision::ClarificationRequired,
                risk_at_evaluation: effective_risk,
                granted_by: AuthorizationActor::PolicyEngine,
                granted_at: now,
                expires_at: None,
                reason: "ambiguous request requires user clarification before authorization"
                    .to_owned(),
            });
        }

        let all_auto_permitted = plan.steps.iter().all(|s| {
            self.registry
                .definition_for(&s.action)
                .is_ok_and(|d| d.authorization_level == AuthorizationLevel::AutoPermitted)
        });

        let (decision, reason, expires_at) = match (effective_risk, all_auto_permitted) {
            (ActionRisk::ReadOnly, true) => {
                let ttl = i64::try_from(self.settings.authorization_ttl_seconds).unwrap_or(120);
                (
                    AuthorizationDecision::AutoPermitted,
                    "read-only validated action auto-permitted by trusted policy".to_owned(),
                    Some(now + Duration::seconds(ttl)),
                )
            }
            (ActionRisk::Forbidden | ActionRisk::Critical, _) => (
                AuthorizationDecision::BlockedByPolicy,
                format!("action with risk `{effective_risk:?}` is denied by default policy"),
                None,
            ),
            _ => (
                AuthorizationDecision::ConfirmationRequired,
                format!(
                    "action with risk `{effective_risk:?}` requires explicit user confirmation"
                ),
                None,
            ),
        };

        Ok(ActionAuthorization {
            authorization_id: Uuid::new_v4(),
            plan_id: plan.plan_id,
            plan_digest: digest,
            decision,
            risk_at_evaluation: effective_risk,
            granted_by: AuthorizationActor::PolicyEngine,
            granted_at: now,
            expires_at,
            reason,
        })
    }

    fn verify_authorization(
        &self,
        plan: &ActionPlan,
        authorization: &ActionAuthorization,
    ) -> Result<(), ExecutionError> {
        let effective_risk = self.validate_plan(plan)?;

        if authorization.plan_id != plan.plan_id {
            return Err(ExecutionError::UnauthorizedPlan {
                plan_id: plan.plan_id,
                reason: "authorization plan_id does not match plan".to_owned(),
            });
        }

        let actual_digest = compute_plan_digest(plan)?;
        if actual_digest != authorization.plan_digest {
            return Err(ExecutionError::DigestMismatch {
                plan_id: plan.plan_id,
            });
        }

        if let Some(exp) = authorization.expires_at
            && Utc::now() > exp
        {
            return Err(ExecutionError::AuthorizationExpired {
                plan_id: plan.plan_id,
            });
        }

        if plan.requires_clarification {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::AmbiguousDestructiveIntent,
                detail: "plan requires clarification and cannot be executed".to_owned(),
            });
        }

        match effective_risk {
            ActionRisk::ReadOnly => {
                if !authorization.decision.permits_execution() {
                    return Err(ExecutionError::UnauthorizedPlan {
                        plan_id: plan.plan_id,
                        reason: format!(
                            "decision `{:?}` does not permit execution",
                            authorization.decision
                        ),
                    });
                }
            }
            ActionRisk::Low | ActionRisk::Medium | ActionRisk::High => {
                if authorization.decision != AuthorizationDecision::ExplicitlyConfirmed
                    || authorization.granted_by != AuthorizationActor::InteractiveUser
                {
                    return Err(ExecutionError::PolicyViolation {
                        kind: PolicyViolationKind::MissingExplicitConfirmation,
                        detail: format!(
                            "risk `{effective_risk:?}` requires ExplicitlyConfirmed authorization by InteractiveUser"
                        ),
                    });
                }
            }
            ActionRisk::Critical | ActionRisk::Forbidden => {
                return Err(ExecutionError::PolicyViolation {
                    kind: PolicyViolationKind::ForbiddenAction,
                    detail: format!(
                        "risk `{effective_risk:?}` is denied by default and cannot execute"
                    ),
                });
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use command_core::{
        ActionStep, ApprovalProvider, CONTRACT_SCHEMA_VERSION, ConfidenceScore, IntelligenceLayer,
        Intent, IntentCategory, IntentConfidence, IntentFamily, IntentId, LanguageCode,
        LocalizedText, NonInteractiveDenyProvider, PlanId, PlanStatus, RequestId, StepId,
        SystemInfoAspect,
    };

    fn make_plan(
        intent_id: &str,
        action: TypedAction,
        claimed_risk: ActionRisk,
        requires_clarification: bool,
    ) -> Result<ActionPlan, Box<dyn std::error::Error>> {
        let step = ActionStep {
            step_id: StepId::new(),
            order: 0,
            depends_on: Vec::new(),
            action,
            risk: claimed_risk,
            reversible: true,
            preview_description: LocalizedText::new("test step", "مرحله آزمون"),
        };
        Ok(ActionPlan {
            schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
            plan_id: PlanId::new(),
            request_id: RequestId::new(),
            detected_language: LanguageCode::English,
            status: if requires_clarification {
                PlanStatus::RequiresClarification
            } else {
                PlanStatus::Interpreted
            },
            intent: Intent {
                id: IntentId::new(intent_id)?,
                family: IntentFamily::from_intent_id(intent_id),
                category: IntentCategory::FileSystem,
                source_layer: IntelligenceLayer::FastNlp,
                summary_key: "test".to_owned(),
                matched_pattern: None,
            },
            confidence: IntentConfidence::new(
                ConfidenceScore::new(0.95)?,
                IntelligenceLayer::FastNlp,
                None,
                "unit test",
            ),
            target_entities: Vec::new(),
            parameters: Vec::new(),
            constraints: Vec::new(),
            overall_risk: claimed_risk,
            steps: vec![step],
            missing_information: Vec::new(),
            requires_clarification,
            clarification_prompt_key: None,
            human_summary: LocalizedText::new("summary", "خلاصه"),
            created_at: Utc::now(),
        })
    }

    #[test]
    fn blocks_traversal_protected_paths_unc_ads_reserved_and_bidi()
    -> Result<(), Box<dyn std::error::Error>> {
        let policy = DefaultSecurityPolicy::new(PolicySettings::default());
        for bad in [
            "./docs/../../etc",
            r"C:\Windows\System32",
            r"\\server\share\file.txt",
            "./notes.txt:hidden_stream",
            "./CON.txt",
            "./safe_\u{202E}exe.txt",
        ] {
            let plan = make_plan(
                "file.list",
                TypedAction::ListDirectory {
                    path: bad.to_owned(),
                    include_hidden: false,
                },
                ActionRisk::ReadOnly,
                false,
            )?;
            assert!(
                policy.evaluate(&plan).is_err(),
                "expected block for `{bad}`"
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_risk_downgrade_and_intent_action_mismatch_and_permanent_delete()
    -> Result<(), Box<dyn std::error::Error>> {
        let policy = DefaultSecurityPolicy::new(PolicySettings::default());

        // Caller claims ReadOnly for TrashPath -> policy MUST escalate to High + ConfirmationRequired
        let trash_plan = make_plan(
            "file.delete",
            TypedAction::TrashPath {
                path: "./sandbox/old.tmp".to_owned(),
            },
            ActionRisk::ReadOnly,
            false,
        )?;
        let auth = policy.evaluate(&trash_plan)?;
        assert_eq!(auth.risk_at_evaluation, ActionRisk::High);
        assert_eq!(auth.decision, AuthorizationDecision::ConfirmationRequired);

        // Permanent deletion is denied by default
        let perm_del = make_plan(
            "test.action",
            TypedAction::DeletePathPermanently {
                path: "./sandbox/old.tmp".to_owned(),
                recursive: false,
            },
            ActionRisk::ReadOnly,
            false,
        )?;
        assert!(policy.evaluate(&perm_del).is_err());

        // Intent mismatch: `system.info` sneaking in a `TrashPath`
        let mismatched = make_plan(
            "system.info",
            TypedAction::TrashPath {
                path: "./sandbox/old.tmp".to_owned(),
            },
            ActionRisk::High,
            false,
        )?;
        assert!(matches!(
            policy.evaluate(&mismatched),
            Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::IntentActionMismatch,
                ..
            })
        ));
        Ok(())
    }

    #[test]
    fn enforces_single_use_replay_protection_non_interactive_denial_and_tamper_detection()
    -> Result<(), Box<dyn std::error::Error>> {
        let policy = DefaultSecurityPolicy::new(PolicySettings::default());
        let auth_svc = AuthorizationService::new(policy.clone());

        let plan = make_plan(
            "file.delete",
            TypedAction::TrashPath {
                path: "./sandbox/old.tmp".to_owned(),
            },
            ActionRisk::High,
            false,
        )?;
        let targets = vec!["./sandbox/old.tmp".to_owned()];

        // Non-interactive provider MUST deny confirmation-required action
        assert!(
            auth_svc
                .authorize_with_provider(plan.clone(), targets.clone(), &NonInteractiveDenyProvider)
                .is_err()
        );

        // Single-use test approval succeeds once, then replay MUST fail
        let req = auth_svc.create_approval_request(&plan, targets.clone())?;
        let provider = TestApprovalProvider::approve("user clicked confirm");
        let decision = provider.request_approval(&req);
        let permit = auth_svc.verify_and_issue_permit(plan.clone(), &req, &decision, &targets)?;
        assert!(
            policy
                .verify_authorization(permit.plan(), permit.authorization())
                .is_ok()
        );

        let replay = auth_svc.verify_and_issue_permit(plan.clone(), &req, &decision, &targets);
        assert!(matches!(
            replay,
            Err(ExecutionError::ApprovalReplayDetected { .. })
        ));

        // Target substitution MUST fail with DigestMismatch
        let req2 = auth_svc.create_approval_request(&plan, targets)?;
        let decision2 = provider.request_approval(&req2);
        let substituted = vec!["./sandbox/other_important.doc".to_owned()];
        let sub_res = auth_svc.verify_and_issue_permit(plan, &req2, &decision2, &substituted);
        assert!(matches!(
            sub_res,
            Err(ExecutionError::DigestMismatch { .. })
        ));
        Ok(())
    }

    #[test]
    fn auto_permits_validated_readonly_queries() -> Result<(), Box<dyn std::error::Error>> {
        let policy = DefaultSecurityPolicy::new(PolicySettings::default());
        let plan = make_plan(
            "system.info",
            TypedAction::QuerySystemInfo {
                aspect: SystemInfoAspect::OsVersion,
            },
            ActionRisk::ReadOnly,
            false,
        )?;
        let permit = policy.issue_auto_permit(plan)?;
        assert_eq!(
            permit.authorization().decision,
            AuthorizationDecision::AutoPermitted
        );
        Ok(())
    }
}
