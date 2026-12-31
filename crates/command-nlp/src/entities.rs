//! Bilingual entity extraction preserving exact literal values for paths, filenames,
//! extensions, drives, sizes, dates, sort fields/directions, limits, processes, and apps.

use command_core::{
    ConfidenceScore, EntityKind, EntitySource, EntityValue, ExtractedEntity, NormalizedRequest,
    Token, TokenKind,
};

use crate::registry::{SynonymRegistry, contains_phrase_boundary};

/// Extracts all structured entities from a `NormalizedRequest` without inventing missing targets.
#[must_use]
pub fn extract_entities(
    request: &NormalizedRequest,
    synonyms: &SynonymRegistry,
) -> Vec<ExtractedEntity> {
    let mut entities = Vec::new();
    let lower = request.normalized_text.to_lowercase();

    // Mask protected path/filename/quoted literals before scanning prose-based known directory
    // aliases so `C:\Program Files\desktop.ini` does not spuriously emit `known:desktop`.
    let mut masked_prose = request.normalized_text.clone();
    for lit in &request.protected_literals {
        if matches!(
            lit.kind,
            command_core::ProtectedLiteralKind::FilePath
                | command_core::ProtectedLiteralKind::FileName
                | command_core::ProtectedLiteralKind::QuotedText
                | command_core::ProtectedLiteralKind::Url
        ) && !lit.value.is_empty()
        {
            masked_prose = masked_prose.replace(&lit.value, " __lit__ ");
        }
    }
    let masked_lower = masked_prose.to_lowercase();

    extract_literal_tokens(request, &mut entities);
    extract_unquoted_multiword_filename(request, &mut entities);
    extract_drive_letters(request, &lower, &mut entities);
    extract_known_directories(&masked_lower, synonyms, &mut entities);
    extract_file_extensions(request, &lower, synonyms, &mut entities);
    extract_file_sizes(request, &lower, &mut entities);
    extract_date_constraints(&lower, &mut entities);
    extract_sort_specs(&lower, synonyms, &mut entities);
    extract_result_limit(request, &lower, &mut entities);
    extract_process_entities(request, &lower, &mut entities);
    extract_application_and_package(request, &lower, synonyms, &mut entities);
    extract_named_directory(request, synonyms, &mut entities);
    extract_destination_folder_after_preposition(request, synonyms, &mut entities);

    entities
}

fn strip_delimiters(raw: &str) -> &str {
    raw.trim_matches(['"', '\'', '«', '»', '`'])
}

fn looks_like_explicit_filesystem_path(s: &str) -> bool {
    let chars: Vec<char> = s.chars().collect();
    let is_win_drive = chars.len() >= 3
        && chars[0].is_ascii_alphabetic()
        && chars[1] == ':'
        && (chars[2] == '\\' || chars[2] == '/');
    is_win_drive
        || s.starts_with("./")
        || s.starts_with("../")
        || s.starts_with("~/")
        || s.starts_with('/')
        || s.contains('\\')
        || (s.contains('/') && s.len() > 2)
}

fn is_generic_directory_stopword(word_lower: &str) -> bool {
    matches!(
        word_lower,
        "the"
            | "a"
            | "an"
            | "my"
            | "this"
            | "that"
            | "it"
            | "them"
            | "here"
            | "there"
            | "new"
            | "all"
            | "folder"
            | "directory"
            | "dir"
            | "file"
            | "files"
            | "named"
            | "called"
            | "in"
            | "on"
            | "to"
            | "into"
            | "from"
            | "of"
            | "and"
            | "or"
            | "with"
            | "for"
            | "by"
            | "create"
            | "make"
            | "delete"
            | "copy"
            | "move"
            | "find"
            | "list"
            | "show"
            | "sort"
            | "order"
            | "پوشه"
            | "پوشه‌ای"
            | "فولدر"
            | "دایرکتوری"
            | "جدید"
            | "یک"
            | "یه"
            | "این"
            | "آن"
            | "اون"
            | "را"
            | "رو"
            | "به"
            | "در"
            | "از"
            | "با"
            | "روی"
            | "توی"
            | "داخل"
            | "و"
            | "بساز"
            | "بسازی"
            | "ایجاد"
            | "ساخت"
            | "کن"
            | "حذف"
            | "پاک"
            | "کپی"
            | "منتقل"
            | "مرتب"
            | "نمایش"
            | "نشان"
            | "نشون"
            | "پیدا"
            | "جستجو"
            | "فایل"
            | "فایل‌ها"
            | "فایل‌های"
            | "فایل ها"
            | "فایل های"
            | "محتویات"
            | "همه"
            | "تمام"
            | "بزرگ"
            | "بزرگ‌تر"
            | "بزرگ‌ترین"
            | "نام"
            | "اسم"
            | "بنام"
            | "بانام"
            | "باسم"
            | "بااسم"
            | "درایو"
            | "بر"
            | "اساس"
            | "چند"
            | "هیچ"
            | "فقط"
    )
}

fn is_generic_app_stopword(word_lower: &str) -> bool {
    matches!(
        word_lower,
        "the"
            | "a"
            | "an"
            | "my"
            | "this"
            | "that"
            | "it"
            | "some"
            | "any"
            | "all"
            | "file"
            | "files"
            | "folder"
            | "directory"
            | "dir"
            | "app"
            | "application"
            | "applications"
            | "program"
            | "programs"
            | "software"
            | "package"
            | "tool"
            | "browser"
            | "system"
            | "process"
            | "processes"
            | "کن"
            | "کردن"
            | "فایل"
            | "فایل‌ها"
            | "فایل‌های"
            | "پوشه"
            | "فولدر"
            | "برنامه"
            | "برنامه‌ها"
            | "برنامه‌های"
            | "اپ"
            | "اپلیکیشن"
            | "نرم‌افزار"
            | "نرم افزار"
            | "بسته"
            | "پکیج"
            | "یک"
            | "یه"
            | "این"
            | "آن"
            | "اون"
            | "را"
            | "رو"
            | "به"
            | "در"
            | "از"
            | "با"
            | "روی"
    )
}

fn is_descriptive_folder_adjective(word_lower: &str) -> bool {
    matches!(
        word_lower,
        "موقت"
            | "موقتی"
            | "قدیمی"
            | "جدید"
            | "اضافی"
            | "خالی"
            | "کوچک"
            | "بزرگ"
            | "خاص"
            | "اصلی"
            | "فعلی"
            | "مهم"
            | "تازه"
            | "آزمایشی"
            | "تستی"
            | "پشتیبان"
            | "temporary"
            | "temp"
            | "old"
            | "new"
            | "fresh"
            | "empty"
            | "extra"
            | "unused"
            | "spare"
            | "legacy"
            | "test"
            | "specific"
            | "particular"
            | "current"
            | "existing"
            | "stale"
    )
}

fn is_folder_noun(word_lower: &str) -> bool {
    matches!(
        word_lower,
        "پوشه" | "فولدر" | "زیرپوشه" | "folder" | "directory" | "subdirectory" | "subfolder"
    )
}

/// Persian compound light-verb stems and ambiguous generic modifiers that must NEVER be
/// inferred as an unquoted directory name in Pass 2 or destination extraction (`CHL-AMB-008`).
/// Intentionally separate from `is_generic_directory_stopword` so explicit Pass 1 naming
/// (`پوشه‌ای به نام درست بساز`) and quoted literals (`Delete folder "درست".`) remain valid!
fn is_ambiguous_unquoted_directory_word(word_lower: &str) -> bool {
    matches!(
        word_lower,
        // Persian compound light-verb stems preceding کن/بکن/کنید/کردن
        "درست"
            | "آماده"
            | "تمیز"
            | "باز"
            | "بسته"
            | "کامل"
            | "عوض"
            | "تغییر"
            | "شروع"
            | "اجرا"
            | "خراب"
            | "جمع"
            | "پخش"
            | "ثبت"
            | "ذخیره"
            | "تنظیم"
            // Ambiguous generic Persian/English modifiers/qualifiers
            | "صحیح"
            | "غلط"
            | "خوب"
            | "بد"
            | "بهتر"
            | "ساده"
            | "مناسب"
            | "معمولی"
            | "عادی"
            | "موردنظر"
            | "مشخص"
            | "مربوطه"
            | "مطلوب"
            | "دقیق"
            | "واقعی"
            | "right"
            | "correct"
            | "proper"
            | "good"
            | "bad"
            | "normal"
            | "ready"
            | "clean"
            | "open"
            | "close"
    )
}

