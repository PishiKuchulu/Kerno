//! Bilingual Persian (`fa`) and English (`en`) localization, literal-preserving
//! Unicode/Persian normalization, and calibrated script/language detection for FARMAN.
//!
//! Invariant: Normalization ALWAYS operates on a new string copy, preserves
//! `original_text` verbatim, and protects literal identifiers (paths, filenames,
//! URLs, quoted strings, drive specs) from destructive transformations.

use command_core::ports::{LanguageDetector, Localizer};
use command_core::{
    ConfidenceScore, DetectedLanguage, LanguageCode, LanguageDetectionResult, NormalizationStep,
    ProtectedLiteral, ProtectedLiteralKind, ScriptProfile, TextDirection, TextSpan,
};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Result of non-destructive Unicode & Persian text normalization with literal protection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedTextResult {
    pub normalized: String,
    pub protected_literals: Vec<ProtectedLiteral>,
    pub steps: Vec<NormalizationStep>,
}

/// Identifies literal spans (quoted strings, URLs, Windows/Unix paths, filenames with
/// extensions, and drive letters like `D:`) that must NOT be rewritten by NLP normalization.
#[must_use]
pub fn extract_protected_literals(input: &str) -> Vec<ProtectedLiteral> {
    let mut literals = Vec::new();
    let bytes = input.as_bytes();
    let len = input.len();
    let mut i = 0;

    while i < len {
        let rest = &input[i..];
        let Some(ch) = rest.chars().next() else {
            break;
        };

        // 1. Quoted text: "...", '...', «...»
        if ch == '"' || ch == '\'' || ch == '«' {
            let closing = if ch == '«' { '»' } else { ch };
            let start = i;
            let after_open = i + ch.len_utf8();
            if let Some(rel_end) = input[after_open..].find(closing) {
                let end = after_open + rel_end + closing.len_utf8();
                literals.push(ProtectedLiteral {
                    kind: ProtectedLiteralKind::QuotedText,
                    span: TextSpan {
                        start_byte: start,
                        end_byte: end,
                    },
                    value: input[start..end].to_owned(),
                });
                i = end;
                continue;
            }
        }

        // 1b. Backtick-delimited literal path or filename (e.g. `D:\Projects\Archive`, `C:\Users\Farzad\report.pdf`)
        // Protected verbatim as a filesystem literal; shell command substitution is blocked earlier by input hygiene.
        if ch == '`' {
            let start = i;
            let after_open = i + 1;
            if let Some(rel_end) = input[after_open..].find('`') {
                let end = after_open + rel_end + 1;
                let inner = input[after_open..after_open + rel_end].trim();
                if let Some(lit_kind) = classify_literal_token(inner) {
                    literals.push(ProtectedLiteral {
                        kind: lit_kind,
                        span: TextSpan {
                            start_byte: start,
                            end_byte: end,
                        },
                        value: input[start..end].to_owned(),
                    });
                    i = end;
                    continue;
                }
            }
        }

        // Skip whitespace
        if ch.is_whitespace() {
            i += ch.len_utf8();
            continue;
        }

        // Inspect next whitespace-delimited token (with space-preserving continuation for
        // unquoted Windows / extended filesystem paths like `C:\Program Files\desktop.ini`
        // or `\\?\C:\Program Files (x86)\Common Files\app.dll` so protected paths are never split).
        let token_start = i;
        let mut token_end = i;
        for c in rest.chars() {
            if c.is_whitespace() {
                break;
            }
            token_end += c.len_utf8();
        }

        if starts_like_unquoted_fs_path(&input[token_start..token_end]) {
            token_end = extend_unquoted_path_across_spaces(input, token_start, token_end);
        }

        let raw_tok = &input[token_start..token_end];
        let trimmed = raw_tok.trim_end_matches(['.', ',', '!', '?', '،', '؛', '؟', ')', ']']);
        let trimmed_end = token_start + trimmed.len();

        if let Some(kind) = classify_literal_token(trimmed) {
            literals.push(ProtectedLiteral {
                kind,
                span: TextSpan {
                    start_byte: token_start,
                    end_byte: trimmed_end,
                },
                value: trimmed.to_owned(),
            });
        }

        // Advance safely past token
        if token_end > i {
            i = token_end;
        } else {
            i += bytes[i..].first().map_or(1, |_| ch.len_utf8());
        }
    }

    literals
}

