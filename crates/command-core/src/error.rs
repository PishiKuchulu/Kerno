//! Canonical error taxonomies for domain validation, intelligence processing,
//! security policy, authorization, and operating-system execution.

use thiserror::Error;

use crate::action::ExecutionState;
use crate::types::{LanguageCode, PlanId, TargetPlatform};
use uuid::Uuid;

/// Errors arising from invalid domain values or versioned contract violations.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("user request text cannot be empty or whitespace-only")]
    EmptyRequest,

    #[error("invalid intent identifier `{0}`")]
    InvalidIntentId(String),

    #[error("confidence score `{0}` must be finite and within [0.0, 1.0]")]
    InvalidConfidenceScore(f32),

    #[error("invalid plan digest `{0}`: expected 64 hexadecimal characters")]
    InvalidPlanDigest(String),

    #[error(
        "incompatible schema version: expected major compatible with `{expected}`, got `{actual}`"
    )]
    IncompatibleSchemaVersion { expected: String, actual: String },

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Structured error taxonomy for the Stage 2 intelligence and planning pipeline.
#[derive(Debug, Error)]
pub enum IntelligenceError {
    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("unsupported language: {0}")]
    UnsupportedLanguage(String),

    #[error("unknown or unsupported intent: {0}")]
    UnknownIntent(String),

    #[error("interpretation confidence too low ({score:.2} < {threshold:.2})")]
    LowConfidence { score: f32, threshold: f32 },

    #[error("missing required entity `{entity}`: {detail}")]
    MissingEntity { entity: String, detail: String },

    #[error("ambiguous request: {0}")]
    AmbiguousRequest(String),

    #[error("local model unavailable: {0}")]
    ModelUnavailable(String),

    #[error("local model loading failed: {0}")]
    ModelLoadingFailure(String),

    #[error("local inference timed out after {timeout_ms} ms")]
    InferenceTimeout { timeout_ms: u64 },

    #[error("local inference cancelled")]
    InferenceCancelled,

    #[error("invalid untrusted LLM output: {0}")]
    InvalidLlmOutput(String),

    #[error("schema validation failed: {0}")]
    SchemaValidationFailure(String),

    #[error("action planner failure: {0}")]
    PlannerFailure(String),

    #[error("internal intelligence processing failure: {0}")]
    InternalFailure(String),
}

impl IntelligenceError {
    /// Returns a safe, non-sensitive localized explanation suitable for end-user presentation.
    #[must_use]
    pub fn user_message(&self, lang: LanguageCode) -> String {
        match (self, lang) {
            (Self::InvalidInput(_), LanguageCode::Persian) => {
                "ورودی نامعتبر است. لطفاً درخواست خود را به‌صورت واضح وارد کنید.".to_owned()
            }
            (Self::InvalidInput(_), _) => {
                "The input is invalid. Please provide a clear natural-language request.".to_owned()
            }
            (Self::UnsupportedLanguage(_), LanguageCode::Persian) => {
                "زبان ورودی پشتیبانی نمی‌شود. فرمان از فارسی و انگلیسی پشتیبانی می‌کند.".to_owned()
            }
            (Self::UnsupportedLanguage(_), _) => {
                "The input language is not supported. FARMAN supports Persian and English.".to_owned()
            }
            (Self::UnknownIntent(_), LanguageCode::Persian) => {
                "این نوع درخواست در حال حاضر پشتیبانی نمی‌شود.".to_owned()
            }
            (Self::UnknownIntent(_), _) => {
                "This request does not match a supported FARMAN action.".to_owned()
            }
            (Self::LowConfidence { .. }, LanguageCode::Persian) => {
                "اطمینان سیستم برای تشخیص دقیق این درخواست کافی نیست. لطفاً دقیق‌تر توضیح دهید."
                    .to_owned()
            }
            (Self::LowConfidence { .. }, _) => {
                "Confidence is too low to plan safely. Please rephrase with more detail.".to_owned()
            }
            (Self::MissingEntity { .. }, LanguageCode::Persian) => {
                "اطلاعات ضروری برای انجام این درخواست کامل نیست. لطفاً مسیر، نام فایل یا برنامه را مشخص کنید."
                    .to_owned()
            }
            (Self::MissingEntity { .. }, _) => {
                "Required target information is missing. Please specify the path, file, or application."
                    .to_owned()
            }
            (Self::AmbiguousRequest(_), LanguageCode::Persian) => {
                "درخواست شما مبهم است و بیش از یک برداشت ممکن دارد. لطفاً شفاف‌سازی کنید.".to_owned()
            }
            (Self::AmbiguousRequest(_), _) => {
                "Your request is ambiguous. Please clarify which action you intend.".to_owned()
            }
            (Self::ModelUnavailable(_) | Self::ModelLoadingFailure(_), LanguageCode::Persian) => {
                "مدل هوش مصنوعی محلی در دسترس نیست. لطفاً وضعیت مدل محلی را بررسی کنید.".to_owned()
            }
            (Self::ModelUnavailable(_) | Self::ModelLoadingFailure(_), _) => {
                "The local AI model is unavailable. Check local model status or refine your request."
                    .to_owned()
            }
            (Self::InferenceTimeout { .. }, LanguageCode::Persian) => {
                "زمان پردازش مدل محلی به پایان رسید. لطفاً دوباره تلاش کنید یا درخواست را ساده‌تر بنویسید."
                    .to_owned()
            }
            (Self::InferenceTimeout { .. }, _) => {
                "Local model inference timed out. Try again or simplify the request.".to_owned()
            }
            (Self::InferenceCancelled, LanguageCode::Persian) => {
                "پردازش مدل محلی لغو شد.".to_owned()
            }
            (Self::InferenceCancelled, _) => "Local model inference was cancelled.".to_owned(),
            (
                Self::InvalidLlmOutput(_) | Self::SchemaValidationFailure(_),
                LanguageCode::Persian,
            ) => "پاسخ مدل محلی با قرارداد امنیتی سازگار نبود و رد شد.".to_owned(),
            (Self::InvalidLlmOutput(_) | Self::SchemaValidationFailure(_), _) => {
                "The local model produced an invalid proposal that was rejected by validation."
                    .to_owned()
            }
            (Self::PlannerFailure(_), LanguageCode::Persian) => {
                "تولید برنامه عملیاتی برای این درخواست ممکن نبود.".to_owned()
            }
            (Self::PlannerFailure(_), _) => {
                "Unable to construct a valid action plan for this request.".to_owned()
            }
            (Self::InternalFailure(_), LanguageCode::Persian) => {
                "خطای داخلی در موتور هوشمندی رخ داد.".to_owned()
            }
            (Self::InternalFailure(_), _) => {
                "An internal intelligence processing error occurred.".to_owned()
            }
        }
    }
}

