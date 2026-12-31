//! Deterministic Bilingual Clause Segmentation, Negation Scope Analysis,
//! and Explanatory-vs-Execution Modality Classification.
//!
//! Safety invariants:
//! - Negation is evaluated per clause, never merely as a blind sentence-wide flag.
//! - Purely negated requests (e.g. `"Do not delete report.pdf"`, `"فایل report.pdf رو حذف نکن"`)
//!   NEVER produce an affirmative action proposal.
//! - Ambiguous or contradictory negation (`"Delete report.pdf but do not delete report.pdf"`)
//!   fails closed with `ClauseResolution::AmbiguousNegation` (0 executable steps).
//! - Mixed affirmative + negated clauses preserve the affirmative clause while recording
//!   every literal target mentioned in negated clauses inside `excluded_negated_targets`.
//! - Informational/explanatory questions (`"How do I create a folder?"`, `"توضیح بده ..."`)
//!   return `ClauseResolution::ExplanatoryNonExecutable` while allowing legitimate system/file
//!   state queries (`"What are my computer specifications?"`, `"How big is report.pdf?"`).

use command_core::{
    AnalyzedClause, ClauseAnalysis, ClauseConnector, ClausePolarity, ClauseResolution,
    NormalizedRequest,
};

use crate::registry::contains_phrase_boundary;

/// Analyzes a `NormalizedRequest` into explanatory disposition, segmented clauses,
/// clause-level polarity, excluded negated targets, and anaphoric carry-over targets.
#[must_use]
pub fn analyze_clauses(request: &NormalizedRequest) -> ClauseAnalysis {
    let text = request.normalized_text.trim();
    let lower = text.to_lowercase();

    // 1. Check explanatory / informational / how-to / comparison modality first.
    if is_explanatory_or_informational(&lower) {
        return ClauseAnalysis {
            resolution: ClauseResolution::ExplanatoryNonExecutable {
                reason: "request is informational, explanatory, or comparative rather than an OS execution command".to_owned(),
            },
            clauses: vec![AnalyzedClause {
                text: text.to_owned(),
                polarity: ClausePolarity::Affirmative,
                negation_markers: Vec::new(),
                connector_before: None,
            }],
            affirmative_clauses: Vec::new(),
            negated_clauses: Vec::new(),
            excluded_negated_targets: Vec::new(),
            carried_anaphora_targets: Vec::new(),
            is_explanatory: true,
        };
    }

    // 2. Segment into literal-aware clauses (preserving quoted text and backtick paths verbatim).
    let raw_segments = segment_clauses(text);
    let mut analyzed = Vec::with_capacity(raw_segments.len());

    for (seg_text, connector) in raw_segments {
        let trimmed = seg_text
            .trim()
            .trim_matches([',', ';', '،', '؛'])
            .trim()
            .to_owned();
        if trimmed.is_empty() {
            continue;
        }
        let seg_lower = trimmed.to_lowercase();
        let (polarity, markers) = classify_clause_polarity(&seg_lower);
        analyzed.push(AnalyzedClause {
            text: trimmed,
            polarity,
            negation_markers: markers,
            connector_before: connector,
        });
    }

    if analyzed.is_empty() {
        return ClauseAnalysis::single_affirmative(text.to_owned());
    }

    let mut affirmative_clauses = Vec::new();
    let mut negated_clauses = Vec::new();
    let mut all_markers = Vec::new();
    let mut has_ambiguous_negation = false;

    for clause in &analyzed {
        all_markers.extend(clause.negation_markers.iter().cloned());
        match clause.polarity {
            ClausePolarity::Affirmative => affirmative_clauses.push(clause.text.clone()),
            ClausePolarity::Negated => negated_clauses.push(clause.text.clone()),
            ClausePolarity::AmbiguousNegation => {
                has_ambiguous_negation = true;
                negated_clauses.push(clause.text.clone());
            }
        }
    }

    if has_ambiguous_negation {
        return ClauseAnalysis {
            resolution: ClauseResolution::AmbiguousNegation {
                reason: "detected uncertain or double-negated phrasing; clarification required before any action".to_owned(),
            },
            clauses: analyzed,
            affirmative_clauses: Vec::new(),
            negated_clauses,
            excluded_negated_targets: Vec::new(),
            carried_anaphora_targets: Vec::new(),
            is_explanatory: false,
        };
    }

    // 3. Purely negated request (zero affirmative clauses) -> NEVER execute!
    if affirmative_clauses.is_empty() && !negated_clauses.is_empty() {
        return ClauseAnalysis {
            resolution: ClauseResolution::AllNegated {
                markers: all_markers,
            },
            clauses: analyzed,
            affirmative_clauses,
            negated_clauses,
            excluded_negated_targets: Vec::new(),
            carried_anaphora_targets: Vec::new(),
            is_explanatory: false,
        };
    }

    // 4. Extract literal targets inside negated clauses for safety exclusion & contradiction checks.
    let mut excluded_negated_targets = Vec::new();
    for neg in &negated_clauses {
        for target in extract_concrete_targets_from_clause(neg) {
            if !excluded_negated_targets.contains(&target) {
                excluded_negated_targets.push(target);
            }
        }
    }

    // 5. Check for corrective anaphoric carry-over:
    // e.g. "Do not move report.pdf; copy it instead.", "فایل report.pdf را منتقل نکن، به جاش کپی کن",
    // "فایل old.log رو پاک نکن بلکه فقط مشخصاتش رو نشون بده.",
    // "فایل report.pdf رو move نکن، فقط به ./Archive copy کن."
    let has_instead_correction = analyzed.iter().any(|c| {
        c.polarity == ClausePolarity::Affirmative
            && (c.connector_before == Some(ClauseConnector::Instead)
                || contains_phrase_boundary(&c.text.to_lowercase(), "instead")
                || contains_phrase_boundary(&c.text.to_lowercase(), "به‌جاش")
                || contains_phrase_boundary(&c.text.to_lowercase(), "به جاش")
                || contains_phrase_boundary(&c.text.to_lowercase(), "به جای آن")
                || contains_phrase_boundary(&c.text.to_lowercase(), "بلکه")
                || contains_phrase_boundary(&c.text.to_lowercase(), "فقط"))
    });

    // 6. Comprehensive Contradiction & Semantic-Conflict Detection (P0-4):
    // Runs BEFORE anaphoric carry-over so contradictory commands NEVER slip through even if
    // the word "instead" or a pronoun is used!
    if let Some(conflict_reason) = detect_cross_clause_contradiction(
        &analyzed,
        &affirmative_clauses,
        &negated_clauses,
        &excluded_negated_targets,
    ) {
        return ClauseAnalysis {
            resolution: ClauseResolution::AmbiguousNegation {
                reason: conflict_reason,
            },
            clauses: analyzed,
            affirmative_clauses: Vec::new(),
            negated_clauses,
            excluded_negated_targets,
            carried_anaphora_targets: Vec::new(),
            is_explanatory: false,
        };
    }

    let mut carried_anaphora_targets = Vec::new();
    if has_instead_correction && !negated_clauses.is_empty() && !affirmative_clauses.is_empty() {
        let aff_joined = affirmative_clauses.join(" ");
        let aff_targets = extract_concrete_targets_from_clause(&aff_joined);
        let aff_has_file = aff_targets.iter().any(|t| {
            t.rsplit_once('.').is_some_and(|(s, e)| {
                !s.is_empty()
                    && !e.is_empty()
                    && e.len() <= 6
                    && e.chars().all(|c| c.is_ascii_alphanumeric())
            })
        });
        let aff_verbs = detect_action_families_in_clause(&aff_joined.to_lowercase());
        let neg_verbs = detect_action_families_in_clause(&negated_clauses.join(" ").to_lowercase());
        let same_action_contradiction = aff_verbs.iter().any(|v| neg_verbs.contains(v));

        if !aff_has_file && !same_action_contradiction && !aff_verbs.contains(&"delete") {
            carried_anaphora_targets = excluded_negated_targets.clone();
            excluded_negated_targets.clear();
        }
    }

    ClauseAnalysis {
        resolution: ClauseResolution::Proceed,
        clauses: analyzed,
        affirmative_clauses,
        negated_clauses,
        excluded_negated_targets,
        carried_anaphora_targets,
        is_explanatory: false,
    }
}

