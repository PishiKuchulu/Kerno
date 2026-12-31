//! Typed action plan, risk classification, parameters, constraints, validation,
//! authorization, execution, and audit records.
//!
//! Security invariant: `TypedAction` deliberately excludes any raw shell command string
//! variant. Every operating-system action must be represented as an explicit, validated
//! variant with typed parameters.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::DomainError;
use crate::intent::{EntityKind, ExtractedEntity, IntelligenceLayer, Intent, IntentConfidence};
use crate::types::{
    IntentId, LanguageCode, LocalizedText, PlanDigest, PlanId, RequestId, StepId, TargetPlatform,
};

/// Ordered security risk classification for actions and plans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionRisk {
    /// Pure inspection with no state mutation (e.g. list/search/sort files, query OS info).
    ReadOnly,
    /// Low-impact reversible mutation (e.g. create directory, launch allowlisted app).
    Low,
    /// State mutation that may alter user files or processes (e.g. move/copy without overwrite).
    Medium,
    /// Potentially destructive or security-relevant operation requiring explicit confirmation.
    High,
    /// Irreversible destructive operation (e.g. permanent delete, force-kill process).
    Critical,
    /// Categorically disallowed by policy (e.g. privilege escalation, arbitrary shell execution).
    Forbidden,
}

impl ActionRisk {
    #[must_use]
    pub const fn requires_explicit_confirmation(self) -> bool {
        matches!(self, Self::Medium | Self::High | Self::Critical)
    }

    #[must_use]
    pub const fn is_forbidden(self) -> bool {
        matches!(self, Self::Forbidden)
    }
}

/// Explicit outcome status of an `ActionPlan` / `IntelligenceResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Interpreted,
    RequiresClarification,
    UnsupportedIntent,
    LowConfidence,
    InvalidProposedPlan,
    ModelUnavailable,
    ProcessingFailure,
}

/// System information categories permitted for read-only inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInfoAspect {
    OsVersion,
    Hostname,
    DiskSpace,
    MemorySummary,
    CurrentDirectory,
    HardwareSummary,
}

/// Well-known user directories resolved via an explicit platform resolution step
/// rather than assumed or hardcoded by the planner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnownDirectory {
    Home,
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    CurrentWorkingDirectory,
}

/// Supported file sorting fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortFieldKind {
    Name,
    Size,
    ModifiedDate,
    CreatedDate,
    Extension,
}

/// Supported sort ordering directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirectionKind {
    Ascending,
    Descending,
}

/// Closed, strictly typed operating-system and planning actions supported by FARMAN.
///
/// There is intentionally NO `RawShellCommand(String)` variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TypedAction {
    ResolveKnownDirectory {
        location: KnownDirectory,
        fallback_path: Option<String>,
    },
    ListDirectory {
        path: String,
        include_hidden: bool,
    },
    SearchFiles {
        root_path: String,
        extension: Option<String>,
        pattern: Option<String>,
        min_size_bytes: Option<u64>,
        max_size_bytes: Option<u64>,
        modified_after: Option<String>,
        recursive: bool,
    },
    ReadFileMetadata {
        path: String,
    },
    CollectFileMetadata {
        from_step_id: StepId,
    },
    SortResults {
        from_step_id: StepId,
        field: SortFieldKind,
        direction: SortDirectionKind,
        limit: Option<u32>,
    },
    PresentResults {
        from_step_id: StepId,
    },
    CreateDirectory {
        path: String,
    },
    CopyPath {
        source: String,
        destination: String,
        overwrite: bool,
    },
    MovePath {
        source: String,
        destination: String,
        overwrite: bool,
    },
    TrashPath {
        path: String,
    },
    DeletePathPermanently {
        path: String,
        recursive: bool,
    },
    LaunchApplication {
        app_id: String,
        /// Strictly separated argument array; never interpolated into a shell string.
        args: Vec<String>,
    },
    InstallPackage {
        package_id: String,
        source_hint: Option<String>,
    },
    UninstallPackage {
        package_id: String,
    },
    ListProcesses {
        filter: Option<String>,
    },
    TerminateProcess {
        pid: u32,
        force: bool,
    },
    QuerySystemInfo {
        aspect: SystemInfoAspect,
    },
    OpenUrl {
        url: String,
    },
}