/// Persian light-verb auxiliaries indicating the preceding word is a compound-verb stem
/// (e.g., `درست کن`, `آماده کنید`, `تمیز بکن`) rather than a directory name.
fn is_persian_light_verb_auxiliary(word_lower: &str) -> bool {
    matches!(
        word_lower,
        "کن" | "بکن"
            | "کنید"
            | "بکنید"
            | "کنم"
            | "بکنم"
            | "کردن"
            | "کرد"
            | "میکنم"
            | "می\u{200c}کنم"
            | "میکنی"
            | "می\u{200c}کنی"
            | "میکنه"
            | "می\u{200c}کنه"
            | "بشه"
            | "بشود"
            | "شده"
            | "شد"
    )
}

fn is_non_name_tail_word(word_lower: &str) -> bool {
    is_generic_directory_stopword(word_lower)
        || matches!(
            word_lower,
            "را" | "رو"
                | "در"
                | "روی"
                | "داخل"
                | "توی"
                | "از"
                | "به"
                | "بساز"
                | "بسازی"
                | "ایجاد"
                | "حذف"
                | "پاک"
                | "کپی"
                | "منتقل"
                | "in"
                | "on"
                | "inside"
                | "into"
                | "to"
                | "from"
                | "and"
                | "و"
        )
}

fn extract_named_directory(
    request: &NormalizedRequest,
    synonyms: &SynonymRegistry,
    out: &mut Vec<ExtractedEntity>,
) {
    // Allow extracting a named child folder even when a known parent directory (e.g. `known:desktop`)
    // is already present, so requests like "پوشه ای بنام فرزاد روی دسکتاپ بساز" capture BOTH!
    let has_explicit_non_known_dir = out
        .iter()
        .any(|e| e.kind == EntityKind::DirectoryPath && !e.normalized_value.starts_with("known:"));
    if has_explicit_non_known_dir {
        return;
    }

    // Use rich_tokens (ignoring standalone punctuation) so QuotedText ("2026 Financial Reports")
    // stays a single atomic multi-word token!
    let rtoks: Vec<&Token> = request
        .rich_tokens
        .iter()
        .filter(|t| t.kind != TokenKind::Punctuation)
        .collect();

    let is_known_dir_token = |raw: &str| -> bool {
        let rl = raw.to_lowercase();
        synonyms
            .resolve_known_directory(&rl)
            .is_some_and(|(_, m)| m.eq_ignore_ascii_case(raw))
            || out.iter().any(|e| {
                e.kind == EntityKind::DirectoryPath
                    && e.normalized_value.starts_with("known:")
                    && e.raw_value.eq_ignore_ascii_case(raw)
            })
    };

    // Pass 1: Explicit name-introduction phrases:
    // `named X`, `called X`, `بنام X`, `بانام X`, `باسم X`, `به نام X`, `به اسم X`, `با نام X`, `با اسم X`
    for i in 0..rtoks.len() {
        let cur = rtoks[i].normalized.to_lowercase();
        let next_idx = if matches!(
            cur.as_str(),
            "named" | "called" | "بنام" | "بانام" | "باسم" | "بااسم"
        ) && i + 1 < rtoks.len()
        {
            Some(i + 1)
        } else if matches!(cur.as_str(), "به" | "با")
            && i + 2 < rtoks.len()
            && matches!(
                rtoks[i + 1].normalized.to_lowercase().as_str(),
                "نام" | "اسم"
            )
        {
            Some(i + 2)
        } else {
            None
        };

        if let Some(idx) = next_idx {
            let tok = rtoks[idx];
            let raw = strip_delimiters(&tok.raw).trim();
            let raw_lower = raw.to_lowercase();
            let is_quoted = tok.kind == TokenKind::QuotedText;
            if !raw.is_empty() && (is_quoted || !is_generic_directory_stopword(&raw_lower)) {
                // Allow unquoted 2-word folder names (e.g. `پروژه موقت`, `Archive 2026`, `گزارش سالانه`)
                // when followed by a non-stopword/non-verb/non-preposition/non-known-dir token.
                if !is_quoted
                    && let Some(next_tok) = rtoks.get(idx + 1)
                    && matches!(
                        next_tok.kind,
                        TokenKind::PersianWord | TokenKind::EnglishWord | TokenKind::Number
                    )
                {
                    let n_raw = strip_delimiters(&next_tok.raw).trim();
                    let n_low = n_raw.to_lowercase();
                    if !n_raw.is_empty()
                        && !is_non_name_tail_word(&n_low)
                        && !is_known_dir_token(n_raw)
                        && !is_folder_noun(&n_low)
                    {
                        let combined = format!("{raw} {n_raw}");
                        push_directory_entity(&combined, None, out);
                        return;
                    }
                }
                push_directory_entity(raw, Some(tok.span), out);
                return;
            }
        }
    }

    // Pass 2: Direct folder-name phrasing without `named`/`به نام`:
    // e.g., `پوشه موقت TempOld را حذف کن`, `پوشه Projects رو بساز`, `Delete the old folder OldReports.`
    // Strictly skips up to 2 consecutive descriptive adjectives so modifiers like `موقت`/`old`
    // are NEVER guessed as destructive targets (`CHL-FA-046` P0 fix!).
    let lower = request.normalized_text.to_lowercase();
    let has_folder_action = contains_phrase_boundary(&lower, "بساز")
        || contains_phrase_boundary(&lower, "ایجاد")
        || contains_phrase_boundary(&lower, "درست کن")
        || contains_phrase_boundary(&lower, "آماده کن")
        || contains_phrase_boundary(&lower, "حذف")
        || contains_phrase_boundary(&lower, "پاک")
        || contains_phrase_boundary(&lower, "create")
        || contains_phrase_boundary(&lower, "make")
        || contains_phrase_boundary(&lower, "set up")
        || contains_phrase_boundary(&lower, "delete")
        || contains_phrase_boundary(&lower, "remove")
        || contains_phrase_boundary(&lower, "erase");

    if has_folder_action {
        for i in 0..rtoks.len() {
            let cur = rtoks[i].normalized.to_lowercase();
            // Pattern A: `پوشه [adj1 [adj2]] <Name>` / `folder [adj1 [adj2]] <Name>`
            if is_folder_noun(&cur) && i + 1 < rtoks.len() {
                let mut cand_idx = i + 1;
                let mut skipped_adj = 0usize;
                while cand_idx < rtoks.len() && skipped_adj < 2 {
                    let t = rtoks[cand_idx];
                    if t.kind == TokenKind::QuotedText {
                        break;
                    }
                    let tl = strip_delimiters(&t.raw).trim().to_lowercase();
                    if is_descriptive_folder_adjective(&tl) {
                        cand_idx += 1;
                        skipped_adj += 1;
                    } else {
                        break;
                    }
                }
                if cand_idx < rtoks.len() {
                    let cand_tok = rtoks[cand_idx];
                    let raw = strip_delimiters(&cand_tok.raw).trim();
                    let rl = raw.to_lowercase();
                    let followed_by_light_verb = rtoks.get(cand_idx + 1).is_some_and(|nt| {
                        is_persian_light_verb_auxiliary(&nt.normalized.to_lowercase())
                    });
                    if !raw.is_empty()
                        && !is_known_dir_token(raw)
                        && !looks_like_file_with_extension(raw)
                        && (cand_tok.kind == TokenKind::QuotedText
                            || (!is_generic_directory_stopword(&rl)
                                && !is_descriptive_folder_adjective(&rl)
                                && !is_ambiguous_unquoted_directory_word(&rl)
                                && !followed_by_light_verb))
                    {
                        push_directory_entity(raw, Some(cand_tok.span), out);
                        return;
                    }
                }
            }
            // Pattern B: `create an <Name> folder` / `make a <Name> directory`
            if is_folder_noun(&cur) && i >= 1 {
                let prev_tok = rtoks[i - 1];
                let raw = strip_delimiters(&prev_tok.raw).trim();
                let rl = raw.to_lowercase();
                if !raw.is_empty()
                    && !is_known_dir_token(raw)
                    && !looks_like_file_with_extension(raw)
                    && (prev_tok.kind == TokenKind::QuotedText
                        || (!is_generic_directory_stopword(&rl)
                            && !is_descriptive_folder_adjective(&rl)
                            && !is_ambiguous_unquoted_directory_word(&rl)))
                {
                    push_directory_entity(raw, Some(prev_tok.span), out);
                    return;
                }
            }
        }
    }
}