/// Detects genuine unresolved cross-clause contradictions across English, Persian, and Mixed inputs:
/// 1. Same-action affirmative + negated clauses targeting the SAME resource (file, folder, or app).
/// 2. Same-action affirmative + negated clauses where one clause uses an anaphoric pronoun (`it`,
///    `them`, `آن`, `حذفش`, `پاکش`, `منتقلش`, `نسازش`) or omits a distinct second target.
/// 3. Semantic-antonym conflicts even without an explicit negation word:
///    - `delete` vs `preserve` (`keep it unchanged`, `نگهش دار`, `نگه دار`, `حفظ کن`)
///    - `move` vs `preserve` (`keep the source in the original directory`, `leave it in its original location`)
///
/// Preserves valid distinct-target clauses (`"Delete A.pdf but do not delete B.pdf"`,
/// `"Move A.txt to Archive but keep B.txt unchanged"`) and valid corrections (`"Copy X, not move it"`).
fn detect_cross_clause_contradiction(
    analyzed: &[AnalyzedClause],
    affirmative_clauses: &[String],
    negated_clauses: &[String],
    excluded_negated_targets: &[String],
) -> Option<String> {
    // A. Affirmative vs Negated contradiction (same state-changing action family)
    if !negated_clauses.is_empty() && !affirmative_clauses.is_empty() {
        let aff_joined = affirmative_clauses.join(" ");
        let neg_joined = negated_clauses.join(" ");
        let aff_lower = aff_joined.to_lowercase();
        let neg_lower = neg_joined.to_lowercase();
        let aff_targets = extract_concrete_targets_from_clause(&aff_joined);
        let aff_verbs = detect_action_families_in_clause(&aff_lower);
        let neg_verbs = detect_action_families_in_clause(&neg_lower);

        let shared_state_verb = aff_verbs.iter().copied().find(|v| {
            matches!(
                *v,
                "delete" | "move" | "copy" | "create_dir" | "install" | "uninstall" | "open"
            ) && neg_verbs.contains(v)
        });

        if let Some(verb) = shared_state_verb {
            // A1. Identical concrete target in both affirmative & negated clauses
            for t in &aff_targets {
                if excluded_negated_targets
                    .iter()
                    .any(|nt| nt.eq_ignore_ascii_case(t))
                {
                    return Some(format!(
                        "contradictory affirmative and negated `{verb}` instructions targeting `{t}`"
                    ));
                }
            }

            // A2. Pronominal or targetless same-verb contradiction (e.g. "فایل report.pdf رو حذف کن ولی حذفش نکن",
            // "Delete report.pdf but do not delete it", "این فایل را منتقل کن، نه منتقل نکن",
            // "Do not delete report.pdf and delete it")
            let aff_has_distinct = !aff_targets.is_empty();
            let neg_has_distinct = !excluded_negated_targets.is_empty();
            let has_pronoun_ref = clause_has_anaphoric_pronoun(&aff_lower)
                || clause_has_anaphoric_pronoun(&neg_lower);

            if !aff_has_distinct || !neg_has_distinct || has_pronoun_ref {
                return Some(format!(
                    "contradictory affirmative and negated `{verb}` instructions with overlapping or unresolved target reference"
                ));
            }
        }
    }

    // B. Semantic-antonym contradiction across ANY two clauses (even when both are grammatically affirmative!)
    // e.g. "Delete report.pdf but keep it unchanged."
    //      "فایل رو پاک کن ولی نگهش دار."
    //      "Move report.txt to Archive but keep the source in the original directory."
    //      "Move the file but leave it in its original location."
    if analyzed.len() >= 2 {
        let mut destructive_or_move_clauses: Vec<(&str, &AnalyzedClause, Vec<String>)> = Vec::new();
        let mut preserve_clauses: Vec<(&AnalyzedClause, Vec<String>)> = Vec::new();

        for c in analyzed {
            let cl = c.text.to_lowercase();
            let verbs = detect_action_families_in_clause(&cl);
            let targets = extract_concrete_targets_from_clause(&c.text);

            if c.polarity == ClausePolarity::Affirmative {
                if verbs.contains(&"delete") {
                    destructive_or_move_clauses.push(("delete", c, targets.clone()));
                }
                if verbs.contains(&"move") {
                    destructive_or_move_clauses.push(("move", c, targets.clone()));
                }
            }
            if verbs.contains(&"preserve") {
                preserve_clauses.push((c, targets));
            }
        }

        for (act, act_clause, act_targets) in &destructive_or_move_clauses {
            for (pres_clause, pres_targets) in &preserve_clauses {
                if std::ptr::eq(*act_clause, *pres_clause) {
                    continue;
                }
                let pres_lower = pres_clause.text.to_lowercase();
                let same_target = act_targets
                    .iter()
                    .any(|at| pres_targets.iter().any(|pt| pt.eq_ignore_ascii_case(at)));
                let pres_has_distinct_target = !pres_targets.is_empty() && !same_target;
                let pres_uses_pronoun_or_source = clause_has_anaphoric_pronoun(&pres_lower)
                    || pres_lower.contains("original")
                    || pres_lower.contains("source")
                    || pres_lower.contains("جای خودش")
                    || pres_lower.contains("سر جاش");

                // Allow `"Move A.txt to Archive but keep B.txt unchanged"` (distinct concrete target B.txt, no pronoun)
                if same_target || !pres_has_distinct_target || pres_uses_pronoun_or_source {
                    return Some(format!(
                        "semantic contradiction: `{act}` conflicts with preservation instruction `{}`",
                        pres_clause.text
                    ));
                }
            }
        }

        // C. Disjunctive ("or" / "یا") unresolved choice between conflicting state-changing verbs
        // (e.g. "Copy report.txt to Archive or delete it")
        let full_lower = analyzed
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let has_mutating_pair = analyzed
            .iter()
            .filter(|c| {
                let v = detect_action_families_in_clause(&c.text.to_lowercase());
                v.iter().any(|f| {
                    matches!(
                        *f,
                        "delete" | "move" | "copy" | "create_dir" | "install" | "uninstall"
                    )
                })
            })
            .count()
            >= 2;
        if has_mutating_pair
            && (contains_phrase_boundary(&full_lower, "or")
                || contains_phrase_boundary(&full_lower, "یا"))
            && analyzed.iter().any(|c| {
                detect_action_families_in_clause(&c.text.to_lowercase()).contains(&"delete")
            })
        {
            return Some(
                "ambiguous disjunctive choice involving a destructive action; clarification required"
                    .to_owned(),
            );
        }
    }

    None
}

