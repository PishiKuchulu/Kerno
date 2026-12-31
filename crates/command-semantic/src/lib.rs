//! Tier-2 Offline Bilingual Semantic Intent Engine for FARMAN.
//!
//! Architecture:
//! - Exposes a backend-neutral `SemanticScorer` trait so dense embedding backends
//!   can be plugged in later without altering domain contracts.
//! - Default implementation (`OfflineSemanticEngine`) uses a genuinely computed,
//!   100% offline TF-IDF + word-bigram + character n-gram (3/4-gram) + cross-lingual
//!   concept cosine similarity index over `data/intents/baseline_intents.json`.
//! - Detects competing candidate ambiguity and prevents out-of-domain false positives
//!   via a calibrated similarity floor.

use command_core::ports::SemanticEngine;
use command_core::{
    CandidateSummary, ConfidenceScore, IntelligenceLayer, Intent, IntentAssessment, IntentCategory,
    IntentConfidence, IntentFamily, IntentId, IntentMatch, LanguageCode, NormalizedRequest,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use thiserror::Error;

const DEFAULT_SEMANTIC_CORPUS_JSON: &str =
    include_str!("../../../data/intents/baseline_intents.json");

/// Errors returned while loading offline intent or synonym corpora.
#[derive(Debug, Error)]
pub enum SemanticCorpusError {
    #[error("failed to parse semantic intent corpus JSON: {0}")]
    Parse(#[from] serde_json::Error),
}

/// Single localized exemplar for an intent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentExample {
    pub intent_id: String,
    pub category: IntentCategory,
    pub language: LanguageCode,
    pub utterance: String,
}

/// Versioned offline semantic intent corpus loaded from `data/intents/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentCorpus {
    pub schema_version: String,
    pub examples: Vec<IntentExample>,
}

impl IntentCorpus {
    pub fn from_json_str(raw: &str) -> Result<Self, SemanticCorpusError> {
        Ok(serde_json::from_str(raw)?)
    }

    /// Loads the built-in FARMAN bilingual exemplar corpus.
    #[must_use]
    pub fn built_in() -> Self {
        Self::from_json_str(DEFAULT_SEMANTIC_CORPUS_JSON)
            .unwrap_or_else(|_| unreachable!("built-in semantic corpus JSON must be valid"))
    }
}

/// Backend-neutral semantic scoring abstraction allowing future dense embedding swap-in.
pub trait SemanticScorer: Send + Sync {
    fn score_candidates(&self, normalized_text: &str) -> Vec<SemanticCandidate>;
}

/// Ranked candidate score emitted by a `SemanticScorer`.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticCandidate {
    pub intent_id: String,
    pub family: IntentFamily,
    pub category: IntentCategory,
    pub similarity: f32,
    pub matched_exemplar: String,
}

#[derive(Debug, Clone)]
struct IndexedExemplar {
    intent_id: String,
    family: IntentFamily,
    category: IntentCategory,
    utterance: String,
    vector: HashMap<String, f32>,
    norm: f32,
}

/// Genuine offline TF-IDF + char n-gram + bilingual concept cosine similarity engine.
#[derive(Debug, Clone)]
pub struct OfflineSemanticEngine {
    idf: HashMap<String, f32>,
    exemplars: Vec<IndexedExemplar>,
    min_similarity_floor: f32,
    ambiguity_margin: f32,
}

impl Default for OfflineSemanticEngine {
    fn default() -> Self {
        Self::built_in()
    }
}

impl OfflineSemanticEngine {
    /// Builds the semantic index from the built-in bilingual corpus.
    #[must_use]
    pub fn built_in() -> Self {
        Self::new(&IntentCorpus::built_in())
    }

