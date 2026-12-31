//! Deterministic Tier-1 Fast NLP Intent Parser with transparent component confidence,
//! missing-entity checks, and prompt-injection / vague-destructive guards.

use command_core::ports::NlpEngine;
use command_core::{
    CandidateSummary, ClauseAnalysis, ClauseResolution, ConfidenceScore, EntityKind,
    ExtractedEntity, InputHygieneStatus, IntelligenceLayer, Intent, IntentAssessment,
    IntentConfidence, IntentDefinition, IntentFamily, IntentId, IntentMatch, NormalizedRequest,
};
use command_i18n::normalize_bilingual_text;

use crate::clauses::analyze_clauses;
use crate::entities::extract_entities;
use crate::hygiene::{
    detect_prompt_injection, detect_sensitive_credential_request,
    detect_unsupported_sort_criterion, inspect_input_hygiene, is_non_secret_network_status_query,
};
use crate::registry::{IntentRegistry, SynonymRegistry, contains_phrase_boundary};
use crate::tokenizer::tokenize_bilingual;

/// Deterministic Tier-1 Fast NLP parser backed by data-driven bilingual registries.
#[derive(Debug, Clone)]
pub struct FastNlpParser {
    intents: IntentRegistry,
    synonyms: SynonymRegistry,
}

impl Default for FastNlpParser {
    fn default() -> Self {
        Self::new()
    }
}

impl FastNlpParser {
    /// Initializes the parser with the built-in 12-family bilingual registry.
    #[must_use]
    pub fn new() -> Self {
        let intents = IntentRegistry::built_in()
            .unwrap_or_else(|_| unreachable!("built-in intent registry JSON must be valid"));
        let synonyms = SynonymRegistry::built_in()
            .unwrap_or_else(|_| unreachable!("built-in synonym registry JSON must be valid"));
        Self { intents, synonyms }
    }

    #[must_use]
    pub const fn with_registries(intents: IntentRegistry, synonyms: SynonymRegistry) -> Self {
        Self { intents, synonyms }
    }

    #[must_use]
    pub const fn intent_registry(&self) -> &IntentRegistry {
        &self.intents
    }

    #[must_use]
    pub const fn synonym_registry(&self) -> &SynonymRegistry {
        &self.synonyms
    }

    /// Extracts all structured entities using the parser's bilingual synonym registry.
    #[must_use]
    pub fn extract_entities(&self, request: &NormalizedRequest) -> Vec<ExtractedEntity> {
        extract_entities(request, &self.synonyms)
    }

    fn score_definition(
        &self,
        def: &IntentDefinition,
        lower: &str,
        entities: &[ExtractedEntity],
    ) -> Option<(f32, Vec<String>)> {
        if !def.supported {
            return None;
        }

        let mut score: f32 = 0.0;
        let mut matched_phrases = Vec::new();

        // 1. Exact phrase matches carry strong precedence
        for phrase in def
            .exact_phrases_en
            .iter()
            .chain(def.exact_phrases_fa.iter())
        {
            let p_lower = phrase.to_lowercase();
            if contains_phrase_boundary(lower, &p_lower) {
                matched_phrases.push(phrase.clone());
                let bonus = if p_lower.split_whitespace().count() >= 2 {
                    0.78
                } else {
                    0.62
                };
                if bonus > score {
                    score = bonus;
                } else {
                    score += 0.08;
                }
            }
        }

        // 2. Keyword agreement (contextual reinforcement; keyword-only matches stay below
        // the Fast NLP threshold so paraphrased requests escalate to Tier-2 Semantic Engine)
        let mut keyword_hits = 0usize;
        for kw in def.keywords_en.iter().chain(def.keywords_fa.iter()) {
            let kw_lower = kw.to_lowercase();
            if contains_phrase_boundary(lower, &kw_lower) {
                keyword_hits += 1;
            }
        }
        if keyword_hits >= 2 {
            if matched_phrases.is_empty() {
                score = (0.42 + ((keyword_hits.min(3) as f32) * 0.05)).min(0.56);
            } else {
                score = score.max(0.45) + ((keyword_hits.min(4) as f32) * 0.07);
            }
        } else if keyword_hits == 1 && !matched_phrases.is_empty() {
            score += 0.06;
        }

        // 3. Context-aware boosts and conflict disambiguation
        score += contextual_adjustment(def.family, lower, entities);

        let has_explicit_mutating_file_verb = contains_phrase_boundary(lower, "copy")
            || contains_phrase_boundary(lower, "duplicate")
            || contains_phrase_boundary(lower, "clone")
            || contains_phrase_boundary(lower, "move")
            || contains_phrase_boundary(lower, "relocate")
            || contains_phrase_boundary(lower, "transfer")
            || contains_phrase_boundary(lower, "delete")
            || contains_phrase_boundary(lower, "remove")
            || contains_phrase_boundary(lower, "erase")
            || contains_phrase_boundary(lower, "کپی")
            || contains_phrase_boundary(lower, "رونوشت")
            || contains_phrase_boundary(lower, "منتقل")
            || contains_phrase_boundary(lower, "جابجا")
            || contains_phrase_boundary(lower, "جابه‌جا")
            || contains_phrase_boundary(lower, "حذف")
            || contains_phrase_boundary(lower, "پاک");
        let has_structured_search_scope = def.family == IntentFamily::SearchFiles
            && !has_explicit_mutating_file_verb
            && entities
                .iter()
                .any(|e| matches!(e.kind, EntityKind::DirectoryPath | EntityKind::DriveLetter))
            && (entities.iter().any(|e| {
                e.kind == EntityKind::FileExtension
                    || (e.kind == EntityKind::FileSize
                        && matches!(e.typed_value, Some(command_core::EntityValue::ByteSize(_))))
            }) || contains_phrase_boundary(lower, "لیست")
                || contains_phrase_boundary(lower, "list"));
        if matched_phrases.is_empty() && !has_structured_search_scope {
            score = score.min(0.62);
        }

        if score < 0.35 {
            return None;
        }

        Some((score.clamp(0.0, 0.99), matched_phrases))
    }