impl TypedAction {
    /// Returns the baseline inherent risk classification of this action variant.
    #[must_use]
    pub const fn baseline_risk(&self) -> ActionRisk {
        match self {
            Self::ResolveKnownDirectory { .. }
            | Self::ListDirectory { .. }
            | Self::SearchFiles { .. }
            | Self::ReadFileMetadata { .. }
            | Self::CollectFileMetadata { .. }
            | Self::SortResults { .. }
            | Self::PresentResults { .. }
            | Self::ListProcesses { .. }
            | Self::QuerySystemInfo { .. } => ActionRisk::ReadOnly,
            Self::CreateDirectory { .. }
            | Self::LaunchApplication { .. }
            | Self::OpenUrl { .. } => ActionRisk::Low,
            Self::CopyPath {
                overwrite: false, ..
            }
            | Self::MovePath {
                overwrite: false, ..
            } => ActionRisk::Medium,
            Self::CopyPath {
                overwrite: true, ..
            }
            | Self::MovePath {
                overwrite: true, ..
            }
            | Self::TrashPath { .. }
            | Self::InstallPackage { .. }
            | Self::UninstallPackage { .. } => ActionRisk::High,
            Self::DeletePathPermanently { .. } | Self::TerminateProcess { .. } => {
                ActionRisk::Critical
            }
        }
    }

    /// Returns whether the action is destructive or permanently mutates state.
    #[must_use]
    pub const fn is_destructive(&self) -> bool {
        matches!(
            self,
            Self::CopyPath {
                overwrite: true,
                ..
            } | Self::MovePath {
                overwrite: true,
                ..
            } | Self::TrashPath { .. }
                | Self::DeletePathPermanently { .. }
                | Self::UninstallPackage { .. }
                | Self::TerminateProcess { .. }
        )
    }

    /// Collects all literal filesystem paths referenced by this action for policy validation.
    /// Symbolic step-output references (`$step:<uuid>`) are excluded from literal path checks
    /// because they resolve from an earlier validated step.
    #[must_use]
    pub fn referenced_paths(&self) -> Vec<&str> {
        let mut paths = Vec::new();
        match self {
            Self::ResolveKnownDirectory {
                fallback_path: Some(p),
                ..
            } => paths.push(p.as_str()),
            Self::ListDirectory { path, .. }
            | Self::ReadFileMetadata { path }
            | Self::TrashPath { path }
            | Self::DeletePathPermanently { path, .. } => paths.push(path.as_str()),
            Self::CreateDirectory { path } => {
                if let Some(rest) = path.strip_prefix("$step:") {
                    // Validate any appended relative child path segment statically for traversal/reserved names.
                    if let Some((_, child)) = rest.split_once('/')
                        && !child.is_empty()
                    {
                        paths.push(child);
                    }
                } else {
                    paths.push(path.as_str());
                }
            }
            Self::SearchFiles { root_path, .. } => {
                if !root_path.starts_with("$step:") {
                    paths.push(root_path.as_str());
                }
            }
            Self::CopyPath {
                source,
                destination,
                ..
            }
            | Self::MovePath {
                source,
                destination,
                ..
            } => {
                for p in [source.as_str(), destination.as_str()] {
                    if let Some(rest) = p.strip_prefix("$step:") {
                        if let Some((_, child)) = rest.split_once('/')
                            && !child.is_empty()
                        {
                            paths.push(child);
                        }
                    } else {
                        paths.push(p);
                    }
                }
            }
            Self::ResolveKnownDirectory {
                fallback_path: None,
                ..
            }
            | Self::CollectFileMetadata { .. }
            | Self::SortResults { .. }
            | Self::PresentResults { .. }
            | Self::LaunchApplication { .. }
            | Self::InstallPackage { .. }
            | Self::UninstallPackage { .. }
            | Self::ListProcesses { .. }
            | Self::TerminateProcess { .. }
            | Self::QuerySystemInfo { .. }
            | Self::OpenUrl { .. } => {}
        }
        paths
    }
}