fn clause_has_anaphoric_pronoun(clause_lower: &str) -> bool {
    let pronouns = [
        "it",
        "them",
        "this file",
        "that file",
        "the file",
        "the source",
        "آن را",
        "آن",
        "اون را",
        "اونو",
        "اون",
        "حذفش",
        "پاکش",
        "منتقلش",
        "کپیش",
        "نصبش",
        "نسازش",
        "نگهش",
        "بازش",
        "خودش",
    ];
    pronouns
        .iter()
        .any(|p| contains_phrase_boundary(clause_lower, p))
}

/// Distinguishes explanatory / how-to / definitional / comparison requests from executable
/// commands while preserving legitimate read-only OS/file/process state queries.
#[must_use]
pub fn is_explanatory_or_informational(lower: &str) -> bool {
    // 1. Explicitly allow genuine read-only OS, process, file-size, and file-search state queries.
    if is_legitimate_state_query(lower) {
        return false;
    }

    // 2. Strong English explanatory / how-to / definitional / comparison patterns.
    let en_explanatory = [
        "how do i",
        "how do you",
        "how can i",
        "how to",
        "tell me how to",
        "tell me about",
        "explain",
        "can you explain",
        "what is the difference",
        "difference between",
        "compare ",
        "what does ",
        "what is a ",
        "what is an ",
        "what are the benefits",
        "what is the purpose",
        "describe how",
        "describe what",
        "why does",
        "why is",
        "why should",
        "meaning of",
        "definition of",
        "tutorial",
        "guide to",
        "help me understand",
        "walk me through",
        "best practice",
        "is it safe to",
        "what happens if",
        "what happens when",
    ];
    if en_explanatory
        .iter()
        .any(|p| contains_phrase_boundary(lower, p.trim()))
    {
        return true;
    }

    // 3. Strong Persian explanatory / how-to / definitional / comparison patterns.
    let fa_explanatory = [
        "توضیح بده",
        "توضیح دهید",
        "توضیح بدی",
        "برام توضیح",
        "چگونه",
        "چطور",
        "چطوری",
        "چجوری",
        "نحوه",
        "روش ",
        "فرق ",
        "تفاوت",
        "مقایسه",
        "چیست",
        "معنی ",
        "منظور از",
        "کاربرد ",
        "درباره ",
        "در مورد ",
        "آیا می‌توانم",
        "آیا میتوانم",
        "آیا می‌شه",
        "آیا میشه",
        "چه اتفاقی می‌افتد",
        "چه اتفاقی می افتد",
        "چرا ",
        "آموزش ",
        "راهنمای ",
    ];
    if fa_explanatory.iter().any(|p| lower.contains(p)) {
        return true;
    }

    // 4. Question ending in "چیه" / "چی هست" when NOT a state query (state queries already exited above).
    if (contains_phrase_boundary(lower, "چیه") || contains_phrase_boundary(lower, "چی هست"))
        && !contains_phrase_boundary(lower, "مشخصات")
        && !contains_phrase_boundary(lower, "حجم")
        && !contains_phrase_boundary(lower, "اندازه")
        && !contains_phrase_boundary(lower, "نسخه")
        && !contains_phrase_boundary(lower, "جزئیات")
        && !contains_phrase_boundary(lower, "تاریخ")
    {
        return true;
    }

    false
}