fn starts_like_unquoted_fs_path(tok: &str) -> bool {
    if tok.starts_with(r"\\?\")
        || tok.starts_with(r"\\.\")
        || tok.starts_with(r"\\")
        || tok.starts_with("./")
        || tok.starts_with("../")
        || tok.starts_with("~/")
    {
        return true;
    }
    let chars: Vec<char> = tok.chars().collect();
    chars.len() >= 3
        && chars[0].is_ascii_alphabetic()
        && chars[1] == ':'
        && (chars[2] == '\\' || chars[2] == '/')
}

/// Extends an unquoted Windows/extended path across single ASCII spaces when subsequent
/// segments clearly belong to the same filesystem path (e.g. `C:\Program Files\desktop.ini`,
/// `C:\Program Files (x86)\Common Files\x.dll`, `C:\System Volume Information\log.txt`),
/// stopping cleanly at natural-language prepositions or Persian words.
fn extend_unquoted_path_across_spaces(input: &str, start: usize, mut end: usize) -> usize {
    loop {
        if end >= input.len() {
            break;
        }
        // Only bridge single horizontal spaces (NEVER bridge newlines!)
        if input.as_bytes()[end] != b' ' {
            break;
        }
        let next_start = end + 1;
        if next_start >= input.len() {
            break;
        }
        let mut next_end = next_start;
        for c in input[next_start..].chars() {
            if c.is_whitespace() {
                break;
            }
            next_end += c.len_utf8();
        }
        if next_end == next_start {
            break;
        }

        let current_lower = input[start..end].to_ascii_lowercase();
        let next_raw = &input[next_start..next_end];
        let next_clean = next_raw.trim_end_matches(['.', ',', '!', '?', '،', '؛', '؟']);
        let next_lower = next_clean.to_ascii_lowercase();

        // Never swallow a second independent absolute path or a prose stop word
        if starts_like_unquoted_fs_path(next_clean) {
            break;
        }
        let is_prose_stop = matches!(
            next_lower.as_str(),
            "to" | "into"
                | "from"
                | "in"
                | "on"
                | "at"
                | "and"
                | "or"
                | "but"
                | "with"
                | "for"
                | "by"
                | "را"
                | "رو"
                | "به"
                | "در"
                | "از"
                | "و"
                | "یا"
                | "ولی"
                | "حذف"
                | "پاک"
                | "کپی"
                | "منتقل"
                | "نمایش"
                | "نشان"
                | "نشون"
        );
        if is_prose_stop {
            break;
        }

        let continues_with_sep = next_clean.contains('\\') || next_clean.contains('/');
        let is_known_space_segment = next_lower.starts_with("(x86)")
            || (current_lower.ends_with("program") && next_lower == "files")
            || (current_lower.ends_with("common") && next_lower == "files")
            || (current_lower.ends_with("system") && next_lower == "volume")
            || (current_lower.ends_with("volume") && next_lower == "information")
            || (current_lower.ends_with("windows")
                && matches!(
                    next_lower.as_str(),
                    "defender" | "nt" | "security" | "mail" | "apps"
                ));

        if continues_with_sep || is_known_space_segment {
            end = next_end;
        } else {
            break;
        }
    }
    end
}

fn classify_literal_token(tok: &str) -> Option<ProtectedLiteralKind> {
    if tok.is_empty() {
        return None;
    }
    let lower = tok.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(ProtectedLiteralKind::Url);
    }

    // Windows drive path (e.g. C:\Users\..., D:\, D:)
    let chars: Vec<char> = tok.chars().collect();
    if chars.len() >= 2 && chars[0].is_ascii_alphabetic() && chars[1] == ':' {
        if chars.len() == 2 || (chars.len() == 3 && (chars[2] == '\\' || chars[2] == '/')) {
            return Some(ProtectedLiteralKind::DriveSpec);
        }
        if chars[2] == '\\' || chars[2] == '/' {
            return Some(ProtectedLiteralKind::FilePath);
        }
    }

    // Relative / Unix / home paths
    if tok.starts_with("./")
        || tok.starts_with("../")
        || tok.starts_with("~/")
        || tok.starts_with('/')
        || tok.contains('\\')
        || (tok.contains('/') && tok.len() > 2)
    {
        return Some(ProtectedLiteralKind::FilePath);
    }

    // Literal filename with extension (e.g. report_2026.pdf, archive.tar.gz)
    if let Some((stem, ext)) = tok.rsplit_once('.')
        && !stem.is_empty()
        && !ext.is_empty()
        && ext.len() <= 6
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && stem
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Some(ProtectedLiteralKind::FileName);
    }

    None
}