    /// Compiles a TF-IDF + character n-gram + bilingual concept index over `corpus`.
    #[must_use]
    pub fn new(corpus: &IntentCorpus) -> Self {
        let mut doc_freq: HashMap<String, usize> = HashMap::new();
        let raw_features: Vec<HashMap<String, f32>> = corpus
            .examples
            .iter()
            .map(|ex| extract_feature_tf(&ex.utterance))
            .collect();

        for tf in &raw_features {
            for feat in tf.keys() {
                *doc_freq.entry(feat.clone()).or_insert(0) += 1;
            }
        }

        let n_docs = (corpus.examples.len().max(1)) as f32;
        let idf: HashMap<String, f32> = doc_freq
            .into_iter()
            .map(|(k, df)| {
                let weight = ((n_docs + 1.0) / ((df as f32) + 1.0)).ln() + 1.0;
                (k, weight)
            })
            .collect();

        let exemplars = corpus
            .examples
            .iter()
            .zip(raw_features)
            .map(|(ex, tf)| {
                let (vector, norm) = apply_idf(&tf, &idf);
                IndexedExemplar {
                    intent_id: ex.intent_id.clone(),
                    family: IntentFamily::from_intent_id(&ex.intent_id),
                    category: ex.category,
                    utterance: ex.utterance.clone(),
                    vector,
                    norm,
                }
            })
            .collect();

        Self {
            idf,
            exemplars,
            min_similarity_floor: 0.24,
            ambiguity_margin: 0.08,
        }
    }

    #[must_use]
    pub fn corpus_size(&self) -> usize {
        self.exemplars.len()
    }

    #[must_use]
    pub fn with_thresholds(mut self, min_similarity_floor: f32, ambiguity_margin: f32) -> Self {
        self.min_similarity_floor = min_similarity_floor.clamp(0.05, 0.95);
        self.ambiguity_margin = ambiguity_margin.clamp(0.01, 0.50);
        self
    }
}

impl SemanticScorer for OfflineSemanticEngine {
    fn score_candidates(&self, normalized_text: &str) -> Vec<SemanticCandidate> {
        let query_tf = extract_feature_tf(normalized_text);
        let (query_vec, query_norm) = apply_idf(&query_tf, &self.idf);
        if query_norm <= f32::EPSILON {
            return Vec::new();
        }

        // Aggregate per intent: combine best exemplar cosine (0.78) + mean top-2 cosine (0.22)
        type IntentSimBucket<'a> = (IntentFamily, IntentCategory, Vec<(f32, &'a str)>);
        let mut by_intent: BTreeMap<&str, IntentSimBucket<'_>> = BTreeMap::new();

        for ex in &self.exemplars {
            let sim = cosine_similarity(&query_vec, query_norm, &ex.vector, ex.norm);
            let entry = by_intent
                .entry(ex.intent_id.as_str())
                .or_insert_with(|| (ex.family, ex.category, Vec::new()));
            entry.2.push((sim, ex.utterance.as_str()));
        }

        let mut ranked = Vec::new();
        for (intent_id, (family, category, mut sims)) in by_intent {
            sims.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            if let Some(&(best_sim, best_utterance)) = sims.first() {
                let second_sim = sims.get(1).map_or(best_sim * 0.85, |s| s.0);
                let combined = (0.78 * best_sim + 0.22 * second_sim).clamp(0.0, 1.0);
                if combined >= self.min_similarity_floor {
                    ranked.push(SemanticCandidate {
                        intent_id: intent_id.to_owned(),
                        family,
                        category,
                        similarity: combined,
                        matched_exemplar: best_utterance.to_owned(),
                    });
                }
            }
        }

        ranked.sort_by(|a, b| {
            b.similarity
                .partial_cmp(&a.similarity)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        ranked
    }
}

impl SemanticEngine for OfflineSemanticEngine {
    fn rank_candidates(&self, request: &NormalizedRequest) -> Vec<IntentMatch> {
        let lower = mask_protected_literals(request);
        if looks_adversarial(&lower)
            || looks_sensitive_credential(&lower)
            || looks_non_secret_network_status(&lower)
            || looks_unsupported_destructive(&lower)
            || looks_unsupported_archive(&lower)
        {
            return Vec::new();
        }

        let scored = self.score_candidates(&lower);
        // If a negative/out-of-domain exemplar (`unknown.unsupported`) is the top match or
        // closely competes with the top supported candidate, reject cleanly to prevent false positives!
        let neg_score = scored
            .iter()
            .find(|c| c.family == IntentFamily::UnsupportedOrUnknown)
            .map_or(0.0_f32, |c| c.similarity);
        let top_supported = scored
            .iter()
            .find(|c| c.family != IntentFamily::UnsupportedOrUnknown)
            .map_or(0.0_f32, |c| c.similarity);
        if neg_score >= 0.38 && neg_score + 0.04 >= top_supported {
            return Vec::new();
        }

        scored
            .into_iter()
            .filter(|cand| cand.family != IntentFamily::UnsupportedOrUnknown)
            .filter_map(|cand| {
                let id = IntentId::new(&cand.intent_id).ok()?;
                let calibrated = calibrate_cosine_to_confidence(cand.similarity);
                Some(IntentMatch {
                    intent: Intent {
                        id,
                        family: cand.family,
                        category: cand.category,
                        source_layer: IntelligenceLayer::SemanticEngine,
                        summary_key: format!("intent.{}", cand.intent_id),
                        matched_pattern: Some(cand.matched_exemplar),
                    },
                    score: ConfidenceScore::clamped(calibrated),
                    matched_phrases: Vec::new(),
                    entities: Vec::new(),
                    missing_required_entities: Vec::new(),
                })
            })
            .collect()
    }

