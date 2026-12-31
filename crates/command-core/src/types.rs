//! Fundamental value types, language representations, tokens, and request models.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

use crate::error::DomainError;

/// Strongly typed identifier for an incoming user request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub Uuid);

impl RequestId {
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for RequestId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Strongly typed identifier for a generated `ActionPlan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlanId(pub Uuid);

impl PlanId {
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for PlanId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for PlanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Strongly typed identifier for an `ActionStep` within a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepId(pub Uuid);

impl StepId {
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for StepId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for StepId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Canonical dotted intent identifier (e.g. `file.search`, `app.open`, `system.info`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IntentId(String);

impl IntentId {
    /// Creates a validated intent identifier containing only ASCII lowercase letters,
    /// digits, dots, and underscores.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let raw = value.into();
        if raw.is_empty()
            || !raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
        {
            return Err(DomainError::InvalidIntentId(raw));
        }
        Ok(Self(raw))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for IntentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Validated confidence value strictly bounded in `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct ConfidenceScore(f32);

impl ConfidenceScore {
    pub fn new(value: f32) -> Result<Self, DomainError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(DomainError::InvalidConfidenceScore(value));
        }
        Ok(Self(value))
    }

    #[must_use]
    pub fn clamped(value: f32) -> Self {
        let safe = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self(safe)
    }

    #[must_use]
    pub const fn value(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for ConfidenceScore {
    type Error = DomainError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ConfidenceScore> for f32 {
    fn from(score: ConfidenceScore) -> Self {
        score.0
    }
}

/// SHA-256 hex digest binding an authorization decision to an immutable `ActionPlan`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PlanDigest(String);

impl PlanDigest {
    pub fn from_hex(digest: impl Into<String>) -> Result<Self, DomainError> {
        let s = digest.into();
        if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(DomainError::InvalidPlanDigest(s));
        }
        Ok(Self(s.to_ascii_lowercase()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for PlanDigest {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_hex(value)
    }
}

impl From<PlanDigest> for String {
    fn from(digest: PlanDigest) -> Self {
        digest.0
    }
}

impl fmt::Display for PlanDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Supported primary language classifications for FARMAN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageCode {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "fa")]
    Persian,
    Mixed,
    Unknown,
}

impl LanguageCode {
    #[must_use]
    pub const fn default_direction(self) -> TextDirection {
        match self {
            Self::Persian => TextDirection::Rtl,
            Self::English => TextDirection::Ltr,
            Self::Mixed | Self::Unknown => TextDirection::Auto,
        }
    }

    #[must_use]
    pub const fn bcp47(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Persian => "fa",
            Self::Mixed => "mul",
            Self::Unknown => "und",
        }
    }
}

/// Script composition detected in a request string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptProfile {
    Latin,
    ArabicPersian,
    Mixed,
    Other,
}

/// Visual layout direction for GUI and terminal presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDirection {
    Ltr,
    Rtl,
    Auto,
}

/// Bilingual localized message payload carried on previews, errors, and confirmations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedText {
    pub en: String,
    pub fa: String,
}

impl LocalizedText {
    #[must_use]
    pub fn new(en: impl Into<String>, fa: impl Into<String>) -> Self {
        Self {
            en: en.into(),
            fa: fa.into(),
        }
    }

    #[must_use]
    pub fn for_language(&self, lang: LanguageCode) -> &str {
        match lang {
            LanguageCode::Persian => &self.fa,
            LanguageCode::English | LanguageCode::Mixed | LanguageCode::Unknown => &self.en,
        }
    }
}

/// Entry surface that originated a `UserRequest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestSource {
    Cli,
    DesktopGui,
    TestHarness,
}

/// First-class target operating systems supported by FARMAN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetPlatform {
    Windows,
    Linux,
    MacOs,
    Other,
}

/// Immutable incoming natural-language request submitted by a user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserRequest {
    pub request_id: RequestId,
    /// Original user text, preserved verbatim without semantic alteration.
    pub raw_text: String,
    pub locale_hint: Option<LanguageCode>,
    pub source: RequestSource,
    pub submitted_at: DateTime<Utc>,
    pub working_directory: Option<String>,
}

impl UserRequest {
    pub fn new(
        raw_text: impl Into<String>,
        source: RequestSource,
        locale_hint: Option<LanguageCode>,
        working_directory: Option<String>,
    ) -> Result<Self, DomainError> {
        let raw_text = raw_text.into();
        if raw_text.trim().is_empty() {
            return Err(DomainError::EmptyRequest);
        }
        Ok(Self {
            request_id: RequestId::new(),
            raw_text,
            locale_hint,
            source,
            submitted_at: Utc::now(),
            working_directory,
        })
    }
}

/// Language and script detection summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectedLanguage {
    pub primary: LanguageCode,
    pub script_profile: ScriptProfile,
    pub confidence: ConfidenceScore,
    pub contains_persian: bool,
    pub contains_latin: bool,
    pub direction: TextDirection,
}

/// Detailed language detection result with calibrated evidence and dominant grammar hint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LanguageDetectionResult {
    pub detected: DetectedLanguage,
    /// Dominant natural-language grammar (Persian or English) after discounting literal paths/acronyms.
    pub dominant_language: LanguageCode,
    pub persian_char_count: usize,
    pub latin_char_count: usize,
    pub non_literal_latin_char_count: usize,
    pub technical_literals_discounted: usize,
    pub evidence: Vec<String>,
}

/// Category of a literal span protected from destructive normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtectedLiteralKind {
    QuotedText,
    FilePath,
    Url,
    FileName,
    DriveSpec,
}

/// Span in `original_text` whose exact characters must not be rewritten by normalization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtectedLiteral {
    pub kind: ProtectedLiteralKind,
    pub span: TextSpan,
    pub value: String,
}

/// Category of a bilingual token emitted by `command-nlp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    PersianWord,
    EnglishWord,
    Number,
    FilePath,
    FileName,
    FileExtension,
    DriveLetter,
    Url,
    QuotedText,
    Punctuation,
    MixedTerm,
}

/// Typed token preserving both raw literal slice and normalized matching text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub kind: TokenKind,
    pub raw: String,
    pub normalized: String,
    pub span: TextSpan,
}

/// Auditable record of non-destructive normalization steps applied to a copy of the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NormalizationStep {
    UnicodeNfc,
    ArabicToPersianCharacters,
    DiacriticsRemoved,
    PersianDigitsToAscii,
    ArabicIndicDigitsToAscii,
    PunctuationNormalized,
    WhitespaceCollapsed,
    ZwnjNormalized,
    LiteralsPreserved,
}

/// Byte span within a UTF-8 string (always aligned on char boundaries).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextSpan {
    pub start_byte: usize,
    pub end_byte: usize,
}

/// Request after language detection, literal protection, and non-destructive normalization.
///
/// The `original_text` field MUST always match `UserRequest.raw_text` verbatim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedRequest {
    pub request_id: RequestId,
    pub original_text: String,
    pub normalized_text: String,
    pub detected_language: DetectedLanguage,
    pub tokens: Vec<String>,
    #[serde(default)]
    pub rich_tokens: Vec<Token>,
    #[serde(default)]
    pub protected_literals: Vec<ProtectedLiteral>,
    pub transformations_applied: Vec<NormalizationStep>,
}