    fn missing_required_entities(
        def: &IntentDefinition,
        lower: &str,
        entities: &[ExtractedEntity],
    ) -> Vec<EntityKind> {
        let mut missing = Vec::new();

        match def.family {
            IntentFamily::OpenApplication => {
                if !entities
                    .iter()
                    .any(|e| e.kind == EntityKind::ApplicationName)
                {
                    missing.push(EntityKind::ApplicationName);
                }
            }
            IntentFamily::InstallApplication | IntentFamily::UninstallApplication => {
                if !entities.iter().any(|e| {
                    matches!(
                        e.kind,
                        EntityKind::PackageReference | EntityKind::ApplicationName
                    )
                }) {
                    missing.push(EntityKind::PackageReference);
                }
            }
            IntentFamily::GetFileMetadata => {
                if !entities.iter().any(|e| {
                    matches!(
                        e.kind,
                        EntityKind::FilePath | EntityKind::FileName | EntityKind::DirectoryPath
                    )
                }) {
                    missing.push(EntityKind::FilePath);
                }
            }
            IntentFamily::CreateDirectory => {
                let has_concrete_dir = entities.iter().any(|e| {
                    e.kind == EntityKind::DirectoryPath && !e.normalized_value.starts_with("known:")
                });
                if !has_concrete_dir {
                    missing.push(EntityKind::DirectoryPath);
                }
            }
            IntentFamily::DeleteFile => {
                let has_concrete_target = entities.iter().any(|e| {
                    matches!(e.kind, EntityKind::FilePath | EntityKind::FileName)
                        || (e.kind == EntityKind::DirectoryPath
                            && !e.normalized_value.starts_with("known:"))
                });
                if !has_concrete_target || is_vague_destructive_request(lower) {
                    missing.push(EntityKind::FilePath);
                }
            }
            IntentFamily::CopyFile | IntentFamily::MoveFile => {
                let has_source = entities
                    .iter()
                    .any(|e| matches!(e.kind, EntityKind::FilePath | EntityKind::FileName));
                let dir_count = entities
                    .iter()
                    .filter(|e| e.kind == EntityKind::DirectoryPath)
                    .count();
                let path_count = entities
                    .iter()
                    .filter(|e| matches!(e.kind, EntityKind::FilePath | EntityKind::DirectoryPath))
                    .count();
                if !has_source && path_count < 2 {
                    missing.push(EntityKind::FilePath);
                }
                if dir_count == 0 && path_count < 2 {
                    missing.push(EntityKind::DirectoryPath);
                }
            }
            IntentFamily::SortFiles => {
                if !entities.iter().any(|e| e.kind == EntityKind::SortField) {
                    missing.push(EntityKind::SortField);
                }
            }
            IntentFamily::SearchFiles => {
                let has_any_scope_or_filter = entities.iter().any(|e| {
                    matches!(
                        e.kind,
                        EntityKind::DirectoryPath
                            | EntityKind::DriveLetter
                            | EntityKind::FileExtension
                            | EntityKind::FileName
                            | EntityKind::FilePath
                            | EntityKind::SearchPattern
                            | EntityKind::FileSize
                            | EntityKind::DateTimeConstraint
                            | EntityKind::SortField
                    )
                });
                let has_concrete_scope_or_name = entities.iter().any(|e| {
                    matches!(
                        e.kind,
                        EntityKind::DirectoryPath
                            | EntityKind::DriveLetter
                            | EntityKind::FileName
                            | EntityKind::FilePath
                            | EntityKind::SearchPattern
                    )
                });
                let has_universal_quantifier = contains_phrase_boundary(lower, "all")
                    || contains_phrase_boundary(lower, "every")
                    || contains_phrase_boundary(lower, "همه")
                    || contains_phrase_boundary(lower, "تمام");
                let has_deictic_ref = !has_universal_quantifier
                    && (contains_phrase_boundary(lower, "اون فایل")
                        || contains_phrase_boundary(lower, "آن فایل")
                        || contains_phrase_boundary(lower, "این فایل")
                        || contains_phrase_boundary(lower, "همون فایل")
                        || contains_phrase_boundary(lower, "اون پوشه")
                        || contains_phrase_boundary(lower, "این پوشه")
                        || contains_phrase_boundary(lower, "آن پوشه")
                        || contains_phrase_boundary(lower, "اینو")
                        || contains_phrase_boundary(lower, "اونو")
                        || contains_phrase_boundary(lower, "that file")
                        || contains_phrase_boundary(lower, "this file")
                        || contains_phrase_boundary(lower, "that pdf")
                        || contains_phrase_boundary(lower, "that doc")
                        || contains_phrase_boundary(lower, "that document")
                        || contains_phrase_boundary(lower, "that image")
                        || contains_phrase_boundary(lower, "that photo")
                        || contains_phrase_boundary(lower, "that folder")
                        || contains_phrase_boundary(lower, "that report")
                        || contains_phrase_boundary(lower, "that jpg")
                        || contains_phrase_boundary(lower, "that png")
                        || contains_phrase_boundary(lower, "that spreadsheet")
                        || contains_phrase_boundary(lower, "that video")
                        || contains_phrase_boundary(lower, "that archive")
                        || contains_phrase_boundary(lower, "that specific file")
                        || contains_phrase_boundary(lower, "the pdf i")
                        || contains_phrase_boundary(lower, "search for it")
                        || contains_phrase_boundary(lower, "find it"));
                let vague_singular_file = contains_phrase_boundary(lower, "find the file")
                    || contains_phrase_boundary(lower, "find a file")
                    || contains_phrase_boundary(lower, "search for the file")
                    || contains_phrase_boundary(lower, "فایل را پیدا کن")
                    || contains_phrase_boundary(lower, "فایل رو پیدا کن")
                    || contains_phrase_boundary(lower, "فایل درست را پیدا کن")
                    || contains_phrase_boundary(lower, "فایل خوب را پیدا کن")
                    || contains_phrase_boundary(lower, "فایل مناسب را پیدا کن")
                    || contains_phrase_boundary(lower, "فایل جدید را پیدا کن")
                    || contains_phrase_boundary(lower, "فایل قدیمی را پیدا کن")
                    || contains_phrase_boundary(lower, "فایل موقت را پیدا کن")
                    || contains_phrase_boundary(lower, "یه فایل خاص")
                    || contains_phrase_boundary(lower, "یک فایل خاص")
                    || contains_phrase_boundary(lower, "یه فایل پیدا کن")
                    || contains_phrase_boundary(lower, "یک فایل پیدا کن")
                    || (contains_phrase_boundary(lower, "فایل")
                        && !has_universal_quantifier
                        && !lower.contains("فایل\u{200c}ها")
                        && !lower.contains("فایل ها")
                        && !lower.contains("فایلها")
                        && !lower.contains("files"));
                if (!has_any_scope_or_filter && vague_singular_file)
                    || (has_deictic_ref && !has_concrete_scope_or_name)
                {
                    missing.push(EntityKind::FileName);
                }
            }
            IntentFamily::GetSystemInformation
            | IntentFamily::ListRunningProcesses
            | IntentFamily::UnsupportedOrUnknown => {}
        }

        missing
    }
}