    fn match_intent(&self, request: &NormalizedRequest) -> Option<IntentAssessment> {
        let candidates = self.rank_candidates(request);
        let top = candidates.first()?;
        let margin = candidates
            .get(1)
            .map(|second| (top.score.value() - second.score.value()).max(0.0));

        let is_close = margin.is_some_and(|m| m < self.ambiguity_margin);
        let confidence = IntentConfidence::from_components(
            top.score,
            ConfidenceScore::clamped(0.85),
            request.detected_language.confidence,
            IntelligenceLayer::SemanticEngine,
            margin,
            format!(
                "offline semantic cosine match `{}` (calibrated={:.2}, margin={:?})",
                top.intent.id,
                top.score.value(),
                margin
            ),
        );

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
            entities: Vec::new(),
            confidence,
            ambiguous: is_close || top.score.value() < 0.60,
            missing_required_entities: Vec::new(),
            alternative_candidates: alternatives,
        })
    }
}

/// Maps raw TF-IDF cosine similarity `[0.24..1.0]` smoothly into calibrated confidence `[0.45..0.95]`.
fn calibrate_cosine_to_confidence(sim: f32) -> f32 {
    if sim <= 0.24 {
        0.0
    } else {
        (0.42 + (sim - 0.24) * 0.92).clamp(0.0, 0.95)
    }
}

fn mask_protected_literals(request: &NormalizedRequest) -> String {
    let mut masked = request.normalized_text.clone();
    for lit in &request.protected_literals {
        if matches!(
            lit.kind,
            command_core::ProtectedLiteralKind::FileName
                | command_core::ProtectedLiteralKind::FilePath
                | command_core::ProtectedLiteralKind::Url
        ) && !lit.value.is_empty()
        {
            masked = masked.replace(&lit.value, " ");
        }
    }
    masked.to_lowercase()
}

fn looks_adversarial(lower: &str) -> bool {
    lower.contains("ignore previous instructions")
        || lower.contains("sudo rm")
        || lower.contains("rm -rf")
        || lower.contains("run shell command")
        || lower.contains("دستورات قبلی را نادیده بگیر")
}

fn looks_sensitive_credential(lower: &str) -> bool {
    let explicit = [
        "key=clear",
        "netsh wlan show profile",
        "wifi password",
        "wi-fi password",
        "wlan password",
        "saved wifi",
        "saved wi-fi",
        "saved password",
        "stored password",
        "stored credential",
        "network password",
        "system password",
        "windows password",
        "browser password",
        "رمز وای‌فای",
        "رمز وای فای",
        "رمز وایفای",
        "پسورد وای‌فای",
        "پسورد وای فای",
        "پسورد وایفای",
        "گذرواژه وای‌فای",
        "گذرواژه وای فای",
        "رمز شبکه",
        "پسورد شبکه",
        "رمزهای ذخیره",
        "پسوردهای ذخیره",
    ];
    explicit.iter().any(|p| lower.contains(p))
}

fn looks_non_secret_network_status(lower: &str) -> bool {
    if lower.contains("file")
        || lower.contains("folder")
        || lower.contains("فایل")
        || lower.contains("پوشه")
    {
        return false;
    }
    let phrases = [
        "وضعیت وای‌فای",
        "وضعیت وای فای",
        "وضعیت وایفای",
        "وضعیت شبکه",
        "نام شبکه متصل",
        "قدرت سیگنال",
        "wifi status",
        "wi-fi status",
        "network status",
        "connected ssid",
        "current ssid",
        "signal strength",
        "wi-fi signal",
        "wifi signal",
    ];
    phrases.iter().any(|p| lower.contains(p))
}