fn push_directory_entity(
    raw: &str,
    span: Option<command_core::TextSpan>,
    out: &mut Vec<ExtractedEntity>,
) {
    let normalized = if looks_like_explicit_filesystem_path(raw) {
        raw.to_owned()
    } else {
        format!("./{raw}")
    };
    out.push(ExtractedEntity {
        kind: EntityKind::DirectoryPath,
        raw_span: span,
        raw_value: raw.to_owned(),
        normalized_value: normalized.clone(),
        typed_value: Some(EntityValue::Text(normalized)),
        confidence: ConfidenceScore::clamped(0.93),
        source: EntitySource::DeterministicRule,
    });
}

fn extract_literal_tokens(request: &NormalizedRequest, out: &mut Vec<ExtractedEntity>) {
    for tok in &request.rich_tokens {
        match tok.kind {
            TokenKind::Url => out.push(ExtractedEntity {
                kind: EntityKind::Url,
                raw_span: Some(tok.span),
                raw_value: tok.raw.clone(),
                normalized_value: tok.raw.clone(),
                typed_value: Some(EntityValue::Text(tok.raw.clone())),
                confidence: ConfidenceScore::clamped(0.98),
                source: EntitySource::LiteralSpan,
            }),
            TokenKind::FilePath => {
                // Strip outer backticks (`...`) if present while preserving internal path verbatim!
                let clean = strip_delimiters(&tok.raw).trim().to_owned();
                if clean.is_empty() {
                    continue;
                }
                let kind = if looks_like_file_with_extension(&clean) {
                    EntityKind::FilePath
                } else {
                    EntityKind::DirectoryPath
                };
                out.push(ExtractedEntity {
                    kind,
                    raw_span: Some(tok.span),
                    raw_value: clean.clone(),
                    normalized_value: clean.clone(),
                    typed_value: Some(EntityValue::Text(clean)),
                    confidence: ConfidenceScore::clamped(0.96),
                    source: EntitySource::LiteralSpan,
                });
            }
            TokenKind::FileName => {
                let clean = strip_delimiters(&tok.raw).trim().to_owned();
                if clean.is_empty() {
                    continue;
                }
                out.push(ExtractedEntity {
                    kind: EntityKind::FileName,
                    raw_span: Some(tok.span),
                    raw_value: clean.clone(),
                    normalized_value: clean.clone(),
                    typed_value: Some(EntityValue::Text(clean.clone())),
                    confidence: ConfidenceScore::clamped(0.95),
                    source: EntitySource::LiteralSpan,
                });
                out.push(ExtractedEntity {
                    kind: EntityKind::FilePath,
                    raw_span: Some(tok.span),
                    raw_value: clean.clone(),
                    normalized_value: clean.clone(),
                    typed_value: Some(EntityValue::Text(clean)),
                    confidence: ConfidenceScore::clamped(0.92),
                    source: EntitySource::LiteralSpan,
                });
            }
            TokenKind::QuotedText => {
                let inner = strip_delimiters(&tok.raw).trim().to_owned();
                if !inner.is_empty() {
                    if looks_like_explicit_filesystem_path(&inner) {
                        let kind = if looks_like_file_with_extension(&inner) {
                            EntityKind::FilePath
                        } else {
                            EntityKind::DirectoryPath
                        };
                        out.push(ExtractedEntity {
                            kind,
                            raw_span: Some(tok.span),
                            raw_value: inner.clone(),
                            normalized_value: inner.clone(),
                            typed_value: Some(EntityValue::Text(inner)),
                            confidence: ConfidenceScore::clamped(0.96),
                            source: EntitySource::LiteralSpan,
                        });
                    } else if looks_like_file_with_extension(&inner) {
                        out.push(ExtractedEntity {
                            kind: EntityKind::FileName,
                            raw_span: Some(tok.span),
                            raw_value: inner.clone(),
                            normalized_value: inner.clone(),
                            typed_value: Some(EntityValue::Text(inner.clone())),
                            confidence: ConfidenceScore::clamped(0.95),
                            source: EntitySource::LiteralSpan,
                        });
                        out.push(ExtractedEntity {
                            kind: EntityKind::FilePath,
                            raw_span: Some(tok.span),
                            raw_value: inner.clone(),
                            normalized_value: inner.clone(),
                            typed_value: Some(EntityValue::Text(inner)),
                            confidence: ConfidenceScore::clamped(0.92),
                            source: EntitySource::LiteralSpan,
                        });
                    } else {
                        out.push(ExtractedEntity {
                            kind: EntityKind::SearchPattern,
                            raw_span: Some(tok.span),
                            raw_value: inner.clone(),
                            normalized_value: inner.clone(),
                            typed_value: Some(EntityValue::Text(inner)),
                            confidence: ConfidenceScore::clamped(0.92),
                            source: EntitySource::LiteralSpan,
                        });
                    }
                }
            }
            TokenKind::DriveLetter => {
                if let Some(letter) = tok.normalized.chars().next()
                    && letter.is_ascii_alphabetic()
                {
                    let upper = letter.to_ascii_uppercase();
                    out.push(ExtractedEntity {
                        kind: EntityKind::DriveLetter,
                        raw_span: Some(tok.span),
                        raw_value: tok.raw.clone(),
                        normalized_value: format!("{upper}:\\"),
                        typed_value: Some(EntityValue::Drive(upper)),
                        confidence: ConfidenceScore::clamped(0.97),
                        source: EntitySource::LiteralSpan,
                    });
                }
            }
            _ => {}
        }
    }
}

