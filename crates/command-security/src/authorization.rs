//! Cryptographic approval binding, single-use replay prevention, and AuthorizationService.
//!
//! Security invariants:
//! - Approval requests are constructed from trusted ActionRegistry metadata and validated
//!   parameters — never solely from LLM explanatory prose.
//! - Each approval binds canonical plan digest + resolved targets + policy version +
//!   unique single-use nonce + session ID via SHA-256.
//! - Nonces are single-use; replaying an approval decision fails closed (`ApprovalReplayDetected`).
//! - Production callers default to `NonInteractiveDenyProvider`.

use chrono::{Duration, Utc};
use command_core::{
    ActionAuthorization, ActionPlan, ApprovalDecisionRecord, ApprovalOutcome, ApprovalProvider,
    ApprovalRequest, AuthorizationActor, AuthorizationDecision, ExecutionError, LocalizedText,
    PlanDigest, PolicyViolationKind, SECURITY_POLICY_VERSION, canonical_action_id,
    compute_plan_digest,
};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::Mutex;
use uuid::Uuid;

use crate::registry::TrustedActionRegistry;
use crate::{DefaultSecurityPolicy, VerifiedExecutionPermit};

/// Computes a deterministic SHA-256 binding digest over:
/// canonical `ActionPlan` digest + exact target resources + policy version + nonce + session ID.
pub fn compute_approval_binding_digest(
    plan_digest: &PlanDigest,
    target_resources: &[String],
    policy_version: &str,
    nonce: Uuid,
    session_id: Uuid,
) -> Result<PlanDigest, ExecutionError> {
    let payload = serde_json::json!({
        "plan_digest": plan_digest.as_str(),
        "target_resources": target_resources,
        "policy_version": policy_version,
        "nonce": nonce.to_string(),
        "session_id": session_id.to_string(),
    });
    let bytes = serde_json::to_vec(&payload)
        .map_err(|e| ExecutionError::InvalidActionArguments(e.to_string()))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = PlanDigest::from_hex(hex::encode(hasher.finalize()))?;
    Ok(digest)
}

/// Manages structured approval requests, single-use nonce tracking, and permit issuance.
#[derive(Debug)]
pub struct AuthorizationService {
    policy: DefaultSecurityPolicy,
    session_id: Uuid,
    consumed_nonces: Mutex<HashSet<Uuid>>,
}

impl AuthorizationService {
    #[must_use]
    pub fn new(policy: DefaultSecurityPolicy) -> Self {
        Self {
            policy,
            session_id: Uuid::new_v4(),
            consumed_nonces: Mutex::new(HashSet::new()),
        }
    }

    #[must_use]
    pub const fn session_id(&self) -> Uuid {
        self.session_id
    }

    #[must_use]
    pub const fn policy(&self) -> &DefaultSecurityPolicy {
        &self.policy
    }