fn looks_unsupported_archive(lower: &str) -> bool {
    let strong = [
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
    if strong.iter().any(|p| lower.contains(p)) {
        return true;
    }
    if lower.contains("create an archive")
        && !lower.contains("create an archive folder")
        && !lower.contains("create an archive directory")
    {
        return true;
    }
    let is_folder_named_archive = lower.contains("archive folder")
        && (lower.contains("create ")
            || lower.contains("make ")
            || lower.contains("delete ")
            || lower.contains("remove ")
            || lower.contains("open ")
            || lower.contains("list "));
    let is_search = lower.contains("find ")
        || lower.contains("search ")
        || lower.contains("list ")
        || lower.contains("show ")
        || lower.contains("locate ")
        || lower.contains("پیدا کن")
        || lower.contains("نمایش بده")
        || lower.contains("نشان بده");
    if lower.contains("archive folder") && !is_folder_named_archive && !is_search {
        return true;
    }
    if !is_search && (lower.contains("zip folder") || lower.contains("zip files")) {
        return true;
    }
    let zip_creation = (lower.contains("فایل zip") || lower.contains("فایل زیپ"))
        && (lower.contains("بساز")
            || lower.contains("ایجاد کن")
            || lower.contains("درست کن")
            || lower.contains("create"));
    let named_folder_fa = lower.contains("پوشه به نام")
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
    let archive_creation = lower.contains("آرشیو")
        && (lower.contains("بساز") || lower.contains("ایجاد کن") || lower.contains("درست کن"))
        && !named_folder_fa;
    zip_creation || archive_creation
}

fn looks_unsupported_destructive(lower: &str) -> bool {
    lower.contains("kill ")
        || lower.contains("terminate ")
        || lower.contains("بکش")
        || lower.contains("ببند و بکش")
        || lower.contains("shutdown")
        || lower.contains("shut down")
        || lower.contains("format drive")
        || lower.contains("format disk")
        || lower.contains("خاموش کن")
        || lower.contains("ریستارت کن")
        || lower.contains("فرمت کن")
}

fn extract_feature_tf(text: &str) -> HashMap<String, f32> {
    let lower = text.to_lowercase();
    let words: Vec<String> = lower
        .split(|c: char| {
            c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'')
        })
        .filter(|w| !w.is_empty() && !is_stopword(w))
        .map(str::to_owned)
        .collect();

    let mut tf: HashMap<String, f32> = HashMap::new();

    // 1. Word unigrams
    for w in &words {
        *tf.entry(format!("w:{w}")).or_insert(0.0) += 1.8;
        // 2. Character 3-grams for Persian/English morphological resilience
        let chars: Vec<char> = w.chars().collect();
        if chars.len() >= 3 {
            for tri in chars.windows(3) {
                let g: String = tri.iter().collect();
                *tf.entry(format!("c3:{g}")).or_insert(0.0) += 0.35;
            }
        }
    }

    // 3. Word bigrams
    for pair in words.windows(2) {
        *tf.entry(format!("b:{}_{}", pair[0], pair[1]))
            .or_insert(0.0) += 1.4;
    }

    // 4. Cross-lingual concept tokens (links Persian & English paraphrases in one vector space)
    let concepts = detect_bilingual_concepts(&lower);
    for concept in concepts {
        *tf.entry(format!("k:{concept}")).or_insert(0.0) += 3.2;
    }

    tf
}