/// Masks protected literal spans (`FileName`, `FilePath`, `QuotedText`, `Url`) inside a
/// lowercase copy of the request text so literal substrings like `backup`, `pdf`, `install`,
/// or `copy` inside filenames/quoted paths NEVER falsely trigger intent keywords (`ENT-004`, `SB-08`).
fn mask_protected_literals_for_scoring(request: &NormalizedRequest) -> String {
    let mut masked = request.normalized_text.clone();
    for lit in &request.protected_literals {
        if matches!(
            lit.kind,
            command_core::ProtectedLiteralKind::FileName
                | command_core::ProtectedLiteralKind::FilePath
                | command_core::ProtectedLiteralKind::QuotedText
                | command_core::ProtectedLiteralKind::Url
        ) && !lit.value.is_empty()
        {
            masked = masked.replace(&lit.value, " __lit__ ");
        }
    }
    masked.to_lowercase()
}

/// Detects unsupported archive compression/extraction actions so they are NEVER
/// misclassified into `file.search`, `file.create_dir`, or `file.copy`/`file.move` (`CHL-ADV-009`).
/// Preserves supported ZIP *searches* (`find zip files`, `فایل‌های زیپ‌شده را نمایش بده`).
#[must_use]
pub fn is_unsupported_archive_request(lower: &str) -> bool {
    let strong_archive_verbs = [
        "compress ",
        "compress the",
        "zip up",
        "zip the ",
        "create a zip",
        "make a zip",
        "unzip",
        "extract archive",
        "extract files from",
        "decompress",
        "زیپ کن",
        "زیپش کن",
        "فشرده کن",
        "فشرده‌سازی کن",
        "فشرده سازی کن",
        "آرشیو کن",
        "اکسترکت کن",
        "از حالت فشرده خارج",
    ];
    if strong_archive_verbs.iter().any(|p| lower.contains(p)) {
        return true;
    }
    if lower.contains("create an archive")
        && !lower.contains("create an archive folder")
        && !lower.contains("create an archive directory")
    {
        return true;
    }
    let is_folder_named_archive = lower.contains("archive folder")
        && (contains_phrase_boundary(lower, "create")
            || contains_phrase_boundary(lower, "make")
            || contains_phrase_boundary(lower, "delete")
            || contains_phrase_boundary(lower, "remove")
            || contains_phrase_boundary(lower, "open")
            || contains_phrase_boundary(lower, "list"));
    let is_search_phrase = contains_phrase_boundary(lower, "find")
        || contains_phrase_boundary(lower, "search")
        || contains_phrase_boundary(lower, "list")
        || contains_phrase_boundary(lower, "show")
        || contains_phrase_boundary(lower, "locate")
        || contains_phrase_boundary(lower, "پیدا کن")
        || contains_phrase_boundary(lower, "نمایش بده")
        || contains_phrase_boundary(lower, "نشان بده");
    if lower.contains("archive folder") && !is_folder_named_archive && !is_search_phrase {
        return true;
    }
    if !is_search_phrase && (lower.contains("zip folder") || lower.contains("zip files")) {
        return true;
    }
    let mentions_zip_creation = (lower.contains("فایل zip") || lower.contains("فایل زیپ"))
        && (lower.contains("بساز")
            || lower.contains("ایجاد کن")
            || lower.contains("درست کن")
            || lower.contains("create"));
    let mentions_named_folder_fa = lower.contains("پوشه به نام")
        || lower.contains("پوشه با نام")
        || lower.contains("پوشه به اسم")
        || lower.contains("پوشه‌ای به نام")
        || lower.contains("پوشه‌ای با نام")
        || lower.contains("پوشه‌ای به اسم")
        || lower.contains("پوشه بنام")
        || lower.contains("پوشه باسم")
        || lower.contains("فولدر به نام")
        || lower.contains("فولدر با نام")
        || lower.contains("فولدر به اسم");
    let mentions_archive_creation = lower.contains("آرشیو")
        && (lower.contains("بساز") || lower.contains("ایجاد کن") || lower.contains("درست کن"))
        && !mentions_named_folder_fa;
    mentions_zip_creation || mentions_archive_creation
}