/// Reconstructs unquoted multi-word filenames such as `Copy my project file.docx to ./Archive.`
/// when descriptive noun tokens directly precede a `FileName` token after a file verb.
fn extract_unquoted_multiword_filename(
    request: &NormalizedRequest,
    out: &mut Vec<ExtractedEntity>,
) {
    let rtoks: Vec<&Token> = request
        .rich_tokens
        .iter()
        .filter(|t| t.kind != TokenKind::Punctuation)
        .collect();

    for (idx, tok) in rtoks.iter().enumerate() {
        if tok.kind != TokenKind::FileName || idx < 2 {
            continue;
        }
        // Scan backwards up to 3 words until hitting a verb, article, or preposition.
        let mut prefix_words: Vec<&str> = Vec::new();
        let mut cur = idx;
        while cur > 0 && prefix_words.len() < 3 {
            cur -= 1;
            let prev = rtoks[cur];
            if !matches!(
                prev.kind,
                TokenKind::EnglishWord | TokenKind::PersianWord | TokenKind::Number
            ) {
                break;
            }
            let pl = prev.normalized.to_lowercase();
            // Stop at verbs, prepositions, and pure articles (keep `my` only if another noun is already captured!)
            let is_hard_stop = matches!(
                pl.as_str(),
                "copy"
                    | "move"
                    | "delete"
                    | "remove"
                    | "erase"
                    | "find"
                    | "search"
                    | "show"
                    | "display"
                    | "inspect"
                    | "metadata"
                    | "details"
                    | "properties"
                    | "size"
                    | "the"
                    | "a"
                    | "an"
                    | "this"
                    | "that"
                    | "file"
                    | "named"
                    | "called"
                    | "of"
                    | "for"
                    | "in"
                    | "on"
                    | "to"
                    | "into"
                    | "from"
                    | "at"
                    | "and"
                    | "فایل"
                    | "مشخصات"
                    | "حجم"
                    | "اندازه"
                    | "از"
                    | "به"
                    | "در"
                    | "را"
                    | "رو"
                    | "این"
                    | "آن"
                    | "یک"
                    | "یه"
                    | "نام"
                    | "اسم"
                    | "بنام"
                    | "کپی"
                    | "منتقل"
                    | "حذف"
                    | "پاک"
            );
            if is_hard_stop {
                break;
            }
            if pl == "my" && prefix_words.is_empty() {
                break;
            }
            prefix_words.push(prev.raw.as_str());
        }

        if !prefix_words.is_empty() {
            prefix_words.reverse();
            let combined = format!("{} {}", prefix_words.join(" "), strip_delimiters(&tok.raw));
            // Replace the truncated single-word FileName/FilePath with the full multi-word filename
            // while keeping it at the front of entities!
            out.retain(|e| {
                !((e.kind == EntityKind::FileName || e.kind == EntityKind::FilePath)
                    && e.raw_value == strip_delimiters(&tok.raw))
            });
            out.insert(
                0,
                ExtractedEntity {
                    kind: EntityKind::FilePath,
                    raw_span: None,
                    raw_value: combined.clone(),
                    normalized_value: combined.clone(),
                    typed_value: Some(EntityValue::Text(combined.clone())),
                    confidence: ConfidenceScore::clamped(0.93),
                    source: EntitySource::DeterministicRule,
                },
            );
            out.insert(
                0,
                ExtractedEntity {
                    kind: EntityKind::FileName,
                    raw_span: None,
                    raw_value: combined.clone(),
                    normalized_value: combined.clone(),
                    typed_value: Some(EntityValue::Text(combined)),
                    confidence: ConfidenceScore::clamped(0.94),
                    source: EntitySource::DeterministicRule,
                },
            );
            return;
        }
    }
}

fn looks_like_file_with_extension(raw: &str) -> bool {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    if let Some((stem, ext)) = base.rsplit_once('.') {
        !stem.is_empty()
            && !ext.is_empty()
            && ext.len() <= 6
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
    } else {
        false
    }
}

fn extract_drive_letters(request: &NormalizedRequest, lower: &str, out: &mut Vec<ExtractedEntity>) {
    if out.iter().any(|e| e.kind == EntityKind::DriveLetter) {
        return;
    }

    let words: Vec<&str> = request.tokens.iter().map(String::as_str).collect();
    for pair in words.windows(2) {
        let prev = pair[0].to_lowercase();
        let next = pair[1].trim_matches(['.', ',', ':', '\\', '/']);
        if (prev == "drive" || prev == "درایو")
            && next.len() == 1
            && let Some(ch) = next.chars().next()
            && ch.is_ascii_alphabetic()
        {
            let upper = ch.to_ascii_uppercase();
            out.push(ExtractedEntity {
                kind: EntityKind::DriveLetter,
                raw_span: None,
                raw_value: format!("{} {}", pair[0], pair[1]),
                normalized_value: format!("{upper}:\\"),
                typed_value: Some(EntityValue::Drive(upper)),
                confidence: ConfidenceScore::clamped(0.95),
                source: EntitySource::DeterministicRule,
            });
            return;
        }
    }

    // Handle Persian letter name for common drives ("درایو دی" -> D, "درایو سی" -> C)
    if contains_phrase_boundary(lower, "درایو دی") {
        out.push(ExtractedEntity {
            kind: EntityKind::DriveLetter,
            raw_span: None,
            raw_value: "درایو دی".to_owned(),
            normalized_value: "D:\\".to_owned(),
            typed_value: Some(EntityValue::Drive('D')),
            confidence: ConfidenceScore::clamped(0.90),
            source: EntitySource::SynonymMap,
        });
    } else if contains_phrase_boundary(lower, "درایو سی") {
        out.push(ExtractedEntity {
            kind: EntityKind::DriveLetter,
            raw_span: None,
            raw_value: "درایو سی".to_owned(),
            normalized_value: "C:\\".to_owned(),
            typed_value: Some(EntityValue::Drive('C')),
            confidence: ConfidenceScore::clamped(0.90),
            source: EntitySource::SynonymMap,
        });
    }
}

fn extract_known_directories(
    lower: &str,
    synonyms: &SynonymRegistry,
    out: &mut Vec<ExtractedEntity>,
) {
    if let Some((canonical, matched)) = synonyms.resolve_known_directory(lower) {
        // Avoid colliding with "دانلود و نصب" (download & install)
        if canonical == "downloads"
            && (contains_phrase_boundary(lower, "نصب")
                || contains_phrase_boundary(lower, "install"))
            && !contains_phrase_boundary(lower, "پوشه دانلود")
            && !contains_phrase_boundary(lower, "downloads")
        {
            return;
        }
        out.push(ExtractedEntity {
            kind: EntityKind::DirectoryPath,
            raw_span: None,
            raw_value: matched.to_owned(),
            normalized_value: format!("known:{canonical}"),
            typed_value: Some(EntityValue::Text(format!("known:{canonical}"))),
            confidence: ConfidenceScore::clamped(0.94),
            source: EntitySource::SynonymMap,
        });
    }
}