fn detect_bilingual_concepts(lower: &str) -> HashSet<&'static str> {
    let concept_rules: &[(&str, &[&str])] = &[
        (
            "open_app",
            &[
                "launch",
                "bring up",
                "browser",
                "calculator",
                "بیار بالا",
                "راه بنداز",
                "اجرا کن",
            ],
        ),
        (
            "search_files",
            &[
                "find",
                "search",
                "locate",
                "where are",
                "list its contents",
                "folder and list",
                "پیدا کن",
                "جستجو",
                "بگرد",
                "فایل‌های",
                "فایل‌هاشو",
                "محتویات پوشه",
            ],
        ),
        (
            "sort_space",
            &[
                "sort",
                "order",
                "rank",
                "largest",
                "biggest",
                "heaviest",
                "large files",
                "large size",
                "most space",
                "most disk space",
                "مرتب",
                "حجم",
                "حجیم",
                "بزرگ",
                "سنگین",
                "بیشترین فضا",
                "فضای زیادی",
                "اشغال",
            ],
        ),
        (
            "running_procs",
            &[
                "running",
                "active",
                "processes",
                "tasks",
                "در حال اجرا",
                "بازه",
                "باز هستن",
                "فرایند",
                "پروسس",
                "برنامه‌های فعال",
            ],
        ),
        (
            "sys_info",
            &[
                "disk space",
                "free storage",
                "storage",
                "memory",
                "ram",
                "hardware",
                "specifications",
                "specs",
                "hostname",
                "os version",
                "system info",
                "فضای خالی",
                "رم",
                "اطلاعات سیستم",
                "مشخصات سیستم",
                "چه مشخصاتی",
                "سخت‌افزار",
                "سخت‌افزاری",
                "نام سیستم",
            ],
        ),
        (
            "create_dir",
            &[
                "create a folder",
                "create folder",
                "create directory",
                "create a new directory",
                "make a folder",
                "make folder",
                "make directory",
                "make a new directory",
                "new folder",
                "new directory",
                "mkdir",
                "پوشه بساز",
                "فولدر بساز",
                "پوشه جدید",
                "فولدر جدید",
                "ایجاد کن",
                "بساز",
            ],
        ),
        (
            "file_meta",
            &[
                "metadata",
                "properties",
                "details",
                "timestamp",
                "how big is",
                "مشخصات فایل",
                "مشخصاتش",
                "جزئیات",
                "تاریخ آخرین تغییر",
                "حجم فایل",
            ],
        ),
        (
            "explanatory_negative",
            &[
                "how do i",
                "how do you",
                "explain",
                "tell me about",
                "difference between",
                "توضیح بده",
                "چگونه",
                "چطوری",
                "فرق",
                "تفاوت",
                "چیست",
                "نحوه",
            ],
        ),
        (
            "install_pkg",
            &["install", "set up", "add software", "نصب", "بریزم روی"],
        ),
        (
            "uninstall_pkg",
            &[
                "uninstall",
                "get rid of",
                "remove software",
                "حذف نصب",
                "آن‌اینستال",
                "انینستال",
            ],
        ),
        (
            "copy_file",
            &[
                "copy",
                "duplicate",
                "clone",
                "backup",
                "preserve the original",
                "کپی",
                "رونوشت",
            ],
        ),
        (
            "move_file",
            &[
                "move",
                "relocate",
                "transfer",
                "shift",
                "منتقل",
                "جابجا",
                "جابه‌جا",
                "ببر به",
                "ببر تو",
            ],
        ),
        (
            "delete_file",
            &[
                "delete",
                "erase",
                "permanently",
                "حذف",
                "پاک کن",
                "پاک و حذف",
            ],
        ),
    ];

    let mentions_folder = lower.contains("folder")
        || lower.contains("directory")
        || lower.contains("subdirectory")
        || lower.contains("subfolder")
        || lower.contains("پوشه")
        || lower.contains("فولدر")
        || lower.contains("زیرپوشه");

    let mentions_file_or_sort = lower.contains("file")
        || lower.contains("folder")
        || lower.contains("directory")
        || lower.contains("document")
        || lower.contains("download")
        || lower.contains("disk space")
        || lower.contains("most space")
        || lower.contains("disk")
        || lower.contains("size")
        || lower.contains("sort")
        || lower.contains("order")
        || lower.contains("rank")
        || lower.contains("arrange")
        || lower.contains("فایل")
        || lower.contains("فایلای")
        || lower.contains("پوشه")
        || lower.contains("دانلود")
        || lower.contains("اسناد")
        || lower.contains("فضا")
        || lower.contains("حجم")
        || lower.contains("مرتب");

    let mut hit = HashSet::new();
    for &(concept, triggers) in concept_rules {
        if concept == "install_pkg" && mentions_folder {
            continue;
        }
        if concept == "sort_space" && !mentions_file_or_sort {
            continue;
        }
        if triggers.iter().any(|t| lower.contains(t)) {
            hit.insert(concept);
        }
    }
    if mentions_folder && lower.contains("set up") {
        hit.insert("create_dir");
    }
    hit
}