/// Typed value carried in an `ActionParameter`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ParameterValue {
    String(String),
    Integer(i64),
    Unsigned(u64),
    Boolean(bool),
    SortField(SortFieldKind),
    SortDirection(SortDirectionKind),
    KnownDirectory(KnownDirectory),
}

/// Named, strongly typed parameter attached to an `ActionPlan`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionParameter {
    pub name: String,
    pub value: ParameterValue,
}

/// Structured constraint narrowing an action plan (extension, size, date, limit, scope).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    FileExtension,
    MinSizeBytes,
    MaxSizeBytes,
    DateTimeRange,
    SortOrder,
    ResultLimit,
    DriveScope,
    DirectoryScope,
    Recursive,
}

/// Constraint attached to an `ActionPlan` for transparency and validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionConstraint {
    pub kind: ConstraintKind,
    pub value: String,
    pub description: LocalizedText,
}

/// Explicit missing information item requiring user clarification before execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingInformation {
    pub entity_kind: EntityKind,
    pub prompt: LocalizedText,
}

/// Single atomic step within a validated `ActionPlan`, with explicit step dependencies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionStep {
    pub step_id: StepId,
    pub order: u32,
    #[serde(default)]
    pub depends_on: Vec<StepId>,
    pub action: TypedAction,
    pub risk: ActionRisk,
    pub reversible: bool,
    pub preview_description: LocalizedText,
}

/// Structured, versioned, explainable action plan awaiting security evaluation and authorization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionPlan {
    pub schema_version: String,
    pub plan_id: PlanId,
    pub request_id: RequestId,
    #[serde(default = "default_plan_language")]
    pub detected_language: LanguageCode,
    #[serde(default = "default_plan_status")]
    pub status: PlanStatus,
    pub intent: Intent,
    pub confidence: IntentConfidence,
    #[serde(default)]
    pub target_entities: Vec<ExtractedEntity>,
    #[serde(default)]
    pub parameters: Vec<ActionParameter>,
    #[serde(default)]
    pub constraints: Vec<ActionConstraint>,
    pub steps: Vec<ActionStep>,
    pub overall_risk: ActionRisk,
    #[serde(default)]
    pub missing_information: Vec<MissingInformation>,
    pub requires_clarification: bool,
    pub clarification_prompt_key: Option<String>,
    pub human_summary: LocalizedText,
    pub created_at: DateTime<Utc>,
}

const fn default_plan_language() -> LanguageCode {
    LanguageCode::Unknown
}

const fn default_plan_status() -> PlanStatus {
    PlanStatus::Interpreted
}

impl ActionPlan {
    /// Computes the maximum risk across all steps, defaulting to `ReadOnly` for empty plans.
    #[must_use]
    pub fn compute_overall_risk(steps: &[ActionStep]) -> ActionRisk {
        steps
            .iter()
            .map(|s| s.risk.max(s.action.baseline_risk()))
            .max()
            .unwrap_or(ActionRisk::ReadOnly)
    }

    /// Returns true if any step in the plan is destructive.
    #[must_use]
    pub fn contains_destructive_step(&self) -> bool {
        self.steps.iter().any(|s| s.action.is_destructive())
    }
}

/// Severity of an action-plan validation finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    Error,
    Warning,
}

/// Single contract/semantic validation finding on an `ActionPlan`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub code: String,
    pub severity: ValidationSeverity,
    pub message: String,
}

/// Result of full schema + semantic + dependency validation of an `ActionPlan`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionPlanValidation {
    pub is_valid: bool,
    pub schema_valid: bool,
    pub semantic_valid: bool,
    pub dependencies_valid: bool,
    pub issues: Vec<ValidationIssue>,
}

/// Computes a deterministic SHA-256 hex digest over the canonical JSON serialization
/// of an `ActionPlan`, binding authorization decisions to the exact approved plan.
pub fn compute_plan_digest(plan: &ActionPlan) -> Result<PlanDigest, DomainError> {
    let bytes = serde_json::to_vec(plan)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hex_digest = hex::encode(hasher.finalize());
    PlanDigest::from_hex(hex_digest)
}