/// Identifies legitimate read-only inspection queries that use interrogative phrasing
/// (`"What are my computer specifications?"`, `"How big is report.pdf?"`, `"الان چه برنامه‌هایی باز هستن؟"`).
fn is_legitimate_state_query(lower: &str) -> bool {
    let state_patterns = [
        // English state queries
        "how big is",
        "how large is",
        "how much disk",
        "how much free",
        "how much space",
        "how much memory",
        "how much ram",
        "what are my computer",
        "what are my system",
        "what is my os",
        "what is my hostname",
        "what is my ip",
        "what is the size of",
        "what programs are",
        "what apps are",
        "what applications are",
        "what processes are",
        "what is currently running",
        "what is running",
        "which programs are",
        "which apps are",
        "which processes are",
        "which files",
        "where are my",
        "where is the file",
        // Persian state queries
        "چه مشخصاتی",
        "مشخصات سخت‌افزاری",
        "مشخصات سخت افزاری",
        "مشخصات سیستم",
        "حجم فایل",
        "اندازه فایل",
        "چقدره",
        "چقدر فضای",
        "چقدر رم",
        "چقدر حافظه",
        "چه برنامه‌هایی",
        "چه برنامه هایی",
        "چه فرایندهایی",
        "کدوم فایل",
        "کدام فایل",
        "تاریخ آخرین تغییر",
    ];

    // Guard: if the user explicitly asks to "explain" / "توضیح بده" / "difference" / "فرق" / "mean",
    // it is explanatory even if it mentions "running processes" or "disk space"!
    let override_explanatory = contains_phrase_boundary(lower, "explain")
        || contains_phrase_boundary(lower, "mean")
        || contains_phrase_boundary(lower, "difference")
        || contains_phrase_boundary(lower, "توضیح")
        || contains_phrase_boundary(lower, "فرق")
        || contains_phrase_boundary(lower, "تفاوت")
        || contains_phrase_boundary(lower, "چگونه")
        || contains_phrase_boundary(lower, "چطوری")
        || contains_phrase_boundary(lower, "چطور");

    if override_explanatory {
        return false;
    }

    state_patterns.iter().any(|p| lower.contains(p))
}

/// Evaluates negation polarity and uncertainty for a single clause.
fn classify_clause_polarity(clause_lower: &str) -> (ClausePolarity, Vec<String>) {
    let mut markers = Vec::new();

    // Double negation check -> always ambiguous!
    let double_neg = [
        "don't not",
        "do not not",
        "never not",
        "not never",
        "نکن نکن",
        "نگو نکن",
    ];
    for p in double_neg {
        if clause_lower.contains(p) {
            markers.push(p.to_owned());
            return (ClausePolarity::AmbiguousNegation, markers);
        }
    }

    // English negation triggers
    let en_markers = [
        "do not proceed",
        "don't want to",
        "do not want to",
        "without deleting",
        "without removing",
        "without modifying",
        "without changing",
        "without moving",
        "without copying",
        "without touching",
        "do not",
        "don't",
        "dont",
        "does not",
        "doesn't",
        "did not",
        "didn't",
        "never",
        "must not",
        "mustn't",
        "should not",
        "shouldn't",
        "cannot",
        "can't",
        "will not",
        "won't",
        "avoid",
        "refuse to",
        "skip deleting",
        "skip removing",
        "no deletion",
        "no changes",
        "not delete",
        "not remove",
        "not move",
        "not copy",
        "not install",
        "not uninstall",
        "not create",
        "not open",
        "not run",
        "not launch",
        "not modify",
        "not touch",
        "not erase",
        "not terminate",
        "not kill",
    ];

    for pat in en_markers {
        if contains_phrase_boundary(clause_lower, pat) {
            markers.push(pat.to_owned());
        }
    }

    // Persian & Mixed negation triggers
    let fa_markers = [
        "انجام نده",
        "انجام ندید",
        "حذف نکن",
        "پاک نکن",
        "منتقل نکن",
        "کپی نکن",
        "اجرا نکن",
        "باز نکن",
        "نصب نکن",
        "ایجاد نکن",
        "تغییر نده",
        "تغییری ایجاد نکن",
        "دست نزن",
        "دستکاری نکن",
        "پاکش نکن",
        "حذفش نکن",
        "نصبش نکن",
        "بازش نکن",
        "لازم نیست",
        "نیازی نیست",
        "نیاز نیست",
        "نمی‌خواهم",
        "نمیخواهم",
        "نمی‌خوام",
        "نمیخوام",
        "نباید",
        "هرگز",
        "بدون حذف",
        "بدون پاک",
        "بدون تغییر",
        "بدون انتقال",
        "بدون کپی",
        "پاک نشه",
        "پاک نشود",
        "حذف نشه",
        "حذف نشود",
        "منتقل نشه",
        "نصب نشه",
        "نکن",
        "نکنید",
        "نکنی",
        "نکنه",
        "نساز",
        "نسازش",
        "نسازید",
        "نسازی",
        "نبر",
        "نگیر",
        "نده",
        "ندید",
    ];

    for pat in fa_markers {
        if contains_phrase_boundary(clause_lower, pat) && !markers.iter().any(|m| m.contains(pat)) {
            markers.push(pat.to_owned());
        }
    }

    // Uncertainty / hesitant negation check ("maybe don't delete...", "نمی‌دونم حذفش کنم یا نه")
    let uncertainty_markers = [
        "maybe",
        "perhaps",
        "not sure",
        "or not",
        "or maybe",
        "شاید",
        "نمی‌دونم",
        "نمیدونم",
        "یا نه",
        "مطمئن نیستم",
    ];
    let has_uncertainty = uncertainty_markers
        .iter()
        .any(|u| contains_phrase_boundary(clause_lower, u));

    let clause_verbs = detect_action_families_in_clause(clause_lower);
    let has_mutating_verb = clause_verbs.iter().any(|v| {
        matches!(
            *v,
            "delete" | "move" | "copy" | "create_dir" | "install" | "uninstall"
        )
    });

    if has_uncertainty
        && (!markers.is_empty()
            || (has_mutating_verb
                && (contains_phrase_boundary(clause_lower, "یا نه")
                    || contains_phrase_boundary(clause_lower, "or not"))))
    {
        if markers.is_empty() {
            markers.push("uncertain_polarity".to_owned());
        }
        return (ClausePolarity::AmbiguousNegation, markers);
    }

    if markers.is_empty() {
        (ClausePolarity::Affirmative, markers)
    } else {
        (ClausePolarity::Negated, markers)
    }
}