/// Normalizes a copy of user input for bilingual Persian/English NLP matching while
/// protecting literal spans (quoted strings, paths, filenames, URLs, drive specs):
/// - Applies Unicode NFC normalization to non-literal segments.
/// - Maps Arabic Yeh (`ي`, `ى`) -> Persian Yeh (`ی`) and Arabic Kaf (`ك`) -> Persian Keheh (`ک`).
/// - Strips Arabic diacritics/harakat and tatweel (`ـ`).
/// - Maps Persian (`۰-۹`) and Arabic-Indic (`٠-٩`) numerals to ASCII digits (`0-9`) on non-literal segments.
/// - Normalizes ZWNJ (`\u{200C}`) while preserving intra-word half-spaces (`فایل‌های`, `برنامه‌هایی`).
/// - Normalizes Persian/Arabic punctuation (`،`, `؛`, `؟`) on non-literal segments.
/// - Collapses repeated whitespace outside quoted literals.
#[must_use]
pub fn normalize_bilingual_text(input: &str) -> NormalizedTextResult {
    let protected_literals = extract_protected_literals(input);
    let mut steps = Vec::new();
    if !protected_literals.is_empty() {
        steps.push(NormalizationStep::LiteralsPreserved);
    }

    let mut flags = NormFlags::default();
    let mut assembled = String::with_capacity(input.len());
    let mut cursor = 0;

    for lit in &protected_literals {
        if lit.span.start_byte > cursor {
            let segment = &input[cursor..lit.span.start_byte];
            normalize_segment(segment, &mut assembled, &mut flags);
        }
        // Preserve literal span verbatim (do not rewrite filenames, paths, URLs, or quotes)
        assembled.push_str(&input[lit.span.start_byte..lit.span.end_byte]);
        cursor = lit.span.end_byte;
    }

    if cursor < input.len() {
        normalize_segment(&input[cursor..], &mut assembled, &mut flags);
    }

    // Collapse multiple spaces outside quoted literals cleanly
    let normalized = collapse_whitespace_preserving_quotes(&assembled, &mut flags.whitespace);

    if flags.nfc {
        steps.push(NormalizationStep::UnicodeNfc);
    }
    if flags.arabic_chars {
        steps.push(NormalizationStep::ArabicToPersianCharacters);
    }
    if flags.diacritics {
        steps.push(NormalizationStep::DiacriticsRemoved);
    }
    if flags.persian_digits {
        steps.push(NormalizationStep::PersianDigitsToAscii);
    }
    if flags.arabic_digits {
        steps.push(NormalizationStep::ArabicIndicDigitsToAscii);
    }
    if flags.punctuation {
        steps.push(NormalizationStep::PunctuationNormalized);
    }
    if flags.zwnj {
        steps.push(NormalizationStep::ZwnjNormalized);
    }
    if flags.whitespace {
        steps.push(NormalizationStep::WhitespaceCollapsed);
    }

    NormalizedTextResult {
        normalized,
        protected_literals,
        steps,
    }
}

#[derive(Default)]
struct NormFlags {
    nfc: bool,
    arabic_chars: bool,
    diacritics: bool,
    persian_digits: bool,
    arabic_digits: bool,
    punctuation: bool,
    zwnj: bool,
    whitespace: bool,
}

fn is_arabic_diacritic_or_tatweel(ch: char) -> bool {
    matches!(
        ch as u32,
        0x064B..=0x065F | 0x0670 | 0x0640 | 0x06D6..=0x06ED
    )
}