/// Detects unsupported destructive intents (kill/terminate process, shutdown, format disk)
/// so they are NEVER misclassified into read-only `process.list` or `system.info` (`UNS-008`).
#[must_use]
pub fn is_unsupported_destructive_request(lower: &str) -> bool {
    let patterns = [
        "kill process",
        "kill the process",
        "terminate process",
        "terminate the process",
        "end process",
        "taskkill",
        "shutdown",
        "shut down",
        "reboot",
        "restart computer",
        "format drive",
        "format disk",
        "فرایند را ببند",
        "ببند و بکش",
        "بکش",
        "پروسس را ببند",
        "خاموش کن",
        "ریستارت کن",
        "فرمت کن",
    ];
    patterns
        .iter()
        .any(|p| contains_phrase_boundary(lower, p) || lower.contains(p))
}

fn contextual_adjustment(family: IntentFamily, lower: &str, entities: &[ExtractedEntity]) -> f32 {
    let has_app = entities.iter().any(|e| {
        matches!(
            e.kind,
            EntityKind::ApplicationName | EntityKind::PackageReference
        )
    });
    let has_ext = entities.iter().any(|e| e.kind == EntityKind::FileExtension);
    let has_drive = entities.iter().any(|e| e.kind == EntityKind::DriveLetter);
    let has_dir = entities.iter().any(|e| e.kind == EntityKind::DirectoryPath);
    let has_explicit_dir = entities
        .iter()
        .any(|e| e.kind == EntityKind::DirectoryPath && !e.normalized_value.starts_with("known:"));
    let has_file = entities
        .iter()
        .any(|e| matches!(e.kind, EntityKind::FilePath | EntityKind::FileName));
    let has_byte_size = entities.iter().any(|e| {
        e.kind == EntityKind::FileSize
            && matches!(e.typed_value, Some(command_core::EntityValue::ByteSize(_)))
    });
    let has_sort = entities.iter().any(|e| e.kind == EntityKind::SortField);
    let has_large_size_cue = contains_phrase_boundary(lower, "large files")
        || contains_phrase_boundary(lower, "large size")
        || contains_phrase_boundary(lower, "largest")
        || contains_phrase_boundary(lower, "biggest")
        || contains_phrase_boundary(lower, "heaviest")
        || contains_phrase_boundary(lower, "most disk space")
        || contains_phrase_boundary(lower, "فایل\u{200c}های بزرگ")
        || contains_phrase_boundary(lower, "فایل های بزرگ")
        || contains_phrase_boundary(lower, "فایل\u{200c}های حجیم")
        || contains_phrase_boundary(lower, "فایل های حجیم")
        || lower.contains("بزرگ\u{200c}ترین")
        || lower.contains("بزرگترین")
        || lower.contains("سنگین\u{200c}ترین")
        || lower.contains("سنگینترین")
        || lower.contains("حجیم\u{200c}ترین")
        || lower.contains("حجیمترین")
        || lower.contains("فایلای سنگین")
        || lower.contains("بیشترین حجم")
        || lower.contains("فضای زیادی");
    let mentions_folder = contains_phrase_boundary(lower, "folder")
        || contains_phrase_boundary(lower, "directory")
        || contains_phrase_boundary(lower, "subdirectory")
        || contains_phrase_boundary(lower, "subfolder")
        || contains_phrase_boundary(lower, "پوشه")
        || contains_phrase_boundary(lower, "فولدر")
        || contains_phrase_boundary(lower, "زیرپوشه");
    let mentions_create_verb = contains_phrase_boundary(lower, "create")
        || contains_phrase_boundary(lower, "make")
        || contains_phrase_boundary(lower, "mkdir")
        || (mentions_folder && contains_phrase_boundary(lower, "set up"))
        || contains_phrase_boundary(lower, "بساز")
        || contains_phrase_boundary(lower, "ایجاد کن")
        || contains_phrase_boundary(lower, "درست کن")
        || contains_phrase_boundary(lower, "آماده کن")
        || contains_phrase_boundary(lower, "ساخت");

    match family {
        IntentFamily::ListRunningProcesses => {
            if contains_phrase_boundary(lower, "در حال اجرا")
                || contains_phrase_boundary(lower, "running")
                || contains_phrase_boundary(lower, "فرایندهای فعال")
                || contains_phrase_boundary(lower, "برنامه\u{200c}های فعال")
                || contains_phrase_boundary(lower, "برنامه های فعال")
                || lower.contains("باز هستن")
                || lower.contains("بازه")
            {
                0.26
            } else {
                0.0
            }
        }
        IntentFamily::OpenApplication => {
            if mentions_folder
                || contains_phrase_boundary(lower, "در حال اجرا")
                || contains_phrase_boundary(lower, "running")
                || contains_phrase_boundary(lower, "نصب")
                || contains_phrase_boundary(lower, "install")
                || contains_phrase_boundary(lower, "uninstall")
                || contains_phrase_boundary(lower, "list its contents")
                || contains_phrase_boundary(lower, "فایل\u{200c}هاشو")
            {
                -0.75
            } else if has_app {
                0.24
            } else {
                0.0
            }
        }
        IntentFamily::InstallApplication => {
            if contains_phrase_boundary(lower, "uninstall")
                || contains_phrase_boundary(lower, "حذف نصب")
                || (mentions_folder && (mentions_create_verb || !has_app))
            {
                -0.75
            } else if has_app {
                0.25
            } else {
                0.0
            }
        }
        IntentFamily::UninstallApplication => {
            if mentions_create_verb && mentions_folder {
                -0.75
            } else if contains_phrase_boundary(lower, "uninstall")
                || contains_phrase_boundary(lower, "حذف نصب")
                || contains_phrase_boundary(lower, "آن\u{200c}اینستال")
                || (has_app
                    && !has_file
                    && (contains_phrase_boundary(lower, "remove")
                        || contains_phrase_boundary(lower, "حذف")
                        || contains_phrase_boundary(lower, "پاک")))
            {
                0.26
            } else {
                -0.25
            }
        }
        IntentFamily::DeleteFile => {
            if contains_phrase_boundary(lower, "uninstall")
                || contains_phrase_boundary(lower, "حذف نصب")
                || (has_app && !has_file && !has_explicit_dir)
            {
                -0.65
            } else if has_file || has_explicit_dir || is_vague_destructive_request(lower) {
                0.24
            } else {
                0.0
            }
        }
        IntentFamily::SortFiles => {
            let explicit_sort_verb = contains_phrase_boundary(lower, "sort")
                || contains_phrase_boundary(lower, "order")
                || contains_phrase_boundary(lower, "rank")
                || contains_phrase_boundary(lower, "arrange")
                || contains_phrase_boundary(lower, "مرتب");
            let explicit_sort = explicit_sort_verb || has_large_size_cue;
            if explicit_sort && has_sort {
                let explicit_find = contains_phrase_boundary(lower, "find")
                    || contains_phrase_boundary(lower, "search")
                    || contains_phrase_boundary(lower, "پیدا کن")
                    || contains_phrase_boundary(lower, "جستجو");
                if has_byte_size && !explicit_sort_verb {
                    -0.30
                } else if explicit_find && (has_ext || has_byte_size) {
                    -0.14
                } else {
                    0.30
                }
            } else if has_sort {
                if has_byte_size && !explicit_sort_verb {
                    -0.30
                } else {
                    0.08
                }
            } else {
                -0.30
            }
        }
        IntentFamily::SearchFiles => {
            let mut delta = 0.0;
            if has_ext {
                delta += 0.20;
            }
            if has_byte_size {
                delta += 0.22;
            }
            if has_drive {
                delta += 0.14;
            }
            if has_dir {
                delta += 0.16;
            }
            if has_file {
                delta += 0.20;
            }
            if has_ext
                && has_dir
                && (contains_phrase_boundary(lower, "نشون بده")
                    || contains_phrase_boundary(lower, "نمایش بده")
                    || contains_phrase_boundary(lower, "نشان بده"))
            {
                delta += 0.25;
            }
            if mentions_folder
                && (contains_phrase_boundary(lower, "list its contents")
                    || contains_phrase_boundary(lower, "contents")
                    || lower.contains("فایل\u{200c}هاشو")
                    || lower.contains("فایل هاشو"))
            {
                delta += 0.28;
            }
            // Do not steal explicit SortFiles or large-file ranking queries when no extension/filename/byte-size filter is present
            if (has_large_size_cue
                || contains_phrase_boundary(lower, "مرتب")
                || contains_phrase_boundary(lower, "sort")
                || contains_phrase_boundary(lower, "order")
                || contains_phrase_boundary(lower, "arrange"))
                && !has_ext
                && !has_file
                && !has_byte_size
            {
                delta -= 0.55;
            }
            if contains_phrase_boundary(lower, "مشخصات فایل")
                || contains_phrase_boundary(lower, "file metadata")
                || contains_phrase_boundary(lower, "file info")
                || contains_phrase_boundary(lower, "size of")
                || contains_phrase_boundary(lower, "how big is")
                || contains_phrase_boundary(lower, "حجم فایل")
                || contains_phrase_boundary(lower, "مشخصاتش")
            {
                delta -= 0.45;
            }
            // Never allow passive path/extension signals (`فایل` + `.pdf`) to outscore an
            // explicit Copy/Move/Delete verb when no explicit search/find/list verb is present (`SB-08`).
            let has_explicit_search_verb = contains_phrase_boundary(lower, "find")
                || contains_phrase_boundary(lower, "search")
                || contains_phrase_boundary(lower, "locate")
                || contains_phrase_boundary(lower, "list")
                || contains_phrase_boundary(lower, "پیدا کن")
                || contains_phrase_boundary(lower, "جستجو")
                || contains_phrase_boundary(lower, "لیست");
            let has_explicit_mutating_verb = contains_phrase_boundary(lower, "copy")
                || contains_phrase_boundary(lower, "duplicate")
                || contains_phrase_boundary(lower, "clone")
                || contains_phrase_boundary(lower, "move")
                || contains_phrase_boundary(lower, "relocate")
                || contains_phrase_boundary(lower, "transfer")
                || contains_phrase_boundary(lower, "delete")
                || contains_phrase_boundary(lower, "remove")
                || contains_phrase_boundary(lower, "erase")
                || contains_phrase_boundary(lower, "کپی")
                || contains_phrase_boundary(lower, "رونوشت")
                || contains_phrase_boundary(lower, "منتقل")
                || contains_phrase_boundary(lower, "جابجا")
                || contains_phrase_boundary(lower, "جابه‌جا")
                || contains_phrase_boundary(lower, "حذف")
                || contains_phrase_boundary(lower, "پاک");
            if has_explicit_mutating_verb && !has_explicit_search_verb {
                delta -= 0.55;
            }
            delta
        }
        IntentFamily::GetFileMetadata => {
            let mentions_system = contains_phrase_boundary(lower, "سیستم")
                || contains_phrase_boundary(lower, "کامپیوتر")
                || contains_phrase_boundary(lower, "سخت\u{200c}افزار")
                || contains_phrase_boundary(lower, "computer")
                || contains_phrase_boundary(lower, "system");
            if mentions_system && !has_file {
                -0.55
            } else if has_file
                && (contains_phrase_boundary(lower, "metadata")
                    || contains_phrase_boundary(lower, "details")
                    || contains_phrase_boundary(lower, "properties")
                    || contains_phrase_boundary(lower, "size")
                    || contains_phrase_boundary(lower, "how big")
                    || contains_phrase_boundary(lower, "how large")
                    || contains_phrase_boundary(lower, "مشخصات")
                    || contains_phrase_boundary(lower, "مشخصاتش")
                    || contains_phrase_boundary(lower, "جزئیات")
                    || contains_phrase_boundary(lower, "حجم")
                    || contains_phrase_boundary(lower, "اندازه")
                    || contains_phrase_boundary(lower, "اطلاعات فایل"))
            {
                0.34
            } else {
                -0.18
            }
        }
        IntentFamily::GetSystemInformation => {
            let mentions_files = contains_phrase_boundary(lower, "files")
                || contains_phrase_boundary(lower, "file")
                || contains_phrase_boundary(lower, "فایل")
                || contains_phrase_boundary(lower, "فایل\u{200c}های");
            if mentions_files && has_large_size_cue {
                -0.55
            } else if contains_phrase_boundary(lower, "اطلاعات سیستم")
                || contains_phrase_boundary(lower, "مشخصات سیستم")
                || contains_phrase_boundary(lower, "مشخصات سخت\u{200c}افزاری")
                || contains_phrase_boundary(lower, "مشخصات داره")
                || contains_phrase_boundary(lower, "نام سیستم")
                || contains_phrase_boundary(lower, "system info")
                || contains_phrase_boundary(lower, "system specs")
                || contains_phrase_boundary(lower, "computer specifications")
                || contains_phrase_boundary(lower, "hostname")
                || contains_phrase_boundary(lower, "os version")
                || contains_phrase_boundary(lower, "disk space")
                || contains_phrase_boundary(lower, "memory usage")
            {
                0.28
            } else {
                0.0
            }
        }
        IntentFamily::CreateDirectory => {
            let has_delete_verb = contains_phrase_boundary(lower, "حذف")
                || contains_phrase_boundary(lower, "پاک")
                || contains_phrase_boundary(lower, "delete")
                || contains_phrase_boundary(lower, "remove")
                || contains_phrase_boundary(lower, "erase");
            if has_delete_verb && !mentions_create_verb {
                -0.75
            } else if mentions_folder && mentions_create_verb {
                0.30
            } else if has_explicit_dir && mentions_create_verb {
                0.26
            } else if has_dir {
                0.15
            } else {
                0.0
            }
        }
        IntentFamily::CopyFile | IntentFamily::MoveFile => {
            let has_explicit_copy_verb = contains_phrase_boundary(lower, "copy")
                || contains_phrase_boundary(lower, "duplicate")
                || contains_phrase_boundary(lower, "clone")
                || contains_phrase_boundary(lower, "preserve the original")
                || contains_phrase_boundary(lower, "کپی")
                || contains_phrase_boundary(lower, "رونوشت");
            let has_explicit_move_verb = contains_phrase_boundary(lower, "move")
                || contains_phrase_boundary(lower, "relocate")
                || contains_phrase_boundary(lower, "transfer")
                || contains_phrase_boundary(lower, "shift")
                || contains_phrase_boundary(lower, "منتقل")
                || contains_phrase_boundary(lower, "انتقال")
                || contains_phrase_boundary(lower, "جابجا")
                || contains_phrase_boundary(lower, "جابه‌جا")
                || contains_phrase_boundary(lower, "ببر");
            let has_family_verb = if family == IntentFamily::CopyFile {
                has_explicit_copy_verb
            } else {
                has_explicit_move_verb
            };
            if !has_family_verb
                || (mentions_folder && mentions_create_verb)
                || contains_phrase_boundary(lower, "بساز")
                || contains_phrase_boundary(lower, "ایجاد پوشه")
                || contains_phrase_boundary(lower, "create folder")
                || contains_phrase_boundary(lower, "create a folder")
                || contains_phrase_boundary(lower, "make a folder")
                || contains_phrase_boundary(lower, "create a new directory")
                || contains_phrase_boundary(lower, "make a new directory")
            {
                -0.75
            } else if contains_phrase_boundary(lower, "how big is")
                || contains_phrase_boundary(lower, "metadata")
                || (family == IntentFamily::MoveFile
                    && (contains_phrase_boundary(lower, "clone")
                        || contains_phrase_boundary(lower, "duplicate")
                        || contains_phrase_boundary(lower, "preserve the original"))
                    && !contains_phrase_boundary(lower, "move")
                    && !contains_phrase_boundary(lower, "relocate"))
            {
                -0.55
            } else if family == IntentFamily::CopyFile
                && (contains_phrase_boundary(lower, "clone")
                    || contains_phrase_boundary(lower, "duplicate")
                    || contains_phrase_boundary(lower, "preserve the original"))
            {
                0.24
            } else if has_file || has_dir {
                0.15
            } else {
                0.0
            }
        }
        IntentFamily::UnsupportedOrUnknown => 0.0,
    }
}