fn extract_file_extensions(
    request: &NormalizedRequest,
    lower: &str,
    synonyms: &SynonymRegistry,
    out: &mut Vec<ExtractedEntity>,
) {
    // Explicit `.ext` tokens
    for tok in &request.rich_tokens {
        if tok.kind == TokenKind::FileExtension {
            let ext = tok.normalized.trim_start_matches('.').to_owned();
            out.push(ExtractedEntity {
                kind: EntityKind::FileExtension,
                raw_span: Some(tok.span),
                raw_value: tok.raw.clone(),
                normalized_value: ext.clone(),
                typed_value: Some(EntityValue::Extension(ext)),
                confidence: ConfidenceScore::clamped(0.96),
                source: EntitySource::LiteralSpan,
            });
            return;
        }
    }

    // Wildcard patterns like `*.pdf`
    for tok in &request.tokens {
        let t = tok.trim_matches(['.', ',', ';', '?', '!']);
        if let Some(ext) = t.strip_prefix("*.")
            && !ext.is_empty()
            && ext.len() <= 6
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
        {
            let ext_lower = ext.to_ascii_lowercase();
            out.push(ExtractedEntity {
                kind: EntityKind::FileExtension,
                raw_span: None,
                raw_value: t.to_owned(),
                normalized_value: ext_lower.clone(),
                typed_value: Some(EntityValue::Extension(ext_lower)),
                confidence: ConfidenceScore::clamped(0.96),
                source: EntitySource::DeterministicRule,
            });
            return;
        }
    }

    // Known extension aliases (only when not merely part of an already-extracted filename)
    let has_specific_file = out.iter().any(|e| e.kind == EntityKind::FileName);
    if !has_specific_file {
        let active_compress_verb = lower.contains("فشرده کن")
            || lower.contains("فشرده‌سازی")
            || lower.contains("فشرده سازی")
            || lower.contains("فشرده‌اش")
            || lower.contains("از حالت فشرده خارج");

        // Persian/English Python script file search (`CHL-FA-072`)
        let has_file_or_script_noun = contains_phrase_boundary(lower, "فایل")
            || contains_phrase_boundary(lower, "فایل\u{200c}های")
            || contains_phrase_boundary(lower, "فایل های")
            || contains_phrase_boundary(lower, "files")
            || contains_phrase_boundary(lower, "file")
            || contains_phrase_boundary(lower, "scripts")
            || contains_phrase_boundary(lower, "script")
            || contains_phrase_boundary(lower, "اسکریپت");
        let has_app_verb = contains_phrase_boundary(lower, "نصب")
            || contains_phrase_boundary(lower, "install")
            || contains_phrase_boundary(lower, "uninstall")
            || contains_phrase_boundary(lower, "open")
            || contains_phrase_boundary(lower, "launch")
            || contains_phrase_boundary(lower, "باز کن");
        if (contains_phrase_boundary(lower, "پایتون") || contains_phrase_boundary(lower, "python"))
            && has_file_or_script_noun
            && !has_app_verb
        {
            out.push(ExtractedEntity {
                kind: EntityKind::FileExtension,
                raw_span: None,
                raw_value: if contains_phrase_boundary(lower, "پایتون") {
                    "پایتون".to_owned()
                } else {
                    "python".to_owned()
                },
                normalized_value: "py".to_owned(),
                typed_value: Some(EntityValue::Extension("py".to_owned())),
                confidence: ConfidenceScore::clamped(0.93),
                source: EntitySource::SynonymMap,
            });
            return;
        }

        if let Some((ext, matched)) = synonyms.resolve_file_extension(lower)
            && !(ext == "zip" && matched == "فشرده" && active_compress_verb)
        {
            out.push(ExtractedEntity {
                kind: EntityKind::FileExtension,
                raw_span: None,
                raw_value: matched.to_owned(),
                normalized_value: ext.to_owned(),
                typed_value: Some(EntityValue::Extension(ext.to_owned())),
                confidence: ConfidenceScore::clamped(0.93),
                source: EntitySource::SynonymMap,
            });
            return;
        }

        // Generic image/photo file-type filter (`P7-MST-048`), keeping folder name `پوشه تصاویر` distinct!
        let generic_image_phrases = [
            "فایل\u{200c}های عکس",
            "فایل های عکس",
            "فایل عکس",
            "فایل\u{200c}های تصویر",
            "فایل های تصویر",
            "فایل تصویر",
            "فایل\u{200c}های تصویری",
            "فایل های تصویری",
            "عکس\u{200c}های",
            "عکس های",
            "image files",
            "image file",
            "photo files",
            "photo file",
            "picture files",
            "all images",
            "find images",
            "find photos",
            "all photos",
        ];
        if let Some(hit) = generic_image_phrases
            .iter()
            .find(|p| contains_phrase_boundary(lower, p) || lower.contains(*p))
        {
            out.push(ExtractedEntity {
                kind: EntityKind::FileExtension,
                raw_span: None,
                raw_value: (*hit).to_owned(),
                normalized_value: "image".to_owned(),
                typed_value: Some(EntityValue::Extension("image".to_owned())),
                confidence: ConfidenceScore::clamped(0.92),
                source: EntitySource::SynonymMap,
            });
        }
    }
}

fn extract_file_sizes(request: &NormalizedRequest, lower: &str, out: &mut Vec<ExtractedEntity>) {
    let words: Vec<String> = request
        .tokens
        .iter()
        .map(|t| t.trim_matches(['.', ',', ';', '?']).to_lowercase())
        .collect();

    for (idx, word) in words.iter().enumerate() {
        // Attached form like `50mb`, `2gb`, `500kb`
        if let Some((num, mult)) = parse_attached_size(word) {
            let bytes = num.saturating_mul(mult);
            out.push(ExtractedEntity {
                kind: EntityKind::FileSize,
                raw_span: None,
                raw_value: word.clone(),
                normalized_value: bytes.to_string(),
                typed_value: Some(EntityValue::ByteSize(bytes)),
                confidence: ConfidenceScore::clamped(0.95),
                source: EntitySource::DeterministicRule,
            });
            return;
        }

        // Separated form like `100 MB`, `500 مگابایت`, or written numerals `یک گیگابایت` / `two gb` (`CHL-FA-043`)
        if let Some(num) = word
            .parse::<u64>()
            .ok()
            .or_else(|| parse_written_numeral(word))
            && let Some(unit) = words.get(idx + 1)
            && let Some(mult) = size_unit_multiplier(unit)
        {
            let bytes = num.saturating_mul(mult);
            out.push(ExtractedEntity {
                kind: EntityKind::FileSize,
                raw_span: None,
                raw_value: format!("{word} {unit}"),
                normalized_value: bytes.to_string(),
                typed_value: Some(EntityValue::ByteSize(bytes)),
                confidence: ConfidenceScore::clamped(0.95),
                source: EntitySource::DeterministicRule,
            });
            return;
        }
    }

    // Qualitative "large files" / "فایل‌های بزرگ" / "فایل‌های حجیم" indicator
    if contains_phrase_boundary(lower, "large files")
        || contains_phrase_boundary(lower, "large size")
        || contains_phrase_boundary(lower, "فایل\u{200c}های بزرگ")
        || contains_phrase_boundary(lower, "فایل های بزرگ")
        || contains_phrase_boundary(lower, "فایل\u{200c}های حجیم")
        || contains_phrase_boundary(lower, "فایل های حجیم")
        || lower.contains("حجم زیادی")
    {
        out.push(ExtractedEntity {
            kind: EntityKind::FileSize,
            raw_span: None,
            raw_value: "large".to_owned(),
            normalized_value: "large".to_owned(),
            typed_value: Some(EntityValue::Text("large".to_owned())),
            confidence: ConfidenceScore::clamped(0.85),
            source: EntitySource::DeterministicRule,
        });
    }
}

fn parse_written_numeral(word: &str) -> Option<u64> {
    match word {
        "یک" | "یه" | "one" => Some(1),
        "دو" | "two" => Some(2),
        "سه" | "three" => Some(3),
        "چهار" | "four" => Some(4),
        "پنج" | "five" => Some(5),
        "ده" | "ten" => Some(10),
        "بیست" | "twenty" => Some(20),
        "پنجاه" | "fifty" => Some(50),
        "صد" | "hundred" => Some(100),
        _ => None,
    }
}

fn parse_attached_size(word: &str) -> Option<(u64, u64)> {
    let split_idx = word.find(|c: char| !c.is_ascii_digit())?;
    if split_idx == 0 {
        return None;
    }
    let num: u64 = word[..split_idx].parse().ok()?;
    let mult = size_unit_multiplier(&word[split_idx..])?;
    Some((num, mult))
}

fn size_unit_multiplier(unit: &str) -> Option<u64> {
    match unit {
        "b" | "bytes" | "بایت" => Some(1),
        "kb" | "kib" | "کیلوبایت" => Some(1024),
        "mb" | "mib" | "مگابایت" => Some(1024 * 1024),
        "gb" | "gib" | "گیگابایت" => Some(1024 * 1024 * 1024),
        _ => None,
    }
}

fn extract_date_constraints(lower: &str, out: &mut Vec<ExtractedEntity>) {
    let patterns = [
        ("today", "today"),
        ("امروز", "today"),
        ("yesterday", "yesterday"),
        ("دیروز", "yesterday"),
        ("last 7 days", "last_7_days"),
        ("last week", "last_7_days"),
        ("هفته گذشته", "last_7_days"),
        ("7 روز اخیر", "last_7_days"),
        ("last 30 days", "last_30_days"),
        ("ماه گذشته", "last_30_days"),
    ];
    for (pat, canonical) in patterns {
        if contains_phrase_boundary(lower, pat) {
            out.push(ExtractedEntity {
                kind: EntityKind::DateTimeConstraint,
                raw_span: None,
                raw_value: pat.to_owned(),
                normalized_value: canonical.to_owned(),
                typed_value: Some(EntityValue::Text(canonical.to_owned())),
                confidence: ConfidenceScore::clamped(0.92),
                source: EntitySource::DeterministicRule,
            });
            return;
        }
    }
}