fn normalize_segment(segment: &str, out: &mut String, flags: &mut NormFlags) {
    let nfc: String = segment.nfc().collect();
    if nfc != segment {
        flags.nfc = true;
    }

    let mut prev_was_zwnj = false;
    let chars: Vec<char> = nfc.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if is_arabic_diacritic_or_tatweel(ch) {
            flags.diacritics = true;
            continue;
        }

        match ch {
            '\u{064A}' | '\u{0649}' => {
                flags.arabic_chars = true;
                prev_was_zwnj = false;
                out.push('\u{06CC}'); // Persian Yeh ی
            }
            '\u{0643}' => {
                flags.arabic_chars = true;
                prev_was_zwnj = false;
                out.push('\u{06A9}'); // Persian Keheh ک
            }
            '\u{06F0}'..='\u{06F9}' => {
                flags.persian_digits = true;
                prev_was_zwnj = false;
                let ascii = char::from_u32(u32::from('0') + (ch as u32 - 0x06F0)).unwrap_or(ch);
                out.push(ascii);
            }
            '\u{0660}'..='\u{0669}' => {
                flags.arabic_digits = true;
                prev_was_zwnj = false;
                let ascii = char::from_u32(u32::from('0') + (ch as u32 - 0x0660)).unwrap_or(ch);
                out.push(ascii);
            }
            '\u{060C}' => {
                flags.punctuation = true;
                prev_was_zwnj = false;
                out.push(',');
            }
            '\u{061B}' => {
                flags.punctuation = true;
                prev_was_zwnj = false;
                out.push(';');
            }
            '\u{061F}' => {
                flags.punctuation = true;
                prev_was_zwnj = false;
                out.push('?');
            }
            '\u{200C}' => {
                // Drop ZWNJ adjacent to whitespace or duplicated ZWNJ; keep intra-word ZWNJ
                let prev_ws = idx == 0 || chars[idx - 1].is_whitespace();
                let next_ws = idx + 1 >= chars.len() || chars[idx + 1].is_whitespace();
                if prev_was_zwnj || prev_ws || next_ws {
                    flags.zwnj = true;
                    continue;
                }
                prev_was_zwnj = true;
                out.push('\u{200C}');
            }
            '\u{200E}' | '\u{200F}' | '\u{00A0}' => {
                // Convert NBSP / directional marks in non-literal prose to normal space
                flags.whitespace = true;
                prev_was_zwnj = false;
                out.push(' ');
            }
            other => {
                prev_was_zwnj = false;
                out.push(other);
            }
        }
    }
}

fn collapse_whitespace_preserving_quotes(input: &str, changed: &mut bool) -> String {
    let mut result = String::with_capacity(input.len());
    let mut in_quote: Option<char> = None;
    let mut pending_space = false;

    for ch in input.chars() {
        if let Some(q) = in_quote {
            result.push(ch);
            if ch == q {
                in_quote = None;
            }
            continue;
        }

        if ch == '"' || ch == '\'' || ch == '«' || ch == '`' {
            if pending_space && !result.is_empty() {
                result.push(' ');
                pending_space = false;
            }
            in_quote = Some(if ch == '«' { '»' } else { ch });
            result.push(ch);
            continue;
        }

        if ch.is_whitespace() {
            if ch != ' ' {
                *changed = true;
            }
            if pending_space || result.is_empty() {
                *changed = true;
            }
            pending_space = true;
        } else {
            if pending_space && !result.is_empty() {
                result.push(' ');
            }
            pending_space = false;
            result.push(ch);
        }
    }

    if pending_space {
        *changed = true;
    }

    result
}

/// Calibrated deterministic script-based language detector for Persian, English, and mixed text.
#[derive(Debug, Default, Clone)]
pub struct ScriptLanguageDetector;

impl ScriptLanguageDetector {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    #[must_use]
    fn is_persian_arabic_letter(ch: char) -> bool {
        matches!(
            ch as u32,
            0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        ) && !matches!(
            ch as u32,
            0x06F0..=0x06F9 | 0x0660..=0x0669 | 0x060C | 0x061B | 0x061F
        )
    }
}

impl LanguageDetector for ScriptLanguageDetector {
    fn detect(&self, text: &str, locale_hint: Option<LanguageCode>) -> DetectedLanguage {
        self.detect_detailed(text, locale_hint).detected
    }