/// Security authorization decision for an `ActionPlan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorizationDecision {
    AutoPermitted,
    ExplicitlyConfirmed,
    ConfirmationRequired,
    ClarificationRequired,
    Denied,
    BlockedByPolicy,
}

impl AuthorizationDecision {
    #[must_use]
    pub const fn permits_execution(self) -> bool {
        matches!(self, Self::AutoPermitted | Self::ExplicitlyConfirmed)
    }
}

/// Entity that issued an authorization record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorizationActor {
    PolicyEngine,
    InteractiveUser,
}

/// Auditable authorization artifact linking a security decision to a specific `ActionPlan` digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionAuthorization {
    pub authorization_id: Uuid,
    pub plan_id: PlanId,
    pub plan_digest: PlanDigest,
    pub decision: AuthorizationDecision,
    pub risk_at_evaluation: ActionRisk,
    pub granted_by: AuthorizationActor,
    pub granted_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub reason: String,
}

/// Outcome of executing an authorized plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Succeeded,
    PartiallySucceeded,
    DryRunPreview,
    Aborted,
    Failed,
}

/// Formal execution lifecycle state machine (Stage 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionState {
    Created,
    Validating,
    Validated,
    RequiresClarification,
    AwaitingApproval,
    Rejected,
    Authorized,
    Running,
    Completed,
    PartiallyCompleted,
    Failed,
    Cancelled,
    Expired,
    DryRunCompleted,
}

impl ExecutionState {
    /// Strict transition matrix preventing illegal jumps (e.g. AwaitingApproval -> Running,
    /// Rejected -> Running, Expired -> Authorized, Failed -> Completed).
    #[must_use]
    pub const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Created, Self::Validating | Self::Cancelled)
                | (
                    Self::Validating,
                    Self::Validated
                        | Self::RequiresClarification
                        | Self::Rejected
                        | Self::Failed
                        | Self::Cancelled
                )
                | (
                    Self::Validated,
                    Self::AwaitingApproval
                        | Self::Authorized
                        | Self::Rejected
                        | Self::DryRunCompleted
                        | Self::Cancelled
                )
                | (
                    Self::AwaitingApproval,
                    Self::Authorized | Self::Rejected | Self::Expired | Self::Cancelled
                )
                | (
                    Self::Authorized,
                    Self::Running | Self::Expired | Self::Cancelled | Self::DryRunCompleted
                )
                | (
                    Self::Running,
                    Self::Completed | Self::PartiallyCompleted | Self::Failed | Self::Cancelled
                )
        )
    }

    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::RequiresClarification
                | Self::Rejected
                | Self::Completed
                | Self::PartiallyCompleted
                | Self::Failed
                | Self::Cancelled
                | Self::Expired
                | Self::DryRunCompleted
        )
    }
}

/// Stateful transition guard recording every observed execution transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionStateMachine {
    current: ExecutionState,
    history: Vec<ExecutionState>,
}

impl Default for ExecutionStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl ExecutionStateMachine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            current: ExecutionState::Created,
            history: vec![ExecutionState::Created],
        }
    }

    #[must_use]
    pub const fn state(&self) -> ExecutionState {
        self.current
    }

    #[must_use]
    pub fn history(&self) -> &[ExecutionState] {
        &self.history
    }

    pub fn transition_to(
        &mut self,
        next: ExecutionState,
    ) -> Result<(), crate::error::ExecutionError> {
        if !self.current.can_transition_to(next) {
            return Err(crate::error::ExecutionError::InvalidStateTransition {
                from: self.current,
                to: next,
            });
        }
        self.current = next;
        self.history.push(next);
        Ok(())
    }
}

/// Typed search result entry produced by bounded `SearchFiles`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSearchEntry {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub is_dir: bool,
    pub modified_epoch_secs: Option<u64>,
}

/// Typed read-only file metadata report (never reads file contents).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMetadataReport {
    pub path: String,
    pub is_file: bool,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size_bytes: u64,
    pub readonly: bool,
    pub modified_epoch_secs: Option<u64>,
}