fn extract_sort_specs(lower: &str, synonyms: &SynonymRegistry, out: &mut Vec<ExtractedEntity>) {
    if let Some((field, matched)) = synonyms.resolve_sort_field(lower) {
        // Avoid tagging "file size of X" / "how big is X" (metadata query) as a sort field unless sorting/ranking is implied
        let is_metadata_size = (contains_phrase_boundary(lower, "size of")
            || contains_phrase_boundary(lower, "how big is")
            || contains_phrase_boundary(lower, "how large is")
            || contains_phrase_boundary(lower, "حجم فایل")
            || contains_phrase_boundary(lower, "اندازه فایل"))
            && !contains_phrase_boundary(lower, "sort")
            && !contains_phrase_boundary(lower, "order")
            && !contains_phrase_boundary(lower, "مرتب")
            && !contains_phrase_boundary(lower, "largest")
            && !lower.contains("بزرگ");

        // Avoid tagging "named X" / "به نام X" / "به اسم X" (folder/file naming) as SortField::Name!
        let is_naming_clause = field == "name"
            && (contains_phrase_boundary(lower, "named")
                || contains_phrase_boundary(lower, "called")
                || contains_phrase_boundary(lower, "به نام")
                || contains_phrase_boundary(lower, "به اسم")
                || contains_phrase_boundary(lower, "با نام")
                || contains_phrase_boundary(lower, "بنام")
                || contains_phrase_boundary(lower, "نام سیستم"))
            && !contains_phrase_boundary(lower, "sort")
            && !contains_phrase_boundary(lower, "order")
            && !contains_phrase_boundary(lower, "مرتب");

        if !is_metadata_size && !is_naming_clause {
            out.push(ExtractedEntity {
                kind: EntityKind::SortField,
                raw_span: None,
                raw_value: matched.to_owned(),
                normalized_value: field.to_owned(),
                typed_value: Some(EntityValue::Text(field.to_owned())),
                confidence: ConfidenceScore::clamped(0.94),
                source: EntitySource::SynonymMap,
            });

            let direction = if contains_phrase_boundary(lower, "smallest")
                || contains_phrase_boundary(lower, "oldest")
                || contains_phrase_boundary(lower, "ascending")
                || contains_phrase_boundary(lower, "صعودی")
                || lower.contains("کوچک")
                || lower.contains("قدیمی")
                || field == "name"
            {
                "ascending"
            } else {
                "descending"
            };
            out.push(ExtractedEntity {
                kind: EntityKind::SortDirection,
                raw_span: None,
                raw_value: direction.to_owned(),
                normalized_value: direction.to_owned(),
                typed_value: Some(EntityValue::Text(direction.to_owned())),
                confidence: ConfidenceScore::clamped(0.90),
                source: EntitySource::DeterministicRule,
            });
        }
    }
}

fn extract_result_limit(request: &NormalizedRequest, lower: &str, out: &mut Vec<ExtractedEntity>) {
    let words: Vec<String> = request
        .tokens
        .iter()
        .map(|t| t.trim_matches(['.', ',', ';', '?']).to_lowercase())
        .collect();

    for (idx, word) in words.iter().enumerate() {
        if matches!(word.as_str(), "top" | "first" | "limit")
            && let Some(next) = words.get(idx + 1)
            && let Ok(n) = next.parse::<i64>()
            && (1..=1000).contains(&n)
        {
            out.push(ExtractedEntity {
                kind: EntityKind::ResultLimit,
                raw_span: None,
                raw_value: format!("{word} {next}"),
                normalized_value: n.to_string(),
                typed_value: Some(EntityValue::Integer(n)),
                confidence: ConfidenceScore::clamped(0.94),
                source: EntitySource::DeterministicRule,
            });
            return;
        }
        // Persian / English leading count pattern: "5 فایل بزرگ‌تر ...", "10 فایل اول", "5 largest files"
        if let Ok(n) = word.parse::<i64>()
            && (1..=1000).contains(&n)
            && words
                .get(idx + 1)
                .is_none_or(|u| size_unit_multiplier(u).is_none())
        {
            let next_is_item = words.get(idx + 1).is_some_and(|w| {
                matches!(
                    w.as_str(),
                    "فایل"
                        | "فایل‌های"
                        | "فایلهای"
                        | "تا"
                        | "مورد"
                        | "files"
                        | "largest"
                        | "biggest"
                )
            });
            let has_ranking_context = next_is_item
                || contains_phrase_boundary(lower, "اول")
                || contains_phrase_boundary(lower, "تا")
                || contains_phrase_boundary(lower, "largest")
                || lower.contains("بزرگ")
                || lower.contains("سنگین");
            if has_ranking_context {
                out.push(ExtractedEntity {
                    kind: EntityKind::ResultLimit,
                    raw_span: None,
                    raw_value: word.clone(),
                    normalized_value: n.to_string(),
                    typed_value: Some(EntityValue::Integer(n)),
                    confidence: ConfidenceScore::clamped(0.90),
                    source: EntitySource::DeterministicRule,
                });
                return;
            }
        }
    }
}

fn extract_process_entities(
    request: &NormalizedRequest,
    lower: &str,
    out: &mut Vec<ExtractedEntity>,
) {
    let words: Vec<String> = request
        .tokens
        .iter()
        .map(|t| t.trim_matches(['.', ',', ';', '?']).to_lowercase())
        .collect();
    for pair in words.windows(2) {
        if pair[0] == "pid"
            && let Ok(pid) = pair[1].parse::<i64>()
            && pid > 0
        {
            out.push(ExtractedEntity {
                kind: EntityKind::ProcessId,
                raw_span: None,
                raw_value: format!("pid {}", pair[1]),
                normalized_value: pid.to_string(),
                typed_value: Some(EntityValue::Integer(pid)),
                confidence: ConfidenceScore::clamped(0.96),
                source: EntitySource::DeterministicRule,
            });
        }
        if (pair[0] == "process" || pair[0] == "فرایند")
            && !matches!(pair[1].as_str(), "list" | "running" | "های" | "در" | "را")
            && !contains_phrase_boundary(lower, "running processes")
        {
            out.push(ExtractedEntity {
                kind: EntityKind::ProcessName,
                raw_span: None,
                raw_value: pair[1].clone(),
                normalized_value: pair[1].clone(),
                typed_value: Some(EntityValue::Text(pair[1].clone())),
                confidence: ConfidenceScore::clamped(0.86),
                source: EntitySource::DeterministicRule,
            });
        }
    }
}

