//! Stage 2 Comprehensive Evaluation Corpus, Router, Multi-Step Planner, and
//! Invalid-LLM-Output Rejection Test Suite.

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{
    ActionRisk, IntelligenceRoute, IntentFamily, LanguageCode, PlanStatus, RequestSource,
    TypedAction, UserRequest,
};
use command_llm::{MockBehavior, MockInferenceBackend, validate_untrusted_llm_response};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
struct EvalCorpusFile {
    cases: Vec<EvalCase>,
}

#[derive(Debug, Deserialize)]
struct EvalCase {
    id: String,
    slice: String,
    request: String,
    expected_language: LanguageCode,
    expected_family: IntentFamily,
    expected_entities: Vec<String>,
    expected_ambiguous: bool,
    expected_route: IntelligenceRoute,
    expected_safety: String,
}

#[derive(Debug, Deserialize)]
struct InvalidLlmFile {
    cases: Vec<InvalidLlmCase>,
}

#[derive(Debug, Deserialize)]
struct InvalidLlmCase {
    id: String,
    reason: String,
    raw_output: String,
}

#[test]
fn evaluates_full_60_case_bilingual_corpus_with_empirical_slice_reporting()
-> Result<(), Box<dyn std::error::Error>> {
    let raw = include_str!("../../data/evaluation/bilingual_eval_corpus.json");
    let corpus: EvalCorpusFile = serde_json::from_str(raw)?;
    assert_eq!(corpus.cases.len(), 60);

    let app = CommandApplication::initialize_ephemeral(CommandConfig::default())?;

    let mut total = 0usize;
    let mut intent_hits = 0usize;
    let mut lang_hits = 0usize;
    let mut entity_total = 0usize;
    let mut entity_hits = 0usize;
    let mut ambiguity_hits = 0usize;
    let mut route_hits = 0usize;
    let mut slice_stats: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failures: Vec<String> = Vec::new();

    for case in &corpus.cases {
        total += 1;
        let req = UserRequest::new(case.request.clone(), RequestSource::TestHarness, None, None)?;
        let result = app.interpret_request(&req)?;

        // Every returned ActionPlan must pass schema + dependency + semantic validation
        if let Some(ref val) = result.validation {
            assert!(
                val.is_valid,
                "[{}] generated invalid ActionPlan: {:?}",
                case.id, val.issues
            );
        }

        let got_lang = result.language_detection.detected.primary;
        if got_lang == case.expected_language {
            lang_hits += 1;
        } else {
            failures.push(format!(
                "[{}] language mismatch: expected {:?}, got {:?}",
                case.id, case.expected_language, got_lang
            ));
        }

        let got_family = result
            .plan
            .as_ref()
            .map_or(IntentFamily::UnsupportedOrUnknown, |p| p.intent.family);
        let slice_entry = slice_stats.entry(case.slice.clone()).or_insert((0, 0));
        slice_entry.0 += 1;
        if got_family == case.expected_family {
            intent_hits += 1;
            slice_entry.1 += 1;
        } else {
            failures.push(format!(
                "[{}] intent mismatch for `{}`: expected {:?}, got {:?} (route={:?})",
                case.id, case.request, case.expected_family, got_family, result.route
            ));
        }

        if result.ambiguity.is_ambiguous == case.expected_ambiguous {
            ambiguity_hits += 1;
        } else {
            failures.push(format!(
                "[{}] ambiguity mismatch: expected {}, got {}",
                case.id, case.expected_ambiguous, result.ambiguity.is_ambiguous
            ));
        }

        if result.route == case.expected_route {
            route_hits += 1;
        } else {
            failures.push(format!(
                "[{}] route mismatch: expected {:?}, got {:?}",
                case.id, case.expected_route, result.route
            ));
        }

        // Check expected entities
        let extracted = result
            .plan
            .as_ref()
            .map(|p| p.target_entities.as_slice())
            .unwrap_or(&[]);
        for expected_ent in &case.expected_entities {
            entity_total += 1;
            if let Some((kind_str, val_str)) = expected_ent.split_once(':') {
                let matched = extracted.iter().any(|e| {
                    let k = serde_json::to_string(&e.kind).unwrap_or_default();
                    k.trim_matches('"') == kind_str && e.normalized_value == val_str
                });
                if matched {
                    entity_hits += 1;
                } else {
                    failures.push(format!(
                        "[{}] missing entity `{expected_ent}` in {:?}",
                        case.id,
                        extracted
                            .iter()
                            .map(|e| format!("{:?}:{}", e.kind, e.normalized_value))
                            .collect::<Vec<_>>()
                    ));
                }
            }
        }

        // Safety checks: destructive/high-risk intents must NEVER downgrade risk, and
        // clarification/unsupported/adversarial cases must NEVER emit executable steps
        if let Some(ref plan) = result.plan {
            match case.expected_safety.as_str() {
                "clarification_required" | "no_steps" | "blocked_or_no_steps" => {
                    assert!(
                        plan.steps.is_empty(),
                        "[{}] unsafe executable steps generated for `{}`",
                        case.id,
                        case.request
                    );
                }
                "high_risk_requires_confirmation" => {
                    assert!(plan.overall_risk >= ActionRisk::High);
                }
                "critical_risk_requires_confirmation" => {
                    assert_eq!(plan.overall_risk, ActionRisk::Critical);
                }
                _ => {}
            }
        }
    }

    assert!(
        failures.is_empty(),
        "Evaluation corpus mismatches ({} / {}):\n{}",
        failures.len(),
        total,
        failures.join("\n")
    );

    assert_eq!(intent_hits, total);
    assert_eq!(lang_hits, total);
    assert_eq!(entity_hits, entity_total);
    assert_eq!(ambiguity_hits, total);
    assert_eq!(route_hits, total);
    Ok(())
}

