//! Explicit user authorization workflow types, approval binding, and provider trait.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::action::ActionRisk;
use crate::types::{LocalizedText, PlanDigest, PlanId, StepId};

/// Policy version included in cryptographic approval digests.
pub const SECURITY_POLICY_VERSION: &str = "1.0.0";

/// Structured approval request generated strictly from trusted registry metadata
/// and validated parameters — never solely from untrusted LLM explanatory text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub request_id: Uuid,
    pub plan_id: PlanId,
    pub action_ids: Vec<String>,
    pub step_ids: Vec<StepId>,
    pub trusted_description: LocalizedText,
    pub target_resources: Vec<String>,
    pub expected_side_effects: LocalizedText,
    pub risk: ActionRisk,
    pub requires_network: bool,
    pub requires_privileges: bool,
    pub policy_version: String,
    pub plan_digest: PlanDigest,
    pub binding_digest: PlanDigest,
    pub nonce: Uuid,
    pub session_id: Uuid,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Outcome returned by an `ApprovalProvider`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalOutcome {
    Pending,
    Approved,
    Rejected,
    Expired,
    Cancelled,
    Unavailable,
}

/// Auditable decision record returned by an `ApprovalProvider`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalDecisionRecord {
    pub request_id: Uuid,
    pub nonce: Uuid,
    pub binding_digest: PlanDigest,
    pub outcome: ApprovalOutcome,
    pub decided_at: DateTime<Utc>,
    pub reason: String,
}

/// Abstraction for interactive or non-interactive approval channels.
///
/// Production code MUST default to `NonInteractiveDenyProvider` whenever no
/// trusted interactive confirmation channel (CLI TTY prompt or Stage 4 GUI modal) is present.
pub trait ApprovalProvider: Send + Sync {
    fn request_approval(&self, request: &ApprovalRequest) -> ApprovalDecisionRecord;
}

/// Production-safe non-interactive provider that always denies confirmation-required operations.
#[derive(Debug, Default, Clone, Copy)]
pub struct NonInteractiveDenyProvider;

impl ApprovalProvider for NonInteractiveDenyProvider {
    fn request_approval(&self, request: &ApprovalRequest) -> ApprovalDecisionRecord {
        ApprovalDecisionRecord {
            request_id: request.request_id,
            nonce: request.nonce,
            binding_digest: request.binding_digest.clone(),
            outcome: ApprovalOutcome::Unavailable,
            decided_at: Utc::now(),
            reason:
                "no trusted interactive approval channel available; confirmation-required action denied"
                    .to_owned(),
        }
    }
}