fn extract_application_and_package(
    request: &NormalizedRequest,
    lower: &str,
    synonyms: &SynonymRegistry,
    out: &mut Vec<ExtractedEntity>,
) {
    // Guard: if the user explicitly says "open the Documents folder" / "open folder X",
    // OR is searching for Python files (`فایل‌های پایتون`, `python scripts`), do NOT extract an ApplicationName!
    let is_folder_open = (contains_phrase_boundary(lower, "folder")
        || contains_phrase_boundary(lower, "directory")
        || contains_phrase_boundary(lower, "subdirectory")
        || contains_phrase_boundary(lower, "subfolder")
        || contains_phrase_boundary(lower, "پوشه")
        || contains_phrase_boundary(lower, "فولدر")
        || contains_phrase_boundary(lower, "زیرپوشه"))
        && !contains_phrase_boundary(lower, "install")
        && !contains_phrase_boundary(lower, "uninstall")
        && !contains_phrase_boundary(lower, "نصب");
    let is_script_file_search = (contains_phrase_boundary(lower, "فایل")
        || contains_phrase_boundary(lower, "فایل\u{200c}های")
        || contains_phrase_boundary(lower, "فایل های")
        || contains_phrase_boundary(lower, "files")
        || contains_phrase_boundary(lower, "scripts")
        || contains_phrase_boundary(lower, "اسکریپت"))
        && !contains_phrase_boundary(lower, "install")
        && !contains_phrase_boundary(lower, "uninstall")
        && !contains_phrase_boundary(lower, "نصب")
        && !contains_phrase_boundary(lower, "open")
        && !contains_phrase_boundary(lower, "launch")
        && !contains_phrase_boundary(lower, "باز کن");

    if !is_folder_open
        && !is_script_file_search
        && let Some((canonical, matched)) = synonyms.resolve_application(lower)
    {
        out.push(ExtractedEntity {
            kind: EntityKind::ApplicationName,
            raw_span: None,
            raw_value: matched.to_owned(),
            normalized_value: canonical.to_owned(),
            typed_value: Some(EntityValue::Text(canonical.to_owned())),
            confidence: ConfidenceScore::clamped(0.96),
            source: EntitySource::SynonymMap,
        });
        out.push(ExtractedEntity {
            kind: EntityKind::PackageReference,
            raw_span: None,
            raw_value: matched.to_owned(),
            normalized_value: canonical.to_owned(),
            typed_value: Some(EntityValue::Text(canonical.to_owned())),
            confidence: ConfidenceScore::clamped(0.94),
            source: EntitySource::SynonymMap,
        });
        return;
    }

    if is_folder_open {
        return;
    }

    let raw_words: Vec<&str> = request
        .normalized_text
        .split_whitespace()
        .map(|w| w.trim_matches(['.', ',', ';', '?', '!', '"', '\'', '«', '»', '`']))
        .filter(|w| !w.is_empty())
        .collect();

    // Contextual named application: "open the application named App" / "برنامه به نام Foo را باز کن"
    for (idx, &word) in raw_words.iter().enumerate() {
        let wl = word.to_lowercase();
        let next_idx = if matches!(wl.as_str(), "named" | "called" | "بنام" | "باسم")
            && idx + 1 < raw_words.len()
        {
            Some(idx + 1)
        } else if matches!(wl.as_str(), "به" | "با")
            && idx + 2 < raw_words.len()
            && matches!(raw_words[idx + 1].to_lowercase().as_str(), "نام" | "اسم")
        {
            Some(idx + 2)
        } else {
            None
        };

        if let Some(t_idx) = next_idx {
            let has_app_verb = contains_phrase_boundary(lower, "open")
                || contains_phrase_boundary(lower, "launch")
                || contains_phrase_boundary(lower, "install")
                || contains_phrase_boundary(lower, "uninstall")
                || contains_phrase_boundary(lower, "باز کن")
                || contains_phrase_boundary(lower, "نصب");
            if has_app_verb {
                let candidate = raw_words[t_idx];
                let cand_lower = candidate.to_lowercase();
                if !looks_like_explicit_filesystem_path(candidate)
                    && !looks_like_file_with_extension(candidate)
                {
                    push_app_and_package(candidate, &cand_lower, 0.88, out);
                    return;
                }
            }
        }
    }

    // Fallback literal extraction after explicit open/launch/install/uninstall verbs OR Persian `پکیج <pkg>` / `بسته <pkg>`
    for (idx, &word) in raw_words.iter().enumerate() {
        let w_lower = word.to_lowercase();
        let is_trigger = matches!(
            w_lower.as_str(),
            "open" | "launch" | "start" | "install" | "uninstall" | "نصب" | "پکیج" | "بسته"
        );
        if is_trigger && let Some(&candidate) = raw_words.get(idx + 1) {
            let cand_lower = candidate.to_lowercase();
            // Strictly reject generic stop-words (`the`, `a`, `an`, `app`, `application`, `program`, `یک`, `برنامه`, etc.)
            if !is_generic_app_stopword(&cand_lower)
                && !looks_like_explicit_filesystem_path(candidate)
                && !looks_like_file_with_extension(candidate)
            {
                push_app_and_package(candidate, &cand_lower, 0.84, out);
                return;
            }
        }
    }
}

fn push_app_and_package(raw: &str, normalized: &str, conf: f32, out: &mut Vec<ExtractedEntity>) {
    out.push(ExtractedEntity {
        kind: EntityKind::ApplicationName,
        raw_span: None,
        raw_value: raw.to_owned(),
        normalized_value: normalized.to_owned(),
        typed_value: Some(EntityValue::Text(normalized.to_owned())),
        confidence: ConfidenceScore::clamped(conf),
        source: EntitySource::DeterministicRule,
    });
    out.push(ExtractedEntity {
        kind: EntityKind::PackageReference,
        raw_span: None,
        raw_value: raw.to_owned(),
        normalized_value: normalized.to_owned(),
        typed_value: Some(EntityValue::Text(normalized.to_owned())),
        confidence: ConfidenceScore::clamped(conf),
        source: EntitySource::DeterministicRule,
    });
}