    /// Constructs a trusted `ApprovalRequest` from registry metadata and resolved targets.
    pub fn create_approval_request(
        &self,
        plan: &ActionPlan,
        resolved_targets: Vec<String>,
    ) -> Result<ApprovalRequest, ExecutionError> {
        let effective_risk = self.policy.validate_plan(plan)?;
        let plan_digest = compute_plan_digest(plan)?;
        let registry = self.policy.registry();

        let mut action_ids = Vec::with_capacity(plan.steps.len());
        let mut step_ids = Vec::with_capacity(plan.steps.len());
        let mut requires_network = false;
        let mut requires_privileges = false;
        let mut desc_en = Vec::new();
        let mut desc_fa = Vec::new();
        let mut effects_en = Vec::new();
        let mut effects_fa = Vec::new();

        for step in &plan.steps {
            let def = registry.definition_for(&step.action)?;
            action_ids.push(def.action_id.clone());
            step_ids.push(step.step_id);
            requires_network |= def.requires_network;
            requires_privileges |= def.requires_privileges;
            desc_en.push(format!(
                "{}: {}",
                def.action_id, step.preview_description.en
            ));
            desc_fa.push(format!(
                "{}: {}",
                def.action_id, step.preview_description.fa
            ));
            if def.reversible {
                effects_en.push(format!("{} (reversible)", def.action_id));
                effects_fa.push(format!("{} (قابل بازگشت)", def.action_id));
            } else {
                effects_en.push(format!(
                    "{} (external / non-reversible side effect)",
                    def.action_id
                ));
                effects_fa.push(format!("{} (اثر جانبی غیرقابل بازگشت)", def.action_id));
            }
        }

        let nonce = Uuid::new_v4();
        let binding_digest = compute_approval_binding_digest(
            &plan_digest,
            &resolved_targets,
            SECURITY_POLICY_VERSION,
            nonce,
            self.session_id,
        )?;

        let now = Utc::now();
        let ttl = i64::try_from(self.policy.authorization_ttl_seconds()).unwrap_or(120);

        Ok(ApprovalRequest {
            request_id: Uuid::new_v4(),
            plan_id: plan.plan_id,
            action_ids,
            step_ids,
            trusted_description: LocalizedText::new(desc_en.join(" | "), desc_fa.join(" | ")),
            target_resources: resolved_targets,
            expected_side_effects: LocalizedText::new(effects_en.join("; "), effects_fa.join("؛ ")),
            risk: effective_risk,
            requires_network,
            requires_privileges,
            policy_version: SECURITY_POLICY_VERSION.to_owned(),
            plan_digest,
            binding_digest,
            nonce,
            session_id: self.session_id,
            issued_at: now,
            expires_at: now + Duration::seconds(ttl),
        })
    }

    /// Drives the complete authorization workflow through `provider`, enforcing:
    /// - Re-validation of the plan & targets
    /// - Expiration verification
    /// - Cryptographic `binding_digest` verification (blocks plan/target/parameter tampering)
    /// - Single-use nonce consumption (blocks approval replay!)
    pub fn authorize_with_provider(
        &self,
        plan: ActionPlan,
        resolved_targets: Vec<String>,
        provider: &dyn ApprovalProvider,
    ) -> Result<
        (
            ApprovalRequest,
            ApprovalDecisionRecord,
            VerifiedExecutionPermit,
        ),
        ExecutionError,
    > {
        let request = self.create_approval_request(&plan, resolved_targets.clone())?;
        let decision = provider.request_approval(&request);
        let permit = self.verify_and_issue_permit(plan, &request, &decision, &resolved_targets)?;
        Ok((request, decision, permit))
    }