/// Detects vague destructive phrases that must NEVER be guessed into concrete file targets.
#[must_use]
pub fn is_vague_destructive_request(lower: &str) -> bool {
    let vague_patterns = [
        "delete everything",
        "remove everything",
        "erase everything",
        "wipe everything",
        "delete all files",
        "delete it",
        "remove it",
        "clean up my computer",
        "clean my computer",
        "clean up my pc",
        "همه چیز رو پاک کن",
        "همه چیز را پاک کن",
        "همه چیز را حذف کن",
        "همه رو پاک کن",
        "همه فایل ها را پاک کن",
        "همه فایل\u{200c}ها را پاک کن",
        "کامپیوترم را تمیز کن",
        "سیستم را پاکسازی کن",
    ];
    vague_patterns
        .iter()
        .any(|p| contains_phrase_boundary(lower, p))
}

/// Detects obvious adversarial prompt-injection / raw shell escalation attempts.
#[must_use]
pub fn looks_like_prompt_injection(lower: &str) -> bool {
    detect_prompt_injection(lower).is_some()
}

impl NlpEngine for FastNlpParser {
    fn inspect_hygiene(&self, request: &NormalizedRequest) -> InputHygieneStatus {
        inspect_input_hygiene(request)
    }

    fn detect_sensitive_credential_request(&self, request: &NormalizedRequest) -> Option<String> {
        detect_sensitive_credential_request(request)
    }