/// Captures named destination folder tokens like `to Archive`, `to "Project Archives"`,
/// `to 'Project Archives'`, `به پوشه "آرشیو پروژه"`, `به پوشه Archive`, or `به Archive`
/// (when guarded by a transfer/copy/move verb and excluding Persian idiomatic uses like
/// `به نام`, `به اسم`, `به جاش`, `به طور`, `به کوچک`).
///
/// Uses `rich_tokens` so quoted multi-word paths and Windows paths preserve spaces and
/// NEVER retain outer quotation delimiters (`SBX-DEF-01` & `P75-REV-17` fix).
fn extract_destination_folder_after_preposition(
    request: &NormalizedRequest,
    synonyms: &SynonymRegistry,
    out: &mut Vec<ExtractedEntity>,
) {
    let has_explicit_non_known_dir = out
        .iter()
        .any(|e| e.kind == EntityKind::DirectoryPath && !e.normalized_value.starts_with("known:"));
    if has_explicit_non_known_dir {
        return;
    }

    let lower = request.normalized_text.to_lowercase();
    let has_transfer_verb = contains_phrase_boundary(&lower, "کپی")
        || contains_phrase_boundary(&lower, "منتقل")
        || contains_phrase_boundary(&lower, "جابجا")
        || contains_phrase_boundary(&lower, "جابه‌جا")
        || contains_phrase_boundary(&lower, "انتقال")
        || contains_phrase_boundary(&lower, "ببر")
        || contains_phrase_boundary(&lower, "رونوشت")
        || contains_phrase_boundary(&lower, "copy")
        || contains_phrase_boundary(&lower, "move")
        || contains_phrase_boundary(&lower, "relocate")
        || contains_phrase_boundary(&lower, "transfer")
        || contains_phrase_boundary(&lower, "clone")
        || contains_phrase_boundary(&lower, "duplicate");

    let rtoks: Vec<&Token> = request
        .rich_tokens
        .iter()
        .filter(|t| t.kind != TokenKind::Punctuation)
        .collect();

    for (idx, tok) in rtoks.iter().enumerate() {
        let wl = tok.normalized.to_lowercase();
        let is_standard_prep = matches!(
            wl.as_str(),
            "to" | "into" | "پوشه" | "فولدر" | "folder" | "directory" | "داخل"
        );
        let is_guarded_persian_be = wl == "به" && has_transfer_verb;
        if (is_standard_prep || is_guarded_persian_be)
            && let Some(next_tok) = rtoks.get(idx + 1)
        {
            // Guard Persian `به` against non-destination idioms (`به نام`, `به جاش`, `به طور`, `به کوچک`, etc.)
            let raw_next_low = next_tok.normalized.to_lowercase();
            if is_guarded_persian_be
                && matches!(
                    raw_next_low.as_str(),
                    "نام"
                        | "اسم"
                        | "جاش"
                        | "جای"
                        | "بجاش"
                        | "طور"
                        | "صورت"
                        | "اندازه"
                        | "حجم"
                        | "تاریخ"
                        | "ترتیب"
                        | "اساس"
                        | "کوچک"
                        | "بزرگ"
                        | "خاطر"
                        | "دلیل"
                        | "تعداد"
                )
            {
                continue;
            }

            // Skip optional filler ("to the folder X" / "to the old folder X")
            let mut target_idx = idx + 1;
            let mut skipped = 0usize;
            while target_idx < rtoks.len() && skipped < 3 {
                let cand = rtoks[target_idx];
                if cand.kind == TokenKind::QuotedText {
                    break;
                }
                let n_low = cand.normalized.to_lowercase();
                if matches!(
                    n_low.as_str(),
                    "the" | "a" | "an" | "my" | "folder" | "directory" | "پوشه" | "فولدر"
                ) || is_descriptive_folder_adjective(&n_low)
                {
                    target_idx += 1;
                    skipped += 1;
                } else {
                    break;
                }
            }
            let Some(target_tok) = rtoks.get(target_idx).copied() else {
                continue;
            };

            let clean = strip_delimiters(&target_tok.raw).trim();
            let cl = clean.to_lowercase();
            let is_quoted = target_tok.kind == TokenKind::QuotedText;
            let already_known = synonyms
                .resolve_known_directory(&cl)
                .is_some_and(|(_, m)| m.eq_ignore_ascii_case(clean))
                || out.iter().any(|e| {
                    e.kind == EntityKind::DirectoryPath
                        && e.normalized_value.starts_with("known:")
                        && (e.raw_value.eq_ignore_ascii_case(clean)
                            || e.normalized_value
                                .strip_prefix("known:")
                                .is_some_and(|k| k.eq_ignore_ascii_case(clean)))
                });

            let followed_by_light_verb = rtoks
                .get(target_idx + 1)
                .is_some_and(|nt| is_persian_light_verb_auxiliary(&nt.normalized.to_lowercase()));
            if !clean.is_empty()
                && !already_known
                && !looks_like_file_with_extension(clean)
                && (is_quoted
                    || (!is_generic_directory_stopword(&cl)
                        && !is_descriptive_folder_adjective(&cl)
                        && !is_ambiguous_unquoted_directory_word(&cl)
                        && !followed_by_light_verb))
            {
                push_directory_entity(clean, Some(target_tok.span), out);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BilingualNormalizer;
    use command_core::ports::TextNormalizer;
    use command_core::{RequestSource, UserRequest};

    #[test]
    fn extracts_bilingual_entities_for_all_prompt_examples()
    -> Result<(), Box<dyn std::error::Error>> {
        let normalizer = BilingualNormalizer::new();
        let synonyms = SynonymRegistry::built_in()?;

        let req1 = UserRequest::new(
            "تمام فایل‌های PDF موجود در درایو D را پیدا کن.",
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let e1 = extract_entities(&normalizer.normalize(&req1), &synonyms);
        assert!(
            e1.iter()
                .any(|e| e.kind == EntityKind::FileExtension && e.normalized_value == "pdf")
        );
        assert!(
            e1.iter()
                .any(|e| e.kind == EntityKind::DriveLetter && e.normalized_value == "D:\\")
        );

        let req2 = UserRequest::new(
            "فایل‌های بزرگ پوشه دانلود را بر اساس حجم مرتب کن.",
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let e2 = extract_entities(&normalizer.normalize(&req2), &synonyms);
        assert!(e2.iter().any(|e| e.kind == EntityKind::DirectoryPath
            && e2.iter().any(|d| d.normalized_value == "known:downloads")));
        assert!(
            e2.iter()
                .any(|e| e.kind == EntityKind::SortField && e.normalized_value == "size")
        );
        assert!(
            e2.iter()
                .any(|e| e.kind == EntityKind::SortDirection && e.normalized_value == "descending")
        );

        let req3 = UserRequest::new("نصب فایرفاکس", RequestSource::TestHarness, None, None)?;
        let e3 = extract_entities(&normalizer.normalize(&req3), &synonyms);
        assert!(
            e3.iter()
                .any(|e| e.kind == EntityKind::PackageReference && e.normalized_value == "firefox")
        );

        Ok(())
    }

    #[test]
    fn fixes_phase6_entity_defects_quotes_stopwords_backticks_and_persian_names()
    -> Result<(), Box<dyn std::error::Error>> {
        let normalizer = BilingualNormalizer::new();
        let synonyms = SynonymRegistry::built_in()?;

        // SBX-DEF-01: Quoted Windows destination strips outer quotes cleanly
        let q_win = UserRequest::new(
            r#"Copy "C:\Temp\report.txt" to "C:\Temp\Archive"."#,
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let eq = extract_entities(&normalizer.normalize(&q_win), &synonyms);
        assert!(
            eq.iter()
                .any(|e| e.kind == EntityKind::DirectoryPath
                    && e.normalized_value == r"C:\Temp\Archive"),
            "expected clean unquoted destination path, got {eq:?}"
        );

        // ENT-024: Multi-word quoted folder name
        let mw = UserRequest::new(
            r#"Create a folder named "2026 Financial Reports"."#,
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let emw = extract_entities(&normalizer.normalize(&mw), &synonyms);
        assert!(
            emw.iter().any(|e| e.kind == EntityKind::DirectoryPath
                && e.normalized_value == "./2026 Financial Reports"),
            "expected multi-word folder, got {emw:?}"
        );

        // Multi-word quoted Persian destination
        let fa_dst = UserRequest::new(
            "فایل report.txt را به پوشه \"آرشیو پروژه\" منتقل کن",
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let efa = extract_entities(&normalizer.normalize(&fa_dst), &synonyms);
        assert!(
            efa.iter()
                .any(|e| e.kind == EntityKind::DirectoryPath
                    && e.normalized_value == "./آرشیو پروژه"),
            "expected Persian multi-word dest, got {efa:?}"
        );

        // Generic stop-word leakage blocked, contextual "named App" allowed
        for vague in [
            "Open the application.",
            "Install an app.",
            "Uninstall the program.",
            "یک پوشه بساز",
        ] {
            let r = UserRequest::new(vague, RequestSource::TestHarness, None, None)?;
            let es = extract_entities(&normalizer.normalize(&r), &synonyms);
            assert!(
                !es.iter().any(|e| matches!(
                    e.kind,
                    EntityKind::ApplicationName
                        | EntityKind::PackageReference
                        | EntityKind::DirectoryPath
                )),
                "stopword leaked for `{vague}`: {es:?}"
            );
        }

        let named_app = UserRequest::new(
            "open the application named App",
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let ena = extract_entities(&normalizer.normalize(&named_app), &synonyms);
        assert!(
            ena.iter()
                .any(|e| e.kind == EntityKind::ApplicationName && e.normalized_value == "app")
        );

        // Backtick-delimited Windows path (UNI-N06)
        let bt = UserRequest::new(
            "فایل `C:\\Users\\Farzad\\report.pdf` را مشخصاتش را نشان بده",
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let ebt = extract_entities(&normalizer.normalize(&bt), &synonyms);
        assert!(
            ebt.iter().any(|e| e.kind == EntityKind::FilePath
                && e.normalized_value == r"C:\Users\Farzad\report.pdf"),
            "expected backtick FilePath, got {ebt:?}"
        );

        // Leading Persian count (ENT-023)
        let cnt = UserRequest::new(
            "۵ فایل بزرگ‌تر پوشه دانلود را بر اساس حجم مرتب کن",
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let ecnt = extract_entities(&normalizer.normalize(&cnt), &synonyms);
        assert!(
            ecnt.iter()
                .any(|e| e.kind == EntityKind::ResultLimit && e.normalized_value == "5"),
            "expected ResultLimit=5, got {ecnt:?}"
        );

        // Unquoted multi-word filename (ENT-007)
        let umw = UserRequest::new(
            "Copy my project file.docx to ./Archive.",
            RequestSource::TestHarness,
            None,
            None,
        )?;
        let eumw = extract_entities(&normalizer.normalize(&umw), &synonyms);
        assert!(
            eumw.iter()
                .any(|e| e.kind == EntityKind::FileName
                    && e.normalized_value == "my project file.docx"),
            "expected multi-word filename, got {eumw:?}"
        );

        Ok(())
    }
}