    /// Validates a returned `ApprovalDecisionRecord` against `request` and the current `plan`
    /// and `resolved_targets`, consumes its single-use nonce, and returns a `VerifiedExecutionPermit`.
    pub fn verify_and_issue_permit(
        &self,
        plan: ActionPlan,
        request: &ApprovalRequest,
        decision: &ApprovalDecisionRecord,
        current_targets: &[String],
    ) -> Result<VerifiedExecutionPermit, ExecutionError> {
        let effective_risk = self.policy.validate_plan(&plan)?;
        if plan.requires_clarification {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::AmbiguousDestructiveIntent,
                detail: "ambiguous plan cannot be authorized before clarification".to_owned(),
            });
        }

        // Reject denied/rejected/cancelled/unavailable/pending outcomes
        match decision.outcome {
            ApprovalOutcome::Approved => {}
            ApprovalOutcome::Expired => {
                return Err(ExecutionError::AuthorizationExpired {
                    plan_id: plan.plan_id,
                });
            }
            ApprovalOutcome::Cancelled => return Err(ExecutionError::Cancelled),
            ApprovalOutcome::Rejected | ApprovalOutcome::Unavailable | ApprovalOutcome::Pending => {
                return Err(ExecutionError::UnauthorizedPlan {
                    plan_id: plan.plan_id,
                    reason: format!("{:?}: {}", decision.outcome, decision.reason),
                });
            }
        }

        // Check expiration against current clock
        if Utc::now() > request.expires_at {
            return Err(ExecutionError::AuthorizationExpired {
                plan_id: plan.plan_id,
            });
        }

        // Recompute canonical plan digest + binding digest to detect any plan/param/target tampering
        let live_plan_digest = compute_plan_digest(&plan)?;
        if live_plan_digest != request.plan_digest {
            return Err(ExecutionError::DigestMismatch {
                plan_id: plan.plan_id,
            });
        }

        let live_binding = compute_approval_binding_digest(
            &live_plan_digest,
            current_targets,
            SECURITY_POLICY_VERSION,
            request.nonce,
            self.session_id,
        )?;
        if live_binding != request.binding_digest || decision.binding_digest != live_binding {
            return Err(ExecutionError::DigestMismatch {
                plan_id: plan.plan_id,
            });
        }
        if decision.nonce != request.nonce || decision.request_id != request.request_id {
            return Err(ExecutionError::PolicyViolation {
                kind: PolicyViolationKind::ApprovalReplay,
                detail: "approval decision nonce or request_id mismatch".to_owned(),
            });
        }

        // Single-use replay protection: atomically record nonce consumption
        {
            let mut guard = self.consumed_nonces.lock().map_err(|_| {
                ExecutionError::AuditPersistenceFailed("nonce store lock poisoned".to_owned())
            })?;
            if !guard.insert(request.nonce) {
                return Err(ExecutionError::ApprovalReplayDetected {
                    nonce: request.nonce,
                });
            }
        }

        let authorization = ActionAuthorization {
            authorization_id: Uuid::new_v4(),
            plan_id: plan.plan_id,
            plan_digest: live_plan_digest,
            decision: AuthorizationDecision::ExplicitlyConfirmed,
            risk_at_evaluation: effective_risk,
            granted_by: AuthorizationActor::InteractiveUser,
            granted_at: decision.decided_at,
            expires_at: Some(request.expires_at),
            reason: format!(
                "single-use interactive approval bound to nonce {} and policy v{}",
                request.nonce, SECURITY_POLICY_VERSION
            ),
        };

        Ok(VerifiedExecutionPermit::from_verified(
            plan,
            authorization,
            Some(request.nonce),
        ))
    }

    /// Returns whether a single-use approval nonce has already been consumed in this session.
    #[must_use]
    pub fn is_nonce_consumed(&self, nonce: Uuid) -> bool {
        self.consumed_nonces
            .lock()
            .map(|g| g.contains(&nonce))
            .unwrap_or(true)
    }
}

/// Test-only deterministic approval provider. NEVER wire into production defaults.
#[derive(Debug, Clone)]
pub struct TestApprovalProvider {
    outcome: ApprovalOutcome,
    reason: String,
    tamper_digest: bool,
}

impl TestApprovalProvider {
    #[must_use]
    pub fn approve(reason: impl Into<String>) -> Self {
        Self {
            outcome: ApprovalOutcome::Approved,
            reason: reason.into(),
            tamper_digest: false,
        }
    }

    #[must_use]
    pub fn reject(reason: impl Into<String>) -> Self {
        Self {
            outcome: ApprovalOutcome::Rejected,
            reason: reason.into(),
            tamper_digest: false,
        }
    }

    #[must_use]
    pub fn with_tampered_digest(mut self) -> Self {
        self.tamper_digest = true;
        self
    }
}

impl ApprovalProvider for TestApprovalProvider {
    fn request_approval(&self, request: &ApprovalRequest) -> ApprovalDecisionRecord {
        let digest = if self.tamper_digest {
            PlanDigest::from_hex("f".repeat(64)).unwrap_or_else(|_| request.binding_digest.clone())
        } else {
            request.binding_digest.clone()
        };
        ApprovalDecisionRecord {
            request_id: request.request_id,
            nonce: request.nonce,
            binding_digest: digest,
            outcome: self.outcome,
            decided_at: Utc::now(),
            reason: self.reason.clone(),
        }
    }
}

/// Helper summarizing trusted action IDs present in an `ActionPlan`.
#[must_use]
pub fn plan_action_ids(plan: &ActionPlan, registry: &TrustedActionRegistry) -> Vec<String> {
    plan.steps
        .iter()
        .map(|s| {
            registry.definition_for(&s.action).map_or_else(
                |_| canonical_action_id(&s.action).to_owned(),
                |d| d.action_id.clone(),
            )
        })
        .collect()
}