    fn detect_detailed(
        &self,
        text: &str,
        locale_hint: Option<LanguageCode>,
    ) -> LanguageDetectionResult {
        let literals = extract_protected_literals(text);
        let mut persian_chars: usize = 0;
        let mut latin_chars: usize = 0;
        let mut non_literal_latin_chars: usize = 0;
        let mut non_supported_script_chars: usize = 0;
        let mut evidence = Vec::new();

        for (byte_idx, ch) in text.char_indices() {
            let inside_literal = literals
                .iter()
                .any(|l| byte_idx >= l.span.start_byte && byte_idx < l.span.end_byte);

            if Self::is_persian_arabic_letter(ch) {
                persian_chars += 1;
            } else if ch.is_ascii_alphabetic() {
                latin_chars += 1;
                if !inside_literal {
                    non_literal_latin_chars += 1;
                }
            } else if ch.is_alphabetic() {
                non_supported_script_chars += 1;
            }
        }

        let total_supported = persian_chars + latin_chars;
        let contains_persian = persian_chars > 0;
        let contains_latin = latin_chars > 0;

        let (primary, dominant_language, script_profile, raw_conf, direction) = match (
            contains_persian,
            contains_latin,
        ) {
            (true, false) => {
                evidence.push(format!("persian_letters={persian_chars}, latin_letters=0"));
                let conf = if persian_chars >= 4 { 0.98 } else { 0.88 };
                (
                    LanguageCode::Persian,
                    LanguageCode::Persian,
                    ScriptProfile::ArabicPersian,
                    conf,
                    TextDirection::Rtl,
                )
            }
            (false, true) => {
                evidence.push(format!("latin_letters={latin_chars}, persian_letters=0"));
                let conf = if latin_chars >= 4 { 0.98 } else { 0.85 };
                (
                    LanguageCode::English,
                    LanguageCode::English,
                    ScriptProfile::Latin,
                    conf,
                    TextDirection::Ltr,
                )
            }
            (true, true) => {
                let fa_ratio = (persian_chars as f32) / (total_supported.max(1) as f32);
                let dominant = if persian_chars >= non_literal_latin_chars {
                    LanguageCode::Persian
                } else {
                    LanguageCode::English
                };
                let dir = if fa_ratio >= 0.40 {
                    TextDirection::Rtl
                } else {
                    TextDirection::Ltr
                };
                evidence.push(format!(
                        "mixed_script: persian={persian_chars}, latin={latin_chars}, non_literal_latin={non_literal_latin_chars}, dominant={dominant:?}"
                    ));
                (
                    LanguageCode::Mixed,
                    dominant,
                    ScriptProfile::Mixed,
                    0.92,
                    dir,
                )
            }
            (false, false) => {
                if non_supported_script_chars > 0 {
                    evidence.push(format!(
                        "unsupported_non_fa_en_script_chars={non_supported_script_chars}"
                    ));
                    (
                        LanguageCode::Unknown,
                        LanguageCode::Unknown,
                        ScriptProfile::Other,
                        0.25,
                        TextDirection::Auto,
                    )
                } else {
                    let primary = locale_hint.unwrap_or(LanguageCode::Unknown);
                    evidence.push("no_alphabetic_script_characters_detected".to_owned());
                    (
                        primary,
                        primary,
                        ScriptProfile::Other,
                        0.50,
                        primary.default_direction(),
                    )
                }
            }
        };

        let confidence = ConfidenceScore::clamped(raw_conf);

        LanguageDetectionResult {
            detected: DetectedLanguage {
                primary,
                script_profile,
                confidence,
                contains_persian,
                contains_latin,
                direction,
            },
            dominant_language,
            persian_char_count: persian_chars,
            latin_char_count: latin_chars,
            non_literal_latin_char_count: non_literal_latin_chars,
            technical_literals_discounted: literals.len(),
            evidence,
        }
    }
}

/// Offline bilingual message catalog for CLI and Desktop UI text.
#[derive(Debug, Clone)]
pub struct BilingualCatalog {
    en: BTreeMap<String, String>,
    fa: BTreeMap<String, String>,
}

impl Default for BilingualCatalog {
    fn default() -> Self {
        Self::built_in()
    }
}

impl BilingualCatalog {
    /// Creates the built-in FARMAN English and Persian catalog.
    #[must_use]
    pub fn built_in() -> Self {
        let mut en = BTreeMap::new();
        let mut fa = BTreeMap::new();

        let entries = [
            (
                "app.ready",
                "FARMAN intelligence engine ready (offline-first).",
                "موتور هوشمندی فرمان (FARMAN) آماده است (کاملاً آفلاین).",
            ),
            (
                "plan.clarification_required",
                "This request is ambiguous or missing required details and needs clarification before planning.",
                "درخواست شما مبهم است یا اطلاعات ضروری آن کامل نیست و پیش از برنامه‌ریزی نیاز به شفاف‌سازی دارد.",
            ),
            (
                "plan.unsupported",
                "This request is outside FARMAN's supported action catalog.",
                "این درخواست خارج از فهرست عملیات‌های پشتیبانی‌شده فرمان است.",
            ),
            (
                "security.confirmation_required",
                "Explicit user confirmation is required before executing this action.",
                "پیش از اجرای این عملیات، تأیید صریح کاربر الزامی است.",
            ),
            (
                "security.blocked_by_policy",
                "This action was blocked by FARMAN security policy.",
                "این عملیات توسط سیاست امنیتی فرمان مسدود شد.",
            ),
            (
                "model.not_installed",
                "No verified local GGUF model is installed yet. Running in deterministic offline mode.",
                "هیچ مدل محلی GGUF تأییدشده‌ای نصب نشده است. سیستم در حالت قطعی آفلاین کار می‌کند.",
            ),
        ];

        for (key, en_val, fa_val) in entries {
            en.insert(key.to_owned(), en_val.to_owned());
            fa.insert(key.to_owned(), fa_val.to_owned());
        }

        Self { en, fa }
    }