/// Specific class of security policy violation detected during evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyViolationKind {
    ForbiddenAction,
    UnregisteredAction,
    IntentActionMismatch,
    RiskDowngradeAttempt,
    PathTraversal,
    ProtectedSystemPath,
    SymlinkBoundaryEscape,
    SpecialFileDisallowed,
    ReservedOsName,
    AlternateDataStream,
    UncPathDisallowed,
    BidiSpoofingControl,
    NullByteInInput,
    ShellMetacharacterInjection,
    OptionInjection,
    DisallowedUrlScheme,
    PrivilegeEscalationAttempt,
    AmbiguousDestructiveIntent,
    UnverifiedPlanDigest,
    ExpiredAuthorization,
    ApprovalReplay,
    MissingExplicitConfirmation,
    InvalidArgument,
}

/// Authoritative error type returned by the execution, security, and platform boundaries.
#[derive(Debug, Error)]
pub enum ExecutionError {
    #[error("action plan {plan_id} is not authorized for execution: {reason}")]
    UnauthorizedPlan { plan_id: PlanId, reason: String },

    #[error(
        "plan digest mismatch for plan {plan_id}: authorization no longer matches plan contents"
    )]
    DigestMismatch { plan_id: PlanId },

    #[error("authorization for plan {plan_id} has expired")]
    AuthorizationExpired { plan_id: PlanId },

    #[error("approval replay rejected: single-use nonce {nonce} was already consumed")]
    ApprovalReplayDetected { nonce: Uuid },

    #[error(
        "operation `{operation}` requires elevated OS privileges and will not auto-escalate: {reason}"
    )]
    ElevationRequired { operation: String, reason: String },

    #[error("unregistered or unknown action `{action_id}` rejected by default")]
    UnregisteredAction { action_id: String },

    #[error("action `{action_id}` is unsupported on platform `{platform:?}`")]
    UnsupportedOnPlatform {
        action_id: String,
        platform: TargetPlatform,
    },

    #[error("security policy violation ({kind:?}): {detail}")]
    PolicyViolation {
        kind: PolicyViolationKind,
        detail: String,
    },

    #[error("destination already exists and silent overwrite is forbidden: `{path}`")]
    DestinationConflict { path: String },

    #[error("special filesystem object rejected (`{kind}`): `{path}`")]
    SpecialFileRejected { path: String, kind: String },

    #[error("symbolic link escape blocked: `{path}` resolves outside boundary to `{resolved}`")]
    SymlinkEscapeBlocked { path: String, resolved: String },

    #[error("invalid execution state transition from `{from:?}` to `{to:?}`")]
    InvalidStateTransition {
        from: ExecutionState,
        to: ExecutionState,
    },

    #[error("conflicting concurrent mutation on resource `{resource}`")]
    ResourceConflict { resource: String },

    #[error("operation `{operation}` timed out after {timeout_ms} ms")]
    Timeout { operation: String, timeout_ms: u64 },

    #[error("invalid action arguments: {0}")]
    InvalidActionArguments(String),

    #[error("operation `{operation}` is not supported on platform `{platform}`")]
    PlatformUnsupported { operation: String, platform: String },

    #[error("platform operation `{operation}` failed: {detail}")]
    PlatformOperationFailed { operation: String, detail: String },

    #[error("audit persistence failed: {0}")]
    AuditPersistenceFailed(String),

    #[error("execution cancelled by user")]
    Cancelled,

    #[error("domain contract error: {0}")]
    Domain(#[from] DomainError),
}