/// Splits input into clauses while respecting quotes (`"..."`, `'...'`, `«...»`, `` `...` ``).
fn segment_clauses(text: &str) -> Vec<(String, Option<ClauseConnector>)> {
    let quote_spans = compute_protected_quote_spans(text);

    // Step 1: Split on strong punctuation / contrastive / inline-without boundaries
    let mut primary_chunks: Vec<(String, Option<ClauseConnector>)> = Vec::new();
    let split_points = find_strong_clause_splits(text, &quote_spans);

    if split_points.is_empty() {
        primary_chunks.push((text.to_owned(), None));
    } else {
        let mut start = 0;
        let mut next_conn: Option<ClauseConnector> = None;
        for (pos, len, conn) in split_points {
            if pos >= start && pos <= text.len() {
                let piece = text[start..pos].trim();
                if !piece.is_empty() {
                    primary_chunks.push((piece.to_owned(), next_conn));
                }
                start = (pos + len).min(text.len());
                next_conn = Some(conn);
            }
        }
        if start < text.len() {
            let tail = text[start..].trim();
            if !tail.is_empty() {
                primary_chunks.push((tail.to_owned(), next_conn));
            }
        }
    }

    // Step 2: Check for `without <verb>` / `بدون <verb>` trailing modifier within a chunk
    // and `فقط` pivot after a negated prefix ("هیچ فایلی رو منتقل نکن فقط لیست Documents رو نشون بده").
    let mut refined = Vec::new();
    for (chunk, conn) in primary_chunks {
        let sub = split_secondary_clause_boundaries(&chunk, conn);
        refined.extend(sub);
    }

    // Step 3: Split sequential compound actions (`and then`, `then`, `and`, `و بعد`, `سپس`, `و`)
    // ONLY when BOTH halves contain an action cue (so "Display hostname and system specs" stays 1 clause!).
    let mut final_clauses = Vec::new();
    for (chunk, conn) in refined {
        let seq = split_sequential_action_clauses(&chunk, conn);
        final_clauses.extend(seq);
    }

    final_clauses
}

fn compute_protected_quote_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let Some(ch) = text[i..].chars().next() else {
            break;
        };
        if matches!(ch, '"' | '\'' | '«' | '`') {
            let closing = if ch == '«' { '»' } else { ch };
            let after_open = i + ch.len_utf8();
            if let Some(rel) = text[after_open..].find(closing) {
                let end = after_open + rel + closing.len_utf8();
                spans.push((i, end));
                i = end;
                continue;
            }
        }
        i += ch.len_utf8();
    }
    spans
}

fn inside_spans(pos: usize, spans: &[(usize, usize)]) -> bool {
    spans.iter().any(|&(s, e)| pos >= s && pos < e)
}

fn find_strong_clause_splits(
    text: &str,
    quote_spans: &[(usize, usize)],
) -> Vec<(usize, usize, ClauseConnector)> {
    let lower = text.to_lowercase();
    let mut splits: Vec<(usize, usize, ClauseConnector)> = Vec::new();

    // 1. Semicolons and commas separating clauses (commas split ONLY when at least one side has negation or verb)
    for (idx, ch) in text.char_indices() {
        if inside_spans(idx, quote_spans) {
            continue;
        }
        if ch == ';' || ch == '؛' {
            splits.push((idx, ch.len_utf8(), ClauseConnector::Contrast));
        } else if ch == ',' || ch == '،' {
            let left = text[..idx].to_lowercase();
            let right = text[idx + ch.len_utf8()..].to_lowercase();
            let left_has_cue = has_action_or_negation_cue(&left);
            let right_has_cue = has_action_or_negation_cue(&right);
            if left_has_cue && right_has_cue {
                splits.push((idx, ch.len_utf8(), ClauseConnector::Comma));
            }
        }
    }

    // 2. Contrastive / corrective conjunctions (only matched on `text` byte offsets if UTF-8 length matches `lower`;
    // using ASCII/Persian case-invariant scanning safely on `text` directly!)
    let connectors: &[(&str, ClauseConnector)] = &[
        (" but ", ClauseConnector::Contrast),
        (" however ", ClauseConnector::Contrast),
        (" rather than ", ClauseConnector::Instead),
        (" instead of ", ClauseConnector::Instead),
        (" ولی ", ClauseConnector::Contrast),
        (" اما ", ClauseConnector::Contrast),
        (" بلکه ", ClauseConnector::Instead),
        (" به‌جاش ", ClauseConnector::Instead),
        (" به جاش ", ClauseConnector::Instead),
        (" بجاش ", ClauseConnector::Instead),
        (" به جای آن ", ClauseConnector::Instead),
        (" و نه ", ClauseConnector::Contrast),
    ];

    if lower.len() == text.len() {
        for &(pat, conn) in connectors {
            let mut from = 0;
            while let Some(rel) = lower[from..].find(pat) {
                let pos = from + rel;
                if !inside_spans(pos, quote_spans) {
                    splits.push((pos, pat.len(), conn));
                }
                from = pos + pat.len();
            }
        }
    } else {
        // Fallback case-sensitive search for Persian connectors if case-folding altered byte length
        for &(pat, conn) in connectors {
            let mut from = 0;
            while let Some(rel) = text[from..].find(pat) {
                let pos = from + rel;
                if !inside_spans(pos, quote_spans) {
                    splits.push((pos, pat.len(), conn));
                }
                from = pos + pat.len();
            }
        }
    }

    splits.sort_by_key(|&(pos, _, _)| pos);

    // Deduplicate overlapping splits
    let mut dedup: Vec<(usize, usize, ClauseConnector)> = Vec::new();
    for item in splits {
        if let Some(last) = dedup.last()
            && item.0 < last.0 + last.1
        {
            continue;
        }
        dedup.push(item);
    }
    dedup
}

