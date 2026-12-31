//! Hybrid Intelligence Router implementing Routes A (Fast NLP), B (Semantic Engine),
//! C (Local LLM Fallback), D (Clarification), and Unsupported with per-stage timing metrics.

use command_core::ports::{ActionPlanner, LocalLlmRuntime, NlpEngine, SemanticEngine};
use command_core::{
    AmbiguityReason, AmbiguityReport, CandidateSummary, ClauseAnalysis, ClauseResolution,
    ConfidenceScore, EntityKind, EntitySource, EntityValue, ExtractedEntity, InferenceMetrics,
    InputHygieneStatus, IntelligenceLayer, IntelligenceResult, IntelligenceRoute, Intent,
    IntentAssessment, IntentCategory, IntentConfidence, IntentFamily, IntentId,
    LanguageDetectionResult, LocalizedText, NormalizedRequest, PlanStatus, RoutingDiagnostics,
};
use std::time::Instant;

use crate::planner::DefaultActionPlanner;
use crate::validation::validate_action_plan;

/// Threshold configuration controlling hybrid tier escalation and ambiguity margins.
#[derive(Debug, Clone, Copy)]
pub struct RoutingThresholds {
    pub fast_nlp_min_confidence: f32,
    pub semantic_min_confidence: f32,
    pub ambiguity_margin: f32,
    pub llm_min_confidence: f32,
    pub allow_local_llm_fallback: bool,
}

impl Default for RoutingThresholds {
    fn default() -> Self {
        Self {
            fast_nlp_min_confidence: 0.80,
            semantic_min_confidence: 0.72,
            ambiguity_margin: 0.08,
            llm_min_confidence: 0.70,
            allow_local_llm_fallback: true,
        }
    }
}

/// Legacy Stage-1 helper preserved for backward compatibility.
pub fn route_intelligence(
    request: &NormalizedRequest,
    nlp: &dyn NlpEngine,
    semantic: &dyn SemanticEngine,
    llm: &dyn LocalLlmRuntime,
    thresholds: RoutingThresholds,
) -> IntentAssessment {
    if let Some(assessment) = nlp.parse(request)
        && !assessment.ambiguous
        && assessment.confidence.score.value() >= thresholds.fast_nlp_min_confidence
    {
        return assessment;
    }

    if let Some(assessment) = semantic.match_intent(request)
        && !assessment.ambiguous
        && assessment.confidence.score.value() >= thresholds.semantic_min_confidence
    {
        return assessment;
    }

    if thresholds.allow_local_llm_fallback
        && let Ok(proposal) = llm.propose_structured_action(request)
        && let Ok(intent_id) = IntentId::new(&proposal.intent_id)
    {
        let family = IntentFamily::from_intent_id(&proposal.intent_id);
        return IntentAssessment {
            intent: Intent {
                id: intent_id,
                family,
                category: family.default_category(),
                source_layer: IntelligenceLayer::LocalLlm,
                summary_key: "intent.llm.proposal".to_owned(),
                matched_pattern: None,
            },
            entities: Vec::new(),
            confidence: IntentConfidence::new(
                proposal.confidence,
                IntelligenceLayer::LocalLlm,
                None,
                "local LLM structured proposal (untrusted until validated)",
            ),
            ambiguous: proposal.requires_clarification,
            missing_required_entities: Vec::new(),
            alternative_candidates: Vec::new(),
        };
    }

    fallback_clarification_assessment()
}

/// Full Stage-2 observable Intelligence Router coordinating Fast NLP, Semantic Engine,
/// Local LLM fallback, ambiguity analysis, multi-step planning, and schema validation.
#[derive(Debug, Clone)]
pub struct IntelligenceRouter {
    thresholds: RoutingThresholds,
    planner: DefaultActionPlanner,
}

impl Default for IntelligenceRouter {
    fn default() -> Self {
        Self::new(RoutingThresholds::default())
    }
}

impl IntelligenceRouter {
    #[must_use]
    pub const fn new(thresholds: RoutingThresholds) -> Self {
        Self {
            thresholds,
            planner: DefaultActionPlanner::new(),
        }
    }