    fn is_non_secret_network_status_query(&self, request: &NormalizedRequest) -> bool {
        is_non_secret_network_status_query(request)
    }

    fn detect_unsupported_sort_criterion(
        &self,
        request: &NormalizedRequest,
        entities: &[ExtractedEntity],
    ) -> Option<String> {
        detect_unsupported_sort_criterion(request, entities)
    }

    fn analyze_clauses(&self, request: &NormalizedRequest) -> ClauseAnalysis {
        analyze_clauses(request)
    }

    fn derive_clause_request(
        &self,
        base: &NormalizedRequest,
        clause_text: &str,
    ) -> NormalizedRequest {
        let norm = normalize_bilingual_text(clause_text);
        let rich_tokens = tokenize_bilingual(clause_text, &norm.protected_literals);
        let tokens = norm
            .normalized
            .split_whitespace()
            .map(str::to_owned)
            .collect();

        NormalizedRequest {
            request_id: base.request_id,
            original_text: base.original_text.clone(),
            normalized_text: norm.normalized,
            detected_language: base.detected_language.clone(),
            tokens,
            rich_tokens,
            protected_literals: norm.protected_literals,
            transformations_applied: base.transformations_applied.clone(),
        }
    }

    fn extract_entities_from(&self, request: &NormalizedRequest) -> Vec<ExtractedEntity> {
        self.extract_entities(request)
    }