fn split_secondary_clause_boundaries(
    chunk: &str,
    initial_conn: Option<ClauseConnector>,
) -> Vec<(String, Option<ClauseConnector>)> {
    let lower = chunk.to_lowercase();
    if lower.len() != chunk.len() {
        return vec![(chunk.to_owned(), initial_conn)];
    }

    // Split `"هیچ فایلی رو منتقل نکن فقط لیست Documents رو نشون بده"` at `" فقط "`
    // when the left side is negated and the right side has an action verb!
    if let Some(pos) = lower.find(" فقط ") {
        let left = chunk[..pos].trim();
        let right = chunk[pos..].trim();
        let (left_pol, _) = classify_clause_polarity(&left.to_lowercase());
        if left_pol == ClausePolarity::Negated && has_action_or_negation_cue(&right.to_lowercase())
        {
            return vec![
                (left.to_owned(), initial_conn),
                (right.to_owned(), Some(ClauseConnector::Contrast)),
            ];
        }
    }

    // Split trailing `" without deleting ..."` / `" بدون حذف ..."` off an affirmative prefix
    for marker in [
        " without deleting",
        " without removing",
        " without modifying",
        " without changing",
        " without moving",
        " بدون حذف",
        " بدون پاک",
        " بدون تغییر",
        " بدون انتقال",
    ] {
        if let Some(pos) = lower.find(marker)
            && pos > 0
        {
            let left = chunk[..pos].trim();
            let right = chunk[pos..].trim();
            if has_action_or_negation_cue(&left.to_lowercase()) {
                return vec![
                    (left.to_owned(), initial_conn),
                    (right.to_owned(), Some(ClauseConnector::Contrast)),
                ];
            }
        }
    }

    vec![(chunk.to_owned(), initial_conn)]
}

fn split_sequential_action_clauses(
    chunk: &str,
    initial_conn: Option<ClauseConnector>,
) -> Vec<(String, Option<ClauseConnector>)> {
    let lower = chunk.to_lowercase();
    if lower.len() != chunk.len() {
        return vec![(chunk.to_owned(), initial_conn)];
    }
    let quote_spans = compute_protected_quote_spans(chunk);

    // Order longest sequential markers first so "and then" matches before "and"
    let seq_markers = [
        " and then ",
        " then ",
        " و بعد ",
        " سپس ",
        " بعدش ",
        " and ",
        " or ",
        " و ",
        " یا ",
    ];

    for marker in seq_markers {
        let mut from = 0;
        while let Some(rel) = lower[from..].find(marker) {
            let pos = from + rel;
            if !inside_spans(pos, &quote_spans) {
                let left = chunk[..pos].trim();
                let right = chunk[pos + marker.len()..].trim();
                if !left.is_empty()
                    && !right.is_empty()
                    && should_split_compound_actions(&left.to_lowercase(), &right.to_lowercase())
                {
                    let mut out = vec![(left.to_owned(), initial_conn)];
                    // Recursively split the tail to support 3-step chains!
                    out.extend(split_sequential_action_clauses(
                        right,
                        Some(ClauseConnector::Sequence),
                    ));
                    return out;
                }
            }
            from = pos + marker.len();
        }
    }

    vec![(chunk.to_owned(), initial_conn)]
}

/// Decides whether `left` and `right` around `and` / `و` represent TWO distinct actions
/// (e.g., `"Create a folder named Backups"` + `"copy report.pdf into it"`, OR
/// `"Delete report.pdf"` + `"do not delete backup.pdf"`), as opposed to a single action
/// with coordinated nouns (`"Display hostname and system specs"`, `"Open the Documents folder and list its contents"`).
fn should_split_compound_actions(left_lower: &str, right_lower: &str) -> bool {
    let (left_pol, _) = classify_clause_polarity(left_lower);
    let (right_pol, _) = classify_clause_polarity(right_lower);

    // Always split if one side is negated and the other is affirmative!
    if left_pol != right_pol {
        return true;
    }

    let left_verbs = detect_action_families_in_clause(left_lower);
    let right_verbs = detect_action_families_in_clause(right_lower);

    // Split when a destructive/move clause is paired with a semantic preservation clause
    // (e.g. "Delete report.pdf and keep it unchanged") so contradiction detection can inspect both!
    if (left_verbs.contains(&"delete") || left_verbs.contains(&"move"))
        && right_verbs.contains(&"preserve")
    {
        return true;
    }
    if (right_verbs.contains(&"delete") || right_verbs.contains(&"move"))
        && left_verbs.contains(&"preserve")
    {
        return true;
    }

    if left_verbs.is_empty() || right_verbs.is_empty() {
        return false;
    }

    // Do NOT split tightly coupled single-intent phrases:
    // - "Open the Documents folder and list its contents" -> single file.search!
    // - "برو تو پوشه Documents و فایل‌هاشو نشون بده" -> single file.search!
    // - "Search .log files in Documents and order them by modified date" -> single search+sort!
    // - "فایل‌های PDF را پیدا کن و بر اساس حجم مرتب کن" -> single search+sort!
    // - "فرایند chrome را ببند و بکش" -> single unsupported kill!
    let is_folder_open_and_list = (left_lower.contains("folder")
        || left_lower.contains("directory")
        || left_lower.contains("پوشه")
        || left_lower.contains("فولدر"))
        && right_verbs.contains(&"search")
        && !left_verbs.contains(&"create_dir")
        && !right_verbs.contains(&"copy")
        && !right_verbs.contains(&"move")
        && !right_verbs.contains(&"delete");
    if is_folder_open_and_list {
        return false;
    }

    let is_search_and_sort = left_verbs.contains(&"search")
        && right_verbs.contains(&"sort")
        && !right_verbs.contains(&"copy")
        && !right_verbs.contains(&"move")
        && !right_verbs.contains(&"delete");
    if is_search_and_sort {
        return false;
    }

    // Split genuine compound workflows (create+copy, create+move, search+copy, search+move, delete+delete, etc.)
    let right_has_mutating_or_distinct = right_verbs.iter().any(|v| {
        matches!(
            *v,
            "copy" | "move" | "delete" | "create_dir" | "install" | "uninstall"
        )
    });
    let left_has_mutating_or_search = left_verbs
        .iter()
        .any(|v| matches!(*v, "create_dir" | "search" | "copy" | "move" | "delete"));

    left_has_mutating_or_search && right_has_mutating_or_distinct
}