/// Typed read-only process entry (excludes environment variables and secret command lines).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub status: String,
    pub memory_bytes: u64,
}

/// Typed disk capacity summary entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemDiskInfo {
    pub name: String,
    pub mount_point: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

/// Bounded read-only system information report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemInfoReport {
    pub os_name: String,
    pub os_version: String,
    pub arch: String,
    pub hostname: String,
    pub total_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub disks: Vec<SystemDiskInfo>,
    pub current_directory: Option<String>,
}

/// Discovered local package manager metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageManagerInfo {
    pub id: String,
    pub name: String,
    pub executable_path: Option<String>,
    pub version: Option<String>,
    pub platform: TargetPlatform,
    pub supported_operations: Vec<String>,
    pub available: bool,
    pub requires_network: bool,
    pub notes: String,
}

/// Per-step dry-run preview item built from trusted registry metadata and validated parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunStepPreview {
    pub step_id: StepId,
    pub order: u32,
    pub action_id: String,
    pub trusted_description: LocalizedText,
    pub resolved_targets: Vec<String>,
    pub risk: ActionRisk,
    pub confirmation_required: bool,
    pub requires_network: bool,
    pub requires_privileges: bool,
    pub supported_on_host: bool,
    pub expected_side_effects: LocalizedText,
}

/// Complete dry-run preview returned before any OS modification occurs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunPreviewReport {
    pub plan_id: PlanId,
    pub plan_digest: PlanDigest,
    pub overall_risk: ActionRisk,
    pub policy_decision: AuthorizationDecision,
    pub requires_confirmation: bool,
    pub requires_network: bool,
    pub requires_privileges: bool,
    pub steps: Vec<DryRunStepPreview>,
    pub unsupported_reasons: Vec<String>,
}

/// Structured audit event category persisted during execution lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditEventKind {
    PlanReceived,
    ValidationSucceeded,
    ValidationFailed,
    SecurityEvaluated,
    ApprovalRequested,
    ApprovalGranted,
    ApprovalDenied,
    ExecutionStarted,
    StepCompleted,
    StepFailed,
    ExecutionCompleted,
    ExecutionPartiallyCompleted,
    ExecutionCancelled,
    ExecutionTimedOut,
    PermissionDenied,
    UnsupportedOperation,
    ReplayBlocked,
    DryRunPreviewed,
}

/// Fine-grained structured audit event record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub event_id: Uuid,
    pub execution_id: Uuid,
    pub plan_id: PlanId,
    pub plan_digest: Option<PlanDigest>,
    pub action_id: Option<String>,
    pub step_id: Option<StepId>,
    pub kind: AuditEventKind,
    pub timestamp: DateTime<Utc>,
    pub platform: TargetPlatform,
    pub policy_decision: Option<AuthorizationDecision>,
    pub risk: Option<ActionRisk>,
    pub outcome_summary: String,
    pub error_category: Option<String>,
}

/// Outcome of an individual step during execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepExecutionResult {
    pub step_id: StepId,
    pub order: u32,
    pub succeeded: bool,
    pub summary: String,
    pub error_message: Option<String>,
}

/// Full execution result returned by `command-executor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionResult {
    pub execution_id: Uuid,
    pub plan_id: PlanId,
    pub authorization_id: Uuid,
    pub status: ExecutionStatus,
    pub step_results: Vec<StepExecutionResult>,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub duration_ms: u64,
}

/// Immutable audit log entry persisted locally for every evaluated or executed request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub record_id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub request_id: RequestId,
    pub detected_language: LanguageCode,
    /// Sensitive patterns redacted before persistence; original user request is never mutated in memory.
    pub request_redacted: String,
    pub intent_id: Option<IntentId>,
    pub intelligence_layer: Option<IntelligenceLayer>,
    pub plan_id: Option<PlanId>,
    pub plan_digest: Option<PlanDigest>,
    pub overall_risk: Option<ActionRisk>,
    pub authorization_decision: AuthorizationDecision,
    pub execution_status: Option<ExecutionStatus>,
    pub error_code: Option<String>,
    pub platform: TargetPlatform,
}