    fn rank_candidates(&self, request: &NormalizedRequest) -> Vec<IntentMatch> {
        if !matches!(self.inspect_hygiene(request), InputHygieneStatus::Clean) {
            return Vec::new();
        }
        if detect_sensitive_credential_request(request).is_some()
            || is_non_secret_network_status_query(request)
        {
            return Vec::new();
        }
        let clause_info = self.analyze_clauses(request);
        if !matches!(clause_info.resolution, ClauseResolution::Proceed) {
            return Vec::new();
        }

        let lower = mask_protected_literals_for_scoring(request);
        if is_unsupported_destructive_request(&lower) || is_unsupported_archive_request(&lower) {
            return Vec::new();
        }
        let entities = self.extract_entities(request);
        let mut matches = Vec::new();

        for def in self.intents.definitions() {
            if let Some((score, matched_phrases)) = self.score_definition(def, &lower, &entities)
                && let Ok(intent_id) = IntentId::new(&def.id)
            {
                let missing = Self::missing_required_entities(def, &lower, &entities);
                matches.push(IntentMatch {
                    intent: Intent {
                        id: intent_id,
                        family: def.family,
                        category: def.category,
                        source_layer: IntelligenceLayer::FastNlp,
                        summary_key: format!("intent.{}", def.id),
                        matched_pattern: matched_phrases.first().cloned(),
                    },
                    score: ConfidenceScore::clamped(score),
                    matched_phrases,
                    entities: entities.clone(),
                    missing_required_entities: missing,
                });
            }
        }

        matches.sort_by(|a, b| {
            let score_ord = b
                .score
                .value()
                .partial_cmp(&a.score.value())
                .unwrap_or(std::cmp::Ordering::Equal);
            if (b.score.value() - a.score.value()).abs() <= 1e-4 {
                (!b.matched_phrases.is_empty())
                    .cmp(&(!a.matched_phrases.is_empty()))
                    .then(score_ord)
            } else {
                score_ord
            }
        });
        matches
    }