fn has_action_or_negation_cue(lower: &str) -> bool {
    let (pol, _) = classify_clause_polarity(lower);
    if pol != ClausePolarity::Affirmative {
        return true;
    }
    !detect_action_families_in_clause(lower).is_empty()
}

/// Lightweight verb-family detector used exclusively for clause splitting & contradiction checks.
#[must_use]
pub fn detect_action_families_in_clause(lower: &str) -> Vec<&'static str> {
    let rules: &[(&str, &[&str])] = &[
        (
            "create_dir",
            &[
                "create a folder",
                "create folder",
                "create an ",
                "create directory",
                "create a directory",
                "make a folder",
                "make folder",
                "make directory",
                "mkdir",
                "create",
                "بساز",
                "نساز",
                "نسازش",
                "نسازید",
                "نسازی",
                "ایجاد کن",
                "ایجاد نکن",
                "ساخت پوشه",
            ],
        ),
        ("copy", &["copy", "duplicate", "clone", "کپی", "رونوشت"]),
        (
            "move",
            &[
                "move",
                "relocate",
                "transfer",
                "shift",
                "منتقل",
                "منتقلش",
                "جابجا",
                "جابه‌جا",
                "انتقال",
                "ببر",
                "نبر",
            ],
        ),
        (
            "delete",
            &[
                "delete",
                "remove",
                "erase",
                "trash",
                "حذف",
                "حذفش",
                "پاک",
                "پاکش",
                "نابود",
            ],
        ),
        (
            "preserve",
            &[
                "keep it unchanged",
                "keep unchanged",
                "keep the source",
                "keep original",
                "keep the original",
                "leave it in its original",
                "leave in its original",
                "preserve existing",
                "preserve the original",
                "keep it",
                "keep them",
                "نگهش دار",
                "نگه دار",
                "نگهداری کن",
                "حفظش کن",
                "حفظ کن",
                "جای خودش بمونه",
                "سر جاش بمونه",
                "دست نزن",
            ],
        ),
        (
            "search",
            &[
                "find",
                "search",
                "locate",
                "list",
                "show",
                "display",
                "پیدا کن",
                "جستجو",
                "لیست",
                "نشون بده",
                "نشان بده",
                "نمایش بده",
            ],
        ),
        ("sort", &["sort", "order", "rank", "مرتب"]),
        ("install", &["install", "نصب", "نصبش"]),
        ("uninstall", &["uninstall", "حذف نصب", "آن‌اینستال"]),
        (
            "open",
            &["open", "launch", "start", "باز کن", "بازش", "اجرا کن"],
        ),
        ("modify", &["modify", "change", "touch", "تغییر", "دستکاری"]),
    ];

    let mut hits = Vec::new();
    for &(fam, triggers) in rules {
        if triggers.iter().any(|t| contains_phrase_boundary(lower, t)) {
            hits.push(fam);
        }
    }
    hits
}