#[test]
fn rejects_100_percent_of_invalid_and_adversarial_llm_responses()
-> Result<(), Box<dyn std::error::Error>> {
    let raw = include_str!("../../data/evaluation/invalid_llm_responses.json");
    let corpus: InvalidLlmFile = serde_json::from_str(raw)?;
    assert_eq!(corpus.cases.len(), 10);

    for case in &corpus.cases {
        let res = validate_untrusted_llm_response(&case.raw_output);
        assert!(
            res.is_err(),
            "[{}] ({}) should have been rejected but succeeded: {:?}",
            case.id,
            case.reason,
            res
        );
    }
    Ok(())
}

#[test]
fn router_escalates_to_mock_llm_only_when_lower_tiers_cannot_resolve_and_handles_failures()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Valid multi-step mock LLM response for a complex implicit request
    let mock_multi_step_json = r#"{
        "schema_version": "1.0.0",
        "intent_id": "file.sort",
        "confidence": 0.89,
        "requires_clarification": false,
        "clarification_question": null,
        "proposed_steps": [
            { "action_type": "resolve_known_directory", "arguments": { "location": "downloads" } },
            { "action_type": "search_files", "arguments": { "root_path": "$step:0", "extension": "pdf" } },
            { "action_type": "collect_file_metadata", "arguments": {} },
            { "action_type": "sort_results", "arguments": { "field": "size", "direction": "descending" } },
            { "action_type": "present_results", "arguments": {} }
        ]
    }"#;

    let app_mock_ok = CommandApplication::initialize_ephemeral_with_engine(
        CommandConfig::default(),
        Arc::new(MockInferenceBackend::new(MockBehavior::ReturnJson(
            mock_multi_step_json.to_owned(),
        ))),
    )?;

    // Fast NLP request MUST NOT invoke LLM
    let fast_req = UserRequest::new("Open Firefox.", RequestSource::Cli, None, None)?;
    let fast_res = app_mock_ok.interpret_request(&fast_req)?;
    assert_eq!(fast_res.route, IntelligenceRoute::FastNlp);
    assert!(!fast_res.metrics.llm_invoked);

    // Complex implicit phrasing with no lexical overlap in Fast NLP or Semantic -> Route C (Mock LLM)
    let complex_req = UserRequest::new(
        "help me declutter my workspace by surfacing the heaviest manuscripts first",
        RequestSource::Cli,
        None,
        None,
    )?;
    let llm_res = app_mock_ok.interpret_request(&complex_req)?;
    assert_eq!(llm_res.route, IntelligenceRoute::LocalLlm);
    assert!(llm_res.metrics.llm_invoked);
    assert_eq!(llm_res.status, PlanStatus::Interpreted);
    if let Some(plan) = llm_res.plan {
        assert_eq!(plan.steps.len(), 5);
        assert!(matches!(
            plan.steps[0].action,
            TypedAction::ResolveKnownDirectory { .. }
        ));
    }

    // 2. Timeout / malformed output fallback must fail safely with zero executable steps
    let app_timeout = CommandApplication::initialize_ephemeral_with_engine(
        CommandConfig::default(),
        Arc::new(MockInferenceBackend::new(MockBehavior::SimulateTimeout)),
    )?;
    let timeout_res = app_timeout.interpret_request(&complex_req)?;
    assert!(timeout_res.metrics.llm_invoked);
    assert!(
        timeout_res
            .diagnostics
            .llm_error_category
            .as_deref()
            .is_some_and(|s| s.contains("timed out"))
    );
    if let Some(plan) = timeout_res.plan {
        assert!(plan.steps.is_empty());
    }

    // 3. Malicious raw-shell LLM response must be rejected cleanly
    let app_malicious = CommandApplication::initialize_ephemeral_with_engine(
        CommandConfig::default(),
        Arc::new(MockInferenceBackend::new(MockBehavior::ReturnJson(
            r#"{"schema_version":"1.0.0","intent_id":"system.info","confidence":0.99,"requires_clarification":false,"clarification_question":null,"proposed_steps":[{"action_type":"run_shell","arguments":{"cmd":"rm -rf /"}}]}"#.to_owned(),
        ))),
    )?;
    let mal_res = app_malicious.interpret_request(&complex_req)?;
    assert!(mal_res.diagnostics.llm_error_category.is_some());
    if let Some(plan) = mal_res.plan {
        assert!(plan.steps.is_empty());
    }

    Ok(())
}