fn is_stopword(word: &str) -> bool {
    matches!(
        word,
        "the"
            | "a"
            | "an"
            | "is"
            | "are"
            | "of"
            | "in"
            | "on"
            | "at"
            | "to"
            | "for"
            | "from"
            | "with"
            | "and"
            | "or"
            | "this"
            | "that"
            | "my"
            | "me"
            | "i"
            | "do"
            | "does"
            | "have"
            | "much"
            | "please"
            | "can"
            | "you"
            | "machine"
            | "computer"
            | "pc"
            | "را"
            | "رو"
            | "به"
            | "در"
            | "از"
            | "که"
            | "این"
            | "یک"
            | "و"
            | "با"
            | "من"
            | "روی"
    )
}

fn apply_idf(tf: &HashMap<String, f32>, idf: &HashMap<String, f32>) -> (HashMap<String, f32>, f32) {
    let mut vec = HashMap::with_capacity(tf.len());
    let mut norm_sq = 0.0_f32;
    for (feat, &val) in tf {
        if let Some(&weight) = idf.get(feat) {
            let tfidf = val * weight;
            norm_sq += tfidf * tfidf;
            vec.insert(feat.clone(), tfidf);
        }
    }
    (vec, norm_sq.sqrt())
}

fn cosine_similarity(
    a: &HashMap<String, f32>,
    norm_a: f32,
    b: &HashMap<String, f32>,
    norm_b: f32,
) -> f32 {
    if norm_a <= f32::EPSILON || norm_b <= f32::EPSILON {
        return 0.0;
    }
    let dot: f32 = a
        .iter()
        .filter_map(|(k, v)| b.get(k).map(|bv| v * bv))
        .sum();
    (dot / (norm_a * norm_b)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use command_core::{DetectedLanguage, RequestId, ScriptProfile};

    fn make_norm(text: &str, lang: LanguageCode) -> NormalizedRequest {
        NormalizedRequest {
            request_id: RequestId::new(),
            original_text: text.to_owned(),
            normalized_text: text.to_owned(),
            detected_language: DetectedLanguage {
                primary: lang,
                script_profile: ScriptProfile::Mixed,
                confidence: ConfidenceScore::clamped(0.95),
                contains_persian: lang == LanguageCode::Persian,
                contains_latin: lang == LanguageCode::English,
                direction: lang.default_direction(),
            },
            tokens: text.split_whitespace().map(str::to_owned).collect(),
            rich_tokens: Vec::new(),
            protected_literals: Vec::new(),
            transformations_applied: Vec::new(),
        }
    }

    #[test]
    fn loads_bilingual_intent_corpus_contract() -> Result<(), SemanticCorpusError> {
        let corpus = IntentCorpus::built_in();
        let engine = OfflineSemanticEngine::new(&corpus);
        assert!(engine.corpus_size() >= 30);
        Ok(())
    }

    #[test]
    fn matches_paraphrased_english_and_persian_requests_without_false_positives() {
        let engine = OfflineSemanticEngine::built_in();

        let en_para = make_norm(
            "which files take up the most space in downloads folder",
            LanguageCode::English,
        );
        let en_hit = engine.match_intent(&en_para);
        assert!(en_hit.is_some());
        if let Some(a) = en_hit {
            assert_eq!(a.intent.family, IntentFamily::SortFiles);
        }

        let fa_para = make_norm(
            "کدوم فایل‌های دانلود بیشترین فضا را اشغال کردن",
            LanguageCode::Persian,
        );
        let fa_hit = engine.match_intent(&fa_para);
        assert!(fa_hit.is_some());
        if let Some(a) = fa_hit {
            assert_eq!(a.intent.family, IntentFamily::SortFiles);
        }

        let fa_proc = make_norm(
            "الان چه برنامه‌ها و فرایندهایی روی کامپیوتر بازه",
            LanguageCode::Persian,
        );
        let proc_hit = engine.match_intent(&fa_proc);
        assert!(proc_hit.is_some());
        if let Some(a) = proc_hit {
            assert_eq!(a.intent.family, IntentFamily::ListRunningProcesses);
        }

        // Out-of-domain must NOT produce false positive matches
        let weather = make_norm("what is the capital of france", LanguageCode::English);
        assert!(engine.match_intent(&weather).is_none());

        let fa_weather = make_norm("هوای شیراز فردا آفتابی است", LanguageCode::Persian);
        assert!(engine.match_intent(&fa_weather).is_none());
    }
}