    /// Loads locale entries from JSON maps (key -> string).
    pub fn from_json_str(en_json: &str, fa_json: &str) -> Result<Self, serde_json::Error> {
        let en: BTreeMap<String, String> = serde_json::from_str(en_json)?;
        let fa: BTreeMap<String, String> = serde_json::from_str(fa_json)?;
        Ok(Self { en, fa })
    }
}

impl Localizer for BilingualCatalog {
    fn translate(&self, key: &str, lang: LanguageCode) -> String {
        match lang {
            LanguageCode::Persian => self
                .fa
                .get(key)
                .or_else(|| self.en.get(key))
                .cloned()
                .unwrap_or_else(|| key.to_owned()),
            LanguageCode::English | LanguageCode::Mixed | LanguageCode::Unknown => {
                self.en.get(key).cloned().unwrap_or_else(|| key.to_owned())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_arabic_chars_diacritics_and_numerals_without_mutating_source() {
        let original = "ليست فايل\u{200C}هاي پوشه ۱۲۳ و كِتابِ ٤٥، آیا؟";
        let result = normalize_bilingual_text(original);

        assert_eq!(original, "ليست فايل\u{200C}هاي پوشه ۱۲۳ و كِتابِ ٤٥، آیا؟");
        assert_eq!(
            result.normalized,
            "لیست فایل\u{200C}های پوشه 123 و کتاب 45, آیا?"
        );
        assert!(
            result
                .steps
                .contains(&NormalizationStep::ArabicToPersianCharacters)
        );
        assert!(result.steps.contains(&NormalizationStep::DiacriticsRemoved));
        assert!(
            result
                .steps
                .contains(&NormalizationStep::PersianDigitsToAscii)
        );
        assert!(
            result
                .steps
                .contains(&NormalizationStep::ArabicIndicDigitsToAscii)
        );
        assert!(
            result
                .steps
                .contains(&NormalizationStep::PunctuationNormalized)
        );
    }

    #[test]
    fn protects_paths_filenames_urls_and_quoted_text_during_normalization() {
        let input = r#"فايل "گزارش ۱۲۳.pdf" در مسیر D:\My Folder\كـتاب.txt و https://example.com/a?b=1 را پیدا کن"#;
        let result = normalize_bilingual_text(input);

        assert!(result.normalized.contains("\"گزارش ۱۲۳.pdf\""));
        assert!(result.normalized.contains("https://example.com/a?b=1"));
        assert!(result.normalized.starts_with("فایل "));
        assert!(result.steps.contains(&NormalizationStep::LiteralsPreserved));
    }

    #[test]
    fn detects_persian_english_mixed_and_unsupported_scripts_with_evidence() {
        let detector = ScriptLanguageDetector::new();

        let fa = detector.detect_detailed("فایل‌های پوشه اسناد را نشان بده", None);
        assert_eq!(fa.detected.primary, LanguageCode::Persian);
        assert_eq!(fa.detected.direction, TextDirection::Rtl);

        let en = detector.detect_detailed("list files in Documents", None);
        assert_eq!(en.detected.primary, LanguageCode::English);
        assert_eq!(en.detected.direction, TextDirection::Ltr);

        let mixed = detector.detect_detailed("تمام فایل‌های PDF موجود در درایو D را پیدا کن.", None);
        assert_eq!(mixed.detected.primary, LanguageCode::Mixed);
        assert_eq!(mixed.dominant_language, LanguageCode::Persian);
        assert_eq!(mixed.detected.direction, TextDirection::Rtl);

        let unknown = detector.detect_detailed("こんにちは世界", None);
        assert_eq!(unknown.detected.primary, LanguageCode::Unknown);
    }

    #[test]
    fn translates_bilingual_keys() {
        let catalog = BilingualCatalog::built_in();
        let en = catalog.translate("security.blocked_by_policy", LanguageCode::English);
        let fa = catalog.translate("security.blocked_by_policy", LanguageCode::Persian);
        assert!(en.contains("blocked"));
        assert!(fa.contains("مسدود"));
    }
}