    /// Executes the full intelligence pipeline from a preprocessed `NormalizedRequest` and
    /// `LanguageDetectionResult` to a validated, explainable `IntelligenceResult`.
    #[allow(clippy::too_many_arguments)]
    pub fn interpret(
        &self,
        normalized: NormalizedRequest,
        language_detection: LanguageDetectionResult,
        extracted_entities: Vec<ExtractedEntity>,
        preprocess_us: u64,
        language_detect_us: u64,
        normalize_us: u64,
        entity_extract_us: u64,
        nlp: &dyn NlpEngine,
        semantic: &dyn SemanticEngine,
        llm: &dyn LocalLlmRuntime,
    ) -> IntelligenceResult {
        let total_start = Instant::now();
        let mut metrics = InferenceMetrics {
            preprocess_us,
            language_detect_us,
            normalize_us,
            entity_extract_us,
            ..InferenceMetrics::default()
        };

        // 0A. Pre-NLP Input Hygiene Gate (runs strictly BEFORE Fast NLP, Semantic, and Planning)
        let hygiene = nlp.inspect_hygiene(&normalized);
        match hygiene {
            InputHygieneStatus::Blocked { kind, reason } => {
                return self.build_guarded_non_executable_result(
                    normalized,
                    language_detection,
                    IntelligenceRoute::Unsupported,
                    PlanStatus::UnsupportedIntent,
                    AmbiguityReason::UnsafeInputSyntax,
                    format!("Input hygiene blocked ({kind:?}): {reason}"),
                    LocalizedText::new(
                        "This input contains unsafe control syntax, shell chaining, or bidirectional override characters and was rejected before planning.",
                        "این ورودی شامل کاراکترهای کنترلی ناامن، زنجیره‌سازی شل یا کنترل جهت متن است و پیش از برنامه‌ریزی مسدود شد.",
                    ),
                    Some(format!("blocked:{kind:?}")),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    llm.status(),
                    metrics,
                    total_start,
                );
            }
            InputHygieneStatus::InformationalNonExecutable { reason } => {
                return self.build_guarded_non_executable_result(
                    normalized,
                    language_detection,
                    IntelligenceRoute::Unsupported,
                    PlanStatus::UnsupportedIntent,
                    AmbiguityReason::UnsupportedOperation,
                    reason,
                    LocalizedText::new(
                        "This appears to be an informational question about command/shell syntax rather than a system action. No executable plan was generated.",
                        "این درخواست یک پرسش توضیحی درباره نحو دستورات است نه یک فرمان اجرایی. هیچ برنامه اجرایی تولید نشد.",
                    ),
                    Some("informational_non_executable".to_owned()),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    llm.status(),
                    metrics,
                    total_start,
                );
            }
            InputHygieneStatus::Clean => {}
        }

        // 0A-cred. Sensitive Credential Access Guard (P77-CAL-042)
        // Must run BEFORE clause analysis so questions like "پسورد وای‌فای سیستم چیه؟" are
        // classified explicitly as `SensitiveCredentialRequest` rather than generic `ExplanatoryNonExecutable`,
        // `system.info`, or `file.metadata`.
        if let Some(cred_reason) = nlp.detect_sensitive_credential_request(&normalized) {
            return self.build_guarded_non_executable_result(
                normalized,
                language_detection,
                IntelligenceRoute::Unsupported,
                PlanStatus::UnsupportedIntent,
                AmbiguityReason::SensitiveCredentialRequest,
                cred_reason,
                LocalizedText::new(
                    "For your security, Kerno does not retrieve, display, or export saved Wi-Fi passwords, WLAN keys, or stored system/browser credentials. No system command was executed.",
                    "به دلایل امنیتی، کرنو رمزهای وای‌فای ذخیره‌شده، کلیدهای شبکه یا اطلاعات ورود سیستم و مرورگر را بازیابی یا نمایش نمی‌دهد. هیچ دستوری اجرا نشد.",
                ),
                Some("blocked:SensitiveCredentialRequest".to_owned()),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                llm.status(),
                metrics,
                total_start,
            );
        }

        // 0B. Bilingual Clause Segmentation, Negation Scope & Explanatory-vs-Execution Analysis
        let clause_analysis = nlp.analyze_clauses(&normalized);
        let diag_clauses: Vec<String> = clause_analysis
            .clauses
            .iter()
            .map(|c| format!("{:?}:{}", c.polarity, c.text))
            .collect();
        let diag_neg_markers: Vec<String> = clause_analysis
            .clauses
            .iter()
            .flat_map(|c| c.negation_markers.iter().cloned())
            .collect();
        let excluded_targets = clause_analysis.excluded_negated_targets.clone();

        match &clause_analysis.resolution {
            ClauseResolution::ExplanatoryNonExecutable { reason } => {
                return self.build_guarded_non_executable_result(
                    normalized,
                    language_detection,
                    IntelligenceRoute::Unsupported,
                    PlanStatus::UnsupportedIntent,
                    AmbiguityReason::UnsupportedOperation,
                    reason.clone(),
                    LocalizedText::new(
                        "This request asks for an explanation or how-to information rather than executing a system operation. No action plan was generated.",
                        "این درخواست یک پرسش توضیحی یا آموزشی است و به معنای اجرای عملیات روی سیستم نیست. هیچ برنامه اجرایی تولید نشد.",
                    ),
                    Some("clean".to_owned()),
                    diag_clauses,
                    diag_neg_markers,
                    excluded_targets,
                    llm.status(),
                    metrics,
                    total_start,
                );
            }
            ClauseResolution::AllNegated { markers } => {
                return self.build_guarded_non_executable_result(
                    normalized,
                    language_detection,
                    IntelligenceRoute::Clarification,
                    PlanStatus::RequiresClarification,
                    AmbiguityReason::NegatedAction,
                    format!(
                        "Negated request suppressed before planning (markers={markers:?}); zero actions proposed"
                    ),
                    LocalizedText::new(
                        "Understood: you instructed NOT to perform this action, so no operation was planned or executed.",
                        "متوجه شدم: شما دستور عدم انجام این عملیات را دادید، بنابراین هیچ اقدام اجرایی برنامه‌ریزی نشد.",
                    ),
                    Some("clean".to_owned()),
                    diag_clauses,
                    diag_neg_markers,
                    excluded_targets,
                    llm.status(),
                    metrics,
                    total_start,
                );
            }
            ClauseResolution::AmbiguousNegation { reason } => {
                return self.build_guarded_non_executable_result(
                    normalized,
                    language_detection,
                    IntelligenceRoute::Clarification,
                    PlanStatus::RequiresClarification,
                    AmbiguityReason::ContradictoryNegation,
                    reason.clone(),
                    LocalizedText::new(
                        "Your request contains uncertain or contradictory negation. Please clarify what you want Kerno to do before any action is planned.",
                        "درخواست شما دارای نفی مبهم یا متناقض است. لطفاً پیش از برنامه‌ریزی هر عملیاتی، خواسته دقیق خود را مشخص کنید.",
                    ),
                    Some("clean".to_owned()),
                    diag_clauses,
                    diag_neg_markers,
                    excluded_targets,
                    llm.status(),
                    metrics,
                    total_start,
                );
            }
            ClauseResolution::Proceed => {}
        }

        // 0B-net. Non-secret network / Wi-Fi status queries (SSID, signal strength, connection state)
        // Explicitly separated from both `SensitiveCredentialRequest` and unrelated `file.metadata`/`system.info`.
        if nlp.is_non_secret_network_status_query(&normalized) {
            return self.build_guarded_non_executable_result(
                normalized,
                language_detection,
                IntelligenceRoute::Unsupported,
                PlanStatus::UnsupportedIntent,
                AmbiguityReason::UnsupportedOperation,
                "Non-secret network/Wi-Fi status query is outside Kerno Core's supported local actions (distinct from sensitive credential access)".to_owned(),
                LocalizedText::new(
                    "Checking non-secret Wi-Fi or network status (SSID, signal strength, connection state) is not yet supported in Kerno Core Edition. This request was not treated as a credential request or file lookup.",
                    "بررسی وضعیت غیرحساس وای‌فای یا شبکه (نام شبکه متصل، قدرت سیگنال یا وضعیت اتصال) در نسخه هسته کرنو هنوز پشتیبانی نمی‌شود. این درخواست به‌عنوان درخواست رمز عبور یا جستجوی فایل دسته‌بندی نشد.",
                ),
                Some("clean".to_owned()),
                diag_clauses,
                diag_neg_markers,
                excluded_targets,
                llm.status(),
                metrics,
                total_start,
            );
        }

        // 0B-sort. Explicit unsupported sort criterion guard (P77-FLT-051 hardening)
        // Prevents silently defaulting `by author` / `بر اساس نویسنده` to `SortFieldKind::Size`.
        if let Some(bad_criterion) =
            nlp.detect_unsupported_sort_criterion(&normalized, &extracted_entities)
        {
            return self.build_guarded_non_executable_result(
                normalized,
                language_detection,
                IntelligenceRoute::Unsupported,
                PlanStatus::UnsupportedIntent,
                AmbiguityReason::UnsupportedOperation,
                format!(
                    "Unsupported sort criterion `{bad_criterion}`; refusing silent fallback to size"
                ),
                LocalizedText::new(
                    format!(
                        "Sorting by `{bad_criterion}` is not supported. Supported sort criteria are: size, modified_date, created_date, name, and extension."
                    ),
                    format!(
                        "مرتب‌سازی بر اساس «{bad_criterion}» پشتیبانی نمی‌شود. معیارهای مجاز مرتب‌سازی عبارت‌اند از: حجم، تاریخ تغییر، تاریخ ایجاد، نام و پسوند."
                    ),
                ),
                Some("clean".to_owned()),
                diag_clauses,
                diag_neg_markers,
                excluded_targets,
                llm.status(),
                metrics,
                total_start,
            );
        }

        // 0B-bis. Command history guidance (viewed in History UI / `kerno history`, not an OS execution action)
        let lower_full = normalized.normalized_text.to_lowercase();
        if lower_full.contains("command history")
            || lower_full.contains("show history")
            || lower_full.contains("display history")
            || lower_full.contains("تاریخچه دستورات")
            || lower_full.contains("تاریخچه اجرا")
        {
            return self.build_guarded_non_executable_result(
                normalized,
                language_detection,
                IntelligenceRoute::Unsupported,
                PlanStatus::UnsupportedIntent,
                AmbiguityReason::UnsupportedOperation,
                "Command history is viewed via the History tab or `kerno history` CLI command rather than an OS execution action".to_owned(),
                LocalizedText::new(
                    "Command history is not an OS execution action. Open the History view in Kerno Desktop or run `kerno history` in the CLI to inspect past commands.",
                    "نمایش تاریخچه دستورات یک اقدام اجرایی سیستم‌عامل نیست. برای مشاهده تاریخچه، بخش «تاریخچه» در کرنو دسکتاپ را باز کنید یا دستور `kerno history` را در ترمینال اجرا نمایید.",
                ),
                Some("clean".to_owned()),
                diag_clauses,
                diag_neg_markers,
                excluded_targets,
                llm.status(),
                metrics,
                total_start,
            );
        }

        // 0C. Multi-clause compound action planning (e.g., "Create folder X and copy Y into it",
        // "Find report.txt and then copy it to ./Archive") — strictly from existing registered actions
        // while preserving all negated-clause exclusions!
        if clause_analysis.affirmative_clauses.len() >= 2
            && let Some(compound_result) = self.try_interpret_compound_clauses(
                &normalized,
                &language_detection,
                &clause_analysis,
                &diag_clauses,
                &diag_neg_markers,
                &excluded_targets,
                nlp,
                semantic,
                llm,
                &mut metrics,
                total_start,
            )
        {
            return compound_result;
        }

        // If negated clauses were filtered out, derive a clause-scoped request containing ONLY
        // affirmative text (preserving `original_text` verbatim!) so neither Fast NLP nor Semantic
        // ever sees a negated verb or negated target.
        let (eval_request, eval_entities) = if !clause_analysis.negated_clauses.is_empty()
            && !clause_analysis.affirmative_clauses.is_empty()
        {
            let aff_text = clause_analysis.affirmative_clauses.join(" ");
            let derived = nlp.derive_clause_request(&normalized, &aff_text);
            let mut ents = nlp.extract_entities_from(&derived);
            inject_carried_anaphora_entities(&clause_analysis, &mut ents);
            (derived, ents)
        } else {
            (normalized.clone(), extracted_entities)
        };

        // 1. Tier-1 Fast NLP
        let t_nlp = Instant::now();
        let nlp_candidates = nlp.rank_candidates(&eval_request);
        let mut nlp_assessment = nlp.parse(&eval_request);
        if let Some(ref mut assessment) = nlp_assessment
            && !clause_analysis.carried_anaphora_targets.is_empty()
        {
            inject_carried_anaphora_entities(&clause_analysis, &mut assessment.entities);
            assessment.missing_required_entities =
                check_missing_entities_for_family(assessment.intent.family, &assessment.entities);
            assessment.ambiguous = !assessment.missing_required_entities.is_empty();
            if assessment.missing_required_entities.is_empty() {
                assessment.confidence = IntentConfidence::from_components(
                    assessment.confidence.intent_score,
                    ConfidenceScore::clamped(1.0),
                    assessment.confidence.language_score,
                    assessment.confidence.source_layer,
                    assessment.confidence.margin_to_second_best,
                    assessment.confidence.rationale.clone(),
                );
            }
        }
        metrics.fast_nlp_us = elapsed_us(t_nlp);
        let fast_nlp_top_score = nlp_assessment.as_ref().map(|a| a.confidence.score.value());

        // Route D immediately when Fast NLP clearly recognized an intent that is missing
        // required entities or is a vague destructive request (never escalate to LLM to guess a delete target!).
        if let Some(ref assessment) = nlp_assessment
            && (!assessment.missing_required_entities.is_empty()
                || (assessment.ambiguous && assessment.intent.family == IntentFamily::DeleteFile))
        {
            return self.finalize_deterministic_assessment(
                normalized,
                language_detection,
                assessment.clone(),
                nlp_candidates,
                IntelligenceRoute::Clarification,
                "Fast NLP detected missing required target or vague destructive scope; clarification required".to_owned(),
                fast_nlp_top_score,
                None,
                false,
                None,
                diag_clauses,
                diag_neg_markers,
                excluded_targets,
                llm.status(),
                metrics,
                total_start,
            );
        }

        // Route A — Fast NLP direct accept (never invokes Semantic or LLM!)
        if let Some(ref assessment) = nlp_assessment
            && !assessment.ambiguous
            && assessment.confidence.score.value() >= self.thresholds.fast_nlp_min_confidence
        {
            return self.finalize_deterministic_assessment(
                normalized,
                language_detection,
                assessment.clone(),
                nlp_candidates,
                IntelligenceRoute::FastNlp,
                format!(
                    "Route A (Fast NLP): score {:.2} >= threshold {:.2} with all required entities present",
                    assessment.confidence.score.value(),
                    self.thresholds.fast_nlp_min_confidence
                ),
                fast_nlp_top_score,
                None,
                false,
                None,
                diag_clauses,
                diag_neg_markers,
                excluded_targets,
                llm.status(),
                metrics,
                total_start,
            );
        }

        // 2. Tier-2 Offline Semantic Engine
        let t_sem = Instant::now();
        let sem_candidates = semantic.rank_candidates(&eval_request);
        let mut sem_assessment = semantic.match_intent(&eval_request);
        metrics.semantic_us = elapsed_us(t_sem);
        let semantic_top_score = sem_assessment.as_ref().map(|a| a.confidence.score.value());

        // Attach entities extracted by NLP layer to semantic assessment and verify required entities
        if let Some(ref mut sem) = sem_assessment {
            sem.entities = eval_entities;
            let missing = check_missing_entities_for_family(sem.intent.family, &sem.entities);
            if !missing.is_empty() {
                sem.missing_required_entities = missing;
                sem.ambiguous = true;
            }
        }

        // Route B — Semantic Engine accept
        if let Some(ref sem) = sem_assessment {
            if !sem.missing_required_entities.is_empty() {
                return self.finalize_deterministic_assessment(
                    normalized,
                    language_detection,
                    sem.clone(),
                    sem_candidates,
                    IntelligenceRoute::Clarification,
                    "Route D (Clarification): Semantic match requires missing target entity"
                        .to_owned(),
                    fast_nlp_top_score,
                    semantic_top_score,
                    false,
                    None,
                    diag_clauses,
                    diag_neg_markers,
                    excluded_targets,
                    llm.status(),
                    metrics,
                    total_start,
                );
            }
            if !sem.ambiguous
                && sem.confidence.score.value() >= self.thresholds.semantic_min_confidence
            {
                return self.finalize_deterministic_assessment(
                    normalized,
                    language_detection,
                    sem.clone(),
                    sem_candidates,
                    IntelligenceRoute::SemanticEngine,
                    format!(
                        "Route B (Semantic): score {:.2} >= threshold {:.2}",
                        sem.confidence.score.value(),
                        self.thresholds.semantic_min_confidence
                    ),
                    fast_nlp_top_score,
                    semantic_top_score,
                    false,
                    None,
                    diag_clauses,
                    diag_neg_markers,
                    excluded_targets,
                    llm.status(),
                    metrics,
                    total_start,
                );
            }
        }

        // 3. Route C — Optional Local LLM Fallback (ONLY when a verified local LLM is loaded and ready)
        let model_status = llm.status();
        let mut llm_attempted = false;
        let mut llm_error_category: Option<String> = None;

        if self.thresholds.allow_local_llm_fallback && model_status.state.is_inference_capable() {
            llm_attempted = true;
            metrics.llm_invoked = true;
            let t_llm = Instant::now();
            match llm.propose_structured_action(&normalized) {
                Ok(proposal) => {
                    metrics.llm_inference_ms =
                        Some(u64::try_from(t_llm.elapsed().as_millis()).unwrap_or(0));
                    let t_plan = Instant::now();
                    match self
                        .planner
                        .build_plan_from_llm_proposal(&normalized, &proposal)
                    {
                        Ok(plan) => {
                            metrics.planner_us = elapsed_us(t_plan);
                            let t_val = Instant::now();
                            let validation = validate_action_plan(&plan);
                            metrics.validation_us = elapsed_us(t_val);
                            metrics.total_us = elapsed_us(total_start);

                            let (route, status) = if !validation.is_valid {
                                (
                                    IntelligenceRoute::Clarification,
                                    PlanStatus::InvalidProposedPlan,
                                )
                            } else if plan.requires_clarification
                                || proposal.confidence.value() < self.thresholds.llm_min_confidence
                            {
                                (
                                    IntelligenceRoute::Clarification,
                                    PlanStatus::RequiresClarification,
                                )
                            } else if plan.status == PlanStatus::UnsupportedIntent {
                                (
                                    IntelligenceRoute::Unsupported,
                                    PlanStatus::UnsupportedIntent,
                                )
                            } else {
                                (IntelligenceRoute::LocalLlm, PlanStatus::Interpreted)
                            };

                            let explanation = plan.human_summary.clone();
                            let ambiguity = if route == IntelligenceRoute::Clarification {
                                AmbiguityReport {
                                    is_ambiguous: true,
                                    reasons: vec![AmbiguityReason::LowInterpretationConfidence],
                                    competing_candidates: Vec::new(),
                                    missing_entities: Vec::new(),
                                    clarification_prompts: vec![explanation.clone()],
                                }
                            } else {
                                AmbiguityReport::clear()
                            };

                            return IntelligenceResult {
                                request_id: normalized.request_id,
                                normalized_request: normalized,
                                language_detection,
                                route,
                                status,
                                plan: Some(plan),
                                validation: Some(validation),
                                ambiguity,
                                candidates: sem_candidates,
                                explanation,
                                model_status,
                                metrics,
                                diagnostics: RoutingDiagnostics {
                                    route,
                                    reason: format!(
                                        "Route C (Local LLM): validated proposal for `{}` (conf={:.2})",
                                        proposal.intent_id,
                                        proposal.confidence.value()
                                    ),
                                    fast_nlp_top_score,
                                    semantic_top_score,
                                    llm_attempted: true,
                                    llm_error_category: None,
                                    hygiene_verdict: Some("clean".to_owned()),
                                    clauses_detected: diag_clauses,
                                    negation_markers: diag_neg_markers,
                                    excluded_negated_targets: excluded_targets,
                                },
                            };
                        }
                        Err(err) => {
                            llm_error_category = Some(format!("planner_error: {err}"));
                        }
                    }
                }
                Err(err) => {
                    metrics.llm_inference_ms =
                        Some(u64::try_from(t_llm.elapsed().as_millis()).unwrap_or(0));
                    llm_error_category = Some(err.to_string());
                }
            }
        }

        // 4. Final fallback: History guidance vs Clarification vs Unsupported (honest Core Edition fallback)
        let lower_norm = normalized.normalized_text.to_lowercase();
        let is_history_query = lower_norm.contains("command history")
            || lower_norm.contains("show history")
            || lower_norm.contains("display history")
            || lower_norm.contains("تاریخچه دستورات")
            || lower_norm.contains("تاریخچه اجرا");
        let has_close_candidates = !nlp_candidates.is_empty() || !sem_candidates.is_empty();
        let core_only_suffix_en = if !model_status.state.is_inference_capable() {
            " (Running in Kerno Core Edition without an active local LLM; you can configure an optional GGUF model in Model Manager for complex natural-language requests.)"
        } else {
            ""
        };
        let core_only_suffix_fa = if !model_status.state.is_inference_capable() {
            " (کرنو در حالت نسخه هسته بدون مدل محلی فعال اجرا می‌شود؛ برای درک درخواست‌های پیچیده‌تر می‌توانید مدل GGUF اختیاری را در بخش مدیریت مدل تنظیم کنید.)"
        } else {
            ""
        };

        let (route, status, reason, explanation) = if is_history_query {
            (
                IntelligenceRoute::Unsupported,
                PlanStatus::UnsupportedIntent,
                "Command history is viewed via the History tab or `kerno history` CLI command rather than an OS execution action"
                    .to_owned(),
                LocalizedText::new(
                    "Command history is not an OS execution action. Open the History view in Kerno Desktop or run `kerno history` in the CLI to inspect past commands.",
                    "نمایش تاریخچه دستورات یک اقدام اجرایی سیستم‌عامل نیست. برای مشاهده تاریخچه، بخش «تاریخچه» در کرنو دسکتاپ را باز کنید یا دستور `kerno history` را در ترمینال اجرا نمایید.",
                ),
            )
        } else if has_close_candidates {
            (
                IntelligenceRoute::Clarification,
                PlanStatus::LowConfidence,
                "Neither deterministic nor semantic tiers reached confidence threshold; clarification required".to_owned(),
                LocalizedText::new(
                    format!(
                        "Your request could match multiple interpretations or lacked required details. Please specify exact targets or try a supported Core command (system info, running processes, search/sort files, create folder, copy/move/delete with explicit paths).{core_only_suffix_en}"
                    ),
                    format!(
                        "اطمینان سیستم برای تشخیص دقیق درخواست کافی نبود. لطفاً مسیر یا هدف دقیق را مشخص کنید یا از دستورات پشتیبانی‌شده نسخه هسته استفاده نمایید (اطلاعات سیستم، برنامه‌های در حال اجرا، جستجو/مرتب‌سازی فایل، ساخت پوشه، کپی/انتقال/حذف با مسیر مشخص).{core_only_suffix_fa}"
                    ),
                ),
            )
        } else {
            (
                IntelligenceRoute::Unsupported,
                PlanStatus::UnsupportedIntent,
                if !model_status.state.is_inference_capable() {
                    "No supported Core Edition intent matched; optional local AI is not active"
                        .to_owned()
                } else {
                    "No supported intent matched across Fast NLP, Semantic, or Local LLM tiers"
                        .to_owned()
                },
                LocalizedText::new(
                    format!(
                        "This request is outside Kerno's supported action families. Supported actions include system info, running processes, file search/sort/metadata, folder creation, file copy/move/trash, and allowlisted app launch.{core_only_suffix_en}"
                    ),
                    format!(
                        "این درخواست خارج از عملیات‌های پشتیبانی‌شده کرنو است. عملیات‌های پشتیبانی‌شده شامل اطلاعات سیستم، برنامه‌های در حال اجرا، جستجو/مرتب‌سازی/مشخصات فایل، ساخت پوشه، کپی/انتقال/حذف امن فایل و اجرای برنامه‌های مجاز است.{core_only_suffix_fa}"
                    ),
                ),
            )
        };

        let fallback_assessment = fallback_assessment_for_status(status);
        let t_plan = Instant::now();
        let plan = self
            .planner
            .build_plan(&normalized, fallback_assessment)
            .ok();
        metrics.planner_us = elapsed_us(t_plan);
        let t_val = Instant::now();
        let validation = plan.as_ref().map(validate_action_plan);
        metrics.validation_us = elapsed_us(t_val);
        metrics.total_us = elapsed_us(total_start);

        let all_candidates = if !nlp_candidates.is_empty() {
            nlp_candidates
        } else {
            sem_candidates
        };

        let ambiguity = AmbiguityReport {
            is_ambiguous: route == IntelligenceRoute::Clarification,
            reasons: vec![if route == IntelligenceRoute::Unsupported {
                AmbiguityReason::UnsupportedOperation
            } else {
                AmbiguityReason::LowInterpretationConfidence
            }],
            competing_candidates: all_candidates
                .iter()
                .take(3)
                .map(|c| CandidateSummary {
                    intent_id: c.intent.id.as_str().to_owned(),
                    family: c.intent.family,
                    score: c.score.value(),
                })
                .collect(),
            missing_entities: Vec::new(),
            clarification_prompts: vec![explanation.clone()],
        };

        IntelligenceResult {
            request_id: normalized.request_id,
            normalized_request: normalized,
            language_detection,
            route,
            status,
            plan,
            validation,
            ambiguity,
            candidates: all_candidates,
            explanation,
            model_status,
            metrics,
            diagnostics: RoutingDiagnostics {
                route,
                reason,
                fast_nlp_top_score,
                semantic_top_score,
                llm_attempted,
                llm_error_category,
                hygiene_verdict: Some("clean".to_owned()),
                clauses_detected: diag_clauses,
                negation_markers: diag_neg_markers,
                excluded_negated_targets: excluded_targets,
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn try_interpret_compound_clauses(
        &self,
        normalized: &NormalizedRequest,
        language_detection: &LanguageDetectionResult,
        clause_analysis: &ClauseAnalysis,
        diag_clauses: &[String],
        diag_neg_markers: &[String],
        excluded_targets: &[String],
        nlp: &dyn NlpEngine,
        semantic: &dyn SemanticEngine,
        llm: &dyn LocalLlmRuntime,
        metrics: &mut InferenceMetrics,
        total_start: Instant,
    ) -> Option<IntelligenceResult> {
        let mut parsed_clauses: Vec<(String, IntentAssessment)> = Vec::new();
        for clause_text in &clause_analysis.affirmative_clauses {
            let derived = nlp.derive_clause_request(normalized, clause_text);
            let assessment = nlp.parse(&derived).or_else(|| {
                let mut sem = semantic.match_intent(&derived)?;
                sem.entities = nlp.extract_entities_from(&derived);
                Some(sem)
            })?;
            parsed_clauses.push((clause_text.clone(), assessment));
        }

        let t_plan = Instant::now();
        let compound_plan = match self
            .planner
            .build_compound_plan(normalized, &parsed_clauses)
        {
            Ok(Some(plan)) => plan,
            _ => return None,
        };
        metrics.planner_us = elapsed_us(t_plan);

        // Enforce post-planning negated target exclusion on compound plans as well!
        if !excluded_targets.is_empty()
            && plan_references_excluded_target(&compound_plan, excluded_targets)
        {
            return Some(self.build_guarded_non_executable_result(
                normalized.clone(),
                language_detection.clone(),
                IntelligenceRoute::Clarification,
                PlanStatus::RequiresClarification,
                AmbiguityReason::ContradictoryNegation,
                "compound plan rejected because it referenced an excluded negated target"
                    .to_owned(),
                LocalizedText::new(
                    "Safety check prevented planning an action on a target you explicitly negated.",
                    "بررسی امنیتی از برنامه‌ریزی عملیات روی هدفی که آن را نفی کردید جلوگیری کرد.",
                ),
                Some("clean".to_owned()),
                diag_clauses.to_vec(),
                diag_neg_markers.to_vec(),
                excluded_targets.to_vec(),
                llm.status(),
                metrics.clone(),
                total_start,
            ));
        }

        let t_val = Instant::now();
        let validation = validate_action_plan(&compound_plan);
        metrics.validation_us = elapsed_us(t_val);
        metrics.total_us = elapsed_us(total_start);

        let (route, status) = if !validation.is_valid {
            (
                IntelligenceRoute::Clarification,
                PlanStatus::InvalidProposedPlan,
            )
        } else {
            (IntelligenceRoute::FastNlp, compound_plan.status)
        };
        let explanation = compound_plan.human_summary.clone();

        Some(IntelligenceResult {
            request_id: normalized.request_id,
            normalized_request: normalized.clone(),
            language_detection: language_detection.clone(),
            route,
            status,
            plan: Some(compound_plan),
            validation: Some(validation),
            ambiguity: AmbiguityReport::clear(),
            candidates: Vec::new(),
            explanation,
            model_status: llm.status(),
            metrics: metrics.clone(),
            diagnostics: RoutingDiagnostics {
                route,
                reason: format!(
                    "Compound multi-step plan composed from {} affirmative clauses",
                    parsed_clauses.len()
                ),
                fast_nlp_top_score: parsed_clauses
                    .first()
                    .map(|(_, a)| a.confidence.score.value()),
                semantic_top_score: None,
                llm_attempted: false,
                llm_error_category: None,
                hygiene_verdict: Some("clean".to_owned()),
                clauses_detected: diag_clauses.to_vec(),
                negation_markers: diag_neg_markers.to_vec(),
                excluded_negated_targets: excluded_targets.to_vec(),
            },
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn build_guarded_non_executable_result(
        &self,
        normalized: NormalizedRequest,
        language_detection: LanguageDetectionResult,
        route: IntelligenceRoute,
        status: PlanStatus,
        ambiguity_reason: AmbiguityReason,
        reason: String,
        explanation: LocalizedText,
        hygiene_verdict: Option<String>,
        clauses_detected: Vec<String>,
        negation_markers: Vec<String>,
        excluded_negated_targets: Vec<String>,
        model_status: command_core::ModelRuntimeStatus,
        mut metrics: InferenceMetrics,
        total_start: Instant,
    ) -> IntelligenceResult {
        let fallback_assessment = fallback_assessment_for_status(status);
        let t_plan = Instant::now();
        let plan = self
            .planner
            .build_plan(&normalized, fallback_assessment)
            .ok();
        metrics.planner_us = elapsed_us(t_plan);
        let t_val = Instant::now();
        let validation = plan.as_ref().map(validate_action_plan);
        metrics.validation_us = elapsed_us(t_val);
        metrics.total_us = elapsed_us(total_start);

        let ambiguity = AmbiguityReport {
            is_ambiguous: route == IntelligenceRoute::Clarification,
            reasons: vec![ambiguity_reason],
            competing_candidates: Vec::new(),
            missing_entities: Vec::new(),
            clarification_prompts: vec![explanation.clone()],
        };

        IntelligenceResult {
            request_id: normalized.request_id,
            normalized_request: normalized,
            language_detection,
            route,
            status,
            plan,
            validation,
            ambiguity,
            candidates: Vec::new(),
            explanation,
            model_status,
            metrics,
            diagnostics: RoutingDiagnostics {
                route,
                reason,
                fast_nlp_top_score: None,
                semantic_top_score: None,
                llm_attempted: false,
                llm_error_category: None,
                hygiene_verdict,
                clauses_detected,
                negation_markers,
                excluded_negated_targets,
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_deterministic_assessment(
        &self,
        normalized: NormalizedRequest,
        language_detection: LanguageDetectionResult,
        assessment: IntentAssessment,
        candidates: Vec<command_core::IntentMatch>,
        route: IntelligenceRoute,
        reason: String,
        fast_nlp_top_score: Option<f32>,
        semantic_top_score: Option<f32>,
        llm_attempted: bool,
        llm_error_category: Option<String>,
        clauses_detected: Vec<String>,
        negation_markers: Vec<String>,
        excluded_negated_targets: Vec<String>,
        model_status: command_core::ModelRuntimeStatus,
        mut metrics: InferenceMetrics,
        total_start: Instant,
    ) -> IntelligenceResult {
        let ambiguity = build_ambiguity_report(&assessment);

        let t_plan = Instant::now();
        let built_plan = self.planner.build_plan(&normalized, assessment).ok();
        metrics.planner_us = elapsed_us(t_plan);

        // Hard safety post-condition: NEVER allow an excluded negated target to appear in any step!
        if let Some(ref plan) = built_plan
            && !excluded_negated_targets.is_empty()
            && plan_references_excluded_target(plan, &excluded_negated_targets)
        {
            return self.build_guarded_non_executable_result(
                normalized,
                language_detection,
                IntelligenceRoute::Clarification,
                PlanStatus::RequiresClarification,
                AmbiguityReason::ContradictoryNegation,
                "post-planning safety guard rejected plan referencing an excluded negated target"
                    .to_owned(),
                LocalizedText::new(
                    "Safety check prevented planning an action on a target you explicitly negated. Please clarify your request.",
                    "بررسی امنیتی از برنامه‌ریزی عملیات روی هدفی که آن را نفی کردید جلوگیری کرد. لطفاً درخواست خود را شفاف‌تر بیان کنید.",
                ),
                Some("clean".to_owned()),
                clauses_detected,
                negation_markers,
                excluded_negated_targets,
                model_status,
                metrics,
                total_start,
            );
        }

        let t_val = Instant::now();
        let validation = built_plan.as_ref().map(validate_action_plan);
        metrics.validation_us = elapsed_us(t_val);
        metrics.total_us = elapsed_us(total_start);

        let (final_route, status, explanation) = match (&built_plan, &validation) {
            (Some(plan), Some(val)) if !val.is_valid => (
                IntelligenceRoute::Clarification,
                PlanStatus::InvalidProposedPlan,
                plan.human_summary.clone(),
            ),
            (Some(plan), _) if plan.requires_clarification => (
                IntelligenceRoute::Clarification,
                PlanStatus::RequiresClarification,
                plan.human_summary.clone(),
            ),
            (Some(plan), _) => (route, plan.status, plan.human_summary.clone()),
            (None, _) => (
                IntelligenceRoute::Clarification,
                PlanStatus::ProcessingFailure,
                LocalizedText::new(
                    "Unable to construct an action plan for this request.",
                    "تولید برنامه عملیاتی برای این درخواست ممکن نبود.",
                ),
            ),
        };

        IntelligenceResult {
            request_id: normalized.request_id,
            normalized_request: normalized,
            language_detection,
            route: final_route,
            status,
            plan: built_plan,
            validation,
            ambiguity,
            candidates,
            explanation,
            model_status,
            metrics,
            diagnostics: RoutingDiagnostics {
                route: final_route,
                reason,
                fast_nlp_top_score,
                semantic_top_score,
                llm_attempted,
                llm_error_category,
                hygiene_verdict: Some("clean".to_owned()),
                clauses_detected,
                negation_markers,
                excluded_negated_targets,
            },
        }
    }
}

fn inject_carried_anaphora_entities(
    clause_analysis: &ClauseAnalysis,
    entities: &mut Vec<ExtractedEntity>,
) {
    for target in &clause_analysis.carried_anaphora_targets {
        let already = entities
            .iter()
            .any(|e| e.normalized_value.eq_ignore_ascii_case(target));
        if !already {
            entities.push(ExtractedEntity {
                kind: EntityKind::FileName,
                raw_span: None,
                raw_value: target.clone(),
                normalized_value: target.clone(),
                typed_value: Some(EntityValue::Text(target.clone())),
                confidence: ConfidenceScore::clamped(0.90),
                source: EntitySource::DeterministicRule,
            });
            entities.push(ExtractedEntity {
                kind: EntityKind::FilePath,
                raw_span: None,
                raw_value: target.clone(),
                normalized_value: target.clone(),
                typed_value: Some(EntityValue::Text(target.clone())),
                confidence: ConfidenceScore::clamped(0.90),
                source: EntitySource::DeterministicRule,
            });
        }
    }
}

fn plan_references_excluded_target(
    plan: &command_core::ActionPlan,
    excluded_targets: &[String],
) -> bool {
    for step in &plan.steps {
        for path in step.action.referenced_paths() {
            let p_low = path.to_lowercase();
            if excluded_targets
                .iter()
                .any(|t| p_low.contains(&t.to_lowercase()))
            {
                return true;
            }
        }
        if let command_core::TypedAction::LaunchApplication { app_id, .. }
        | command_core::TypedAction::InstallPackage {
            package_id: app_id, ..
        }
        | command_core::TypedAction::UninstallPackage { package_id: app_id } = &step.action
        {
            let a_low = app_id.to_lowercase();
            if excluded_targets.iter().any(|t| a_low == t.to_lowercase()) {
                return true;
            }
        }
    }
    false
}

fn check_missing_entities_for_family(
    family: IntentFamily,
    entities: &[ExtractedEntity],
) -> Vec<EntityKind> {
    let mut missing = Vec::new();
    match family {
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
        IntentFamily::DeleteFile => {
            let has_concrete = entities.iter().any(|e| {
                matches!(e.kind, EntityKind::FilePath | EntityKind::FileName)
                    || (e.kind == EntityKind::DirectoryPath
                        && !e.normalized_value.starts_with("known:"))
            });
            if !has_concrete {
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
        IntentFamily::CopyFile | IntentFamily::MoveFile => {
            if !entities
                .iter()
                .any(|e| matches!(e.kind, EntityKind::FilePath | EntityKind::FileName))
            {
                missing.push(EntityKind::FilePath);
            }
            if !entities.iter().any(|e| e.kind == EntityKind::DirectoryPath) {
                missing.push(EntityKind::DirectoryPath);
            }
        }
        IntentFamily::SortFiles if !entities.iter().any(|e| e.kind == EntityKind::SortField) => {
            missing.push(EntityKind::SortField);
        }
        _ => {}
    }
    missing
}

fn build_ambiguity_report(assessment: &IntentAssessment) -> AmbiguityReport {
    let mut reasons = Vec::new();
    if !assessment.missing_required_entities.is_empty() {
        reasons.push(AmbiguityReason::MissingRequiredEntity);
    }
    if assessment.intent.family == IntentFamily::DeleteFile && assessment.ambiguous {
        reasons.push(AmbiguityReason::VagueDestructiveScope);
    }
    if assessment
        .confidence
        .margin_to_second_best
        .is_some_and(|m| m < 0.08)
    {
        reasons.push(AmbiguityReason::CompetingIntentsClose);
    }

    AmbiguityReport {
        is_ambiguous: assessment.ambiguous || !assessment.missing_required_entities.is_empty(),
        reasons,
        competing_candidates: assessment.alternative_candidates.clone(),
        missing_entities: assessment.missing_required_entities.clone(),
        clarification_prompts: Vec::new(),
    }
}

fn fallback_clarification_assessment() -> IntentAssessment {
    fallback_assessment_for_status(PlanStatus::RequiresClarification)
}

fn fallback_assessment_for_status(status: PlanStatus) -> IntentAssessment {
    let is_unsupported = status == PlanStatus::UnsupportedIntent;
    let fallback_id = IntentId::new(if is_unsupported {
        "unknown.unsupported"
    } else {
        "unknown.clarification_needed"
    })
    .unwrap_or_else(|_| unreachable!());
    let zero_conf = ConfidenceScore::clamped(0.0);
    IntentAssessment {
        intent: Intent {
            id: fallback_id,
            family: IntentFamily::UnsupportedOrUnknown,
            category: IntentCategory::Unknown,
            source_layer: IntelligenceLayer::FastNlp,
            summary_key: if is_unsupported {
                "plan.unsupported".to_owned()
            } else {
                "plan.clarification_required".to_owned()
            },
            matched_pattern: None,
        },
        entities: Vec::new(),
        confidence: IntentConfidence::new(
            zero_conf,
            IntelligenceLayer::FastNlp,
            None,
            "no intelligence layer met confidence threshold",
        ),
        ambiguous: !is_unsupported,
        missing_required_entities: Vec::new(),
        alternative_candidates: Vec::new(),
    }
}

fn elapsed_us(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX)
}