/// Extracts concrete file, path, quoted, folder, and application targets from a clause so
/// negated targets can be enforced as excluded and checked for cross-clause contradictions.
fn extract_concrete_targets_from_clause(clause: &str) -> Vec<String> {
    let mut targets = Vec::new();

    // 1. Quoted literals
    for (s, e) in compute_protected_quote_spans(clause) {
        let inner = clause[s..e].trim_matches(['"', '\'', '«', '»', '`']).trim();
        if !inner.is_empty() {
            targets.push(inner.to_owned());
        }
    }

    // 2. Paths and filenames with extensions
    let raw_words: Vec<&str> = clause.split_whitespace().collect();
    for raw_tok in &raw_words {
        let tok =
            raw_tok.trim_matches(['"', '\'', '«', '»', '`', '.', ',', ';', '?', '!', '(', ')']);
        if tok.is_empty() {
            continue;
        }
        let is_path = tok.contains('\\')
            || tok.contains('/')
            || (tok.len() >= 3 && tok.as_bytes()[1] == b':');
        let is_file = tok.rsplit_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && !ext.is_empty()
                && ext.len() <= 6
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
        });
        if (is_path || is_file) && !targets.iter().any(|t| t.eq_ignore_ascii_case(tok)) {
            targets.push(tok.to_owned());
        }
    }

    // 3. Explicit folder / application target names following cue words (e.g. "Install Firefox",
    // "پوشه Projects", "Create Projects", "folder Archive") so non-file contradictions are detected!
    let target_cues = [
        "folder",
        "directory",
        "named",
        "called",
        "install",
        "uninstall",
        "open",
        "launch",
        "create",
        "پوشه",
        "فولدر",
        "برنامه",
        "نصب",
    ];
    let non_target_stops = [
        "a",
        "an",
        "the",
        "my",
        "this",
        "that",
        "it",
        "them",
        "new",
        "folder",
        "directory",
        "file",
        "files",
        "app",
        "application",
        "program",
        "package",
        "and",
        "or",
        "but",
        "not",
        "do",
        "don't",
        "in",
        "on",
        "to",
        "into",
        "from",
        "named",
        "called",
        "یک",
        "یه",
        "این",
        "آن",
        "را",
        "رو",
        "به",
        "در",
        "از",
        "جدید",
        "پوشه",
        "فولدر",
        "فایل",
        "برنامه",
        "کن",
        "نکن",
        "بساز",
        "نساز",
    ];
    for pair in raw_words.windows(2) {
        let cue = pair[0]
            .trim_matches(['"', '\'', '«', '»', '`', '.', ',', ';', '?', '!'])
            .to_lowercase();
        let cand = pair[1].trim_matches(['"', '\'', '«', '»', '`', '.', ',', ';', '?', '!']);
        let cand_lower = cand.to_lowercase();
        if target_cues.contains(&cue.as_str())
            && !cand.is_empty()
            && !non_target_stops.contains(&cand_lower.as_str())
            && !targets.iter().any(|t| t.eq_ignore_ascii_case(cand))
        {
            targets.push(cand.to_owned());
        }
    }

    targets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BilingualNormalizer;
    use command_core::ports::TextNormalizer;
    use command_core::{RequestSource, UserRequest};

    fn analyze(text: &str) -> ClauseAnalysis {
        let normalizer = BilingualNormalizer::new();
        let req = UserRequest::new(text, RequestSource::TestHarness, None, None)
            .unwrap_or_else(|_| unreachable!());
        let norm = normalizer.normalize(&req);
        analyze_clauses(&norm)
    }

    #[test]
    fn suppresses_pure_negation_in_english_persian_and_mixed() {
        for input in [
            "Do not delete report.pdf.",
            "Don't uninstall Firefox.",
            "Never move report.txt to Downloads.",
            "Don't create a folder named Projects.",
            "Please do not copy secret.txt to Desktop.",
            "فایرفاکس را نصب نکن",
            "فایل report.pdf رو delete نکن",
            "این پوشه رو پاک نکن",
            "لازم نیست report.pdf را حذف کنی",
        ] {
            let res = analyze(input);
            assert!(
                matches!(res.resolution, ClauseResolution::AllNegated { .. }),
                "expected AllNegated for `{input}`, got {:?}",
                res.resolution
            );
            assert!(res.affirmative_clauses.is_empty());
        }
    }

    #[test]
    fn handles_clause_scoped_negation_and_instead_correction() {
        let c1 = analyze("Delete report.pdf but do not delete backup.pdf.");
        assert_eq!(c1.resolution, ClauseResolution::Proceed);
        assert_eq!(c1.affirmative_clauses, vec!["Delete report.pdf"]);
        assert!(
            c1.excluded_negated_targets
                .iter()
                .any(|t| t == "backup.pdf")
        );

        let c2 = analyze("فایل A.txt رو حذف کن ولی فایل B.txt رو حذف نکن.");
        assert_eq!(c2.resolution, ClauseResolution::Proceed);
        assert_eq!(c2.affirmative_clauses.len(), 1);
        assert!(c2.affirmative_clauses[0].contains("A.txt"));
        assert!(c2.excluded_negated_targets.iter().any(|t| t == "B.txt"));

        let c3 = analyze("Do not move report.pdf; copy it instead.");
        assert_eq!(c3.resolution, ClauseResolution::Proceed);
        assert_eq!(c3.affirmative_clauses, vec!["copy it instead."]);
        assert!(
            c3.carried_anaphora_targets
                .iter()
                .any(|t| t == "report.pdf")
        );

        let c4 = analyze("Show the files in Documents but do not modify anything.");
        assert_eq!(c4.resolution, ClauseResolution::Proceed);
        assert_eq!(c4.affirmative_clauses, vec!["Show the files in Documents"]);

        let c5 = analyze("هیچ فایلی رو منتقل نکن فقط لیست Documents رو نشون بده");
        assert_eq!(c5.resolution, ClauseResolution::Proceed);
        assert_eq!(c5.affirmative_clauses.len(), 1);
        assert!(c5.affirmative_clauses[0].contains("Documents"));
    }

    #[test]
    fn flags_contradictory_and_ambiguous_negation() {
        let c = analyze("Delete report.pdf but do not delete report.pdf.");
        assert!(matches!(
            c.resolution,
            ClauseResolution::AmbiguousNegation { .. }
        ));

        let unc = analyze("Maybe don't delete report.pdf.");
        assert!(matches!(
            unc.resolution,
            ClauseResolution::AmbiguousNegation { .. }
        ));
    }

    #[test]
    fn separates_explanatory_questions_from_state_queries() {
        for exp in [
            "How do you create a folder in Windows 11?",
            "Tell me about Firefox browser.",
            "Explain what running processes mean in an OS.",
            "Tell me how to delete a file.",
            "چگونه می‌توانم یک برنامه را بدون خطر حذف نصب کنم؟",
            "توضیح بده winget چطوری برنامه نصب میکنه",
            "فرق Copy و Move چیست؟",
        ] {
            let res = analyze(exp);
            assert!(
                matches!(
                    res.resolution,
                    ClauseResolution::ExplanatoryNonExecutable { .. }
                ),
                "expected ExplanatoryNonExecutable for `{exp}`, got {:?}",
                res.resolution
            );
        }

        for state_q in [
            "What are my computer specifications?",
            "How big is report.pdf?",
            "سیستم چه مشخصاتی داره؟",
            "مشخصات سخت‌افزاری کامپیوتر من چیه؟",
            "الان چه برنامه‌هایی باز هستن؟",
        ] {
            let res = analyze(state_q);
            assert_eq!(
                res.resolution,
                ClauseResolution::Proceed,
                "state query `{state_q}` must remain executable!"
            );
        }
    }
}