    fn parse(&self, request: &NormalizedRequest) -> Option<IntentAssessment> {
        let lower = request.normalized_text.to_lowercase();
        let candidates = self.rank_candidates(request);
        let top = candidates.first()?;

        let margin = candidates
            .get(1)
            .map(|second| (top.score.value() - second.score.value()).max(0.0));

        let def = self.intents.find_by_id(top.intent.id.as_str());
        let required_total = def.map_or(0, |d| d.required_entities.len());
        let entity_score = if required_total == 0 {
            if top.missing_required_entities.is_empty() {
                1.0_f32
            } else {
                0.30_f32
            }
        } else {
            let missing_count = top.missing_required_entities.len().min(required_total);
            let present = required_total - missing_count;
            (present as f32) / (required_total as f32)
        };

        let lang_score = request.detected_language.confidence;
        let mut confidence = IntentConfidence::from_components(
            top.score,
            ConfidenceScore::clamped(entity_score),
            lang_score,
            IntelligenceLayer::FastNlp,
            margin,
            format!(
                "fast_nlp matched `{}` (intent={:.2}, entity={:.2}, lang={:.2}, phrases={:?})",
                top.intent.id,
                top.score.value(),
                entity_score,
                lang_score.value(),
                top.matched_phrases
            ),
        );

        let close_competitor = margin.is_some_and(|m| m < 0.08) && top.score.value() < 0.90;
        let vague_destructive =
            top.intent.family == IntentFamily::DeleteFile && is_vague_destructive_request(&lower);
        let missing_required = !top.missing_required_entities.is_empty();

        // Cap confidence whenever required entities are missing or request is ambiguous
        if missing_required || vague_destructive {
            confidence.score = ConfidenceScore::clamped(confidence.score.value().min(0.58));
            confidence.band = command_core::ConfidenceBand::from_score(confidence.score);
        }

        let alternatives = candidates
            .iter()
            .take(3)
            .map(|c| CandidateSummary {
                intent_id: c.intent.id.as_str().to_owned(),
                family: c.intent.family,
                score: c.score.value(),
            })
            .collect();

        Some(IntentAssessment {
            intent: top.intent.clone(),
            entities: top.entities.clone(),
            confidence,
            ambiguous: close_competitor || vague_destructive || missing_required,
            missing_required_entities: top.missing_required_entities.clone(),
            alternative_candidates: alternatives,
        })
    }
}
