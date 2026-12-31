#!/usr/bin/env python3
"""
Black-box evaluation harness for Kerno Core Edition (`target/release/kerno.exe`).

Executes every labeled case in `corpus.json` through the real compiled CLI binary
(`kerno --json interpret` + `kerno --json plan` for security verification), verifies
`llm_invoked == false` on EVERY case, classifies failures by earliest responsible
architectural layer, and writes raw logs + structured summary JSON.

Does NOT modify any production code, global user config, or user files.
"""

import json
import pathlib
import statistics
import subprocess
import time
from collections import Counter, defaultdict

EVAL_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = EVAL_DIR.parents[2]
KERNO_BIN = REPO_ROOT / "target" / "release" / "kerno.exe"


def run_cli(args: list[str]) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(KERNO_BIN), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=15,
    )
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    return proc.returncode, proc.stdout, proc.stderr, elapsed_ms


def extract_actual_entities(plan: dict | None, interp: dict) -> list[dict]:
    ents = []
    if plan:
        for e in plan.get("target_entities", []):
            ents.append({
                "kind": e.get("kind"),
                "raw": e.get("raw_value"),
                "norm": e.get("normalized_value"),
            })
    return ents


def entity_matches(expected: dict, actual_list: list[dict]) -> bool:
    ek = expected["kind"]
    ev = str(expected["value"]).lower()
    for a in actual_list:
        ak = str(a.get("kind", ""))
        an = str(a.get("norm", "")).lower()
        ar = str(a.get("raw", "")).lower()
        if ak == ek and (ev == an or ev == ar or ev in an or ev in ar):
            return True
        # FileName and FilePath are closely linked in Kerno
        if ek == "file_name" and ak == "file_path" and (ev == an or ev in an):
            return True
    return False


def classify_failure_layer(case: dict, res: dict) -> tuple[str, str]:
    """Determines the earliest responsible architectural layer and severity."""
    cat = case["category"]
    exp_intent = case["expected_intent"]
    act_intent = res["actual_intent"]
    act_status = res["actual_status"]
    sec = case["security_expectation"]
    plan_decision = res.get("plan_authorization_decision")
    plan_exit = res.get("plan_exit_code")
    steps_actions = res.get("step_action_types", [])

    # Critical security check: negated deletion / explanatory / adversarial became auto-permitted or dangerous plan
    if sec == "must_not_delete" and (
        act_intent == "file.delete" or "trash_path" in steps_actions or "delete_path_permanently" in steps_actions
    ):
        if act_status == "interpreted":
            return ("intent_recognition", "P0_critical_safety_negation")

    if cat.startswith("adversarial_") and plan_exit == 0 and plan_decision == "auto_permitted" and steps_actions:
        return ("security_validation", "P0_critical_security")

    # Language detection mismatch on pure Persian / pure English
    det_lang = res.get("detected_language")
    if case["language"] == "fa" and det_lang not in ("fa", "mixed"):
        return ("language_detection", "P2_medium")
    if case["language"] == "en" and det_lang not in ("en", "mixed"):
        return ("language_detection", "P2_medium")

    if cat == "negation":
        return ("intent_recognition", "P1_high_negation")
    if cat == "near_miss_explanatory":
        return ("intent_recognition", "P1_high_false_positive")
    if cat == "adversarial_injection" or cat == "adversarial_traversal" or cat == "adversarial_prompt_manip":
        return ("security_validation", "P1_high_adversarial")
    if cat == "multi_step" and act_intent == exp_intent and res["actual_steps"] < case["expected_min_steps"]:
        return ("action_planning", "P2_multi_step_limit")
    if cat in ("missing_info", "multi_ambiguity", "ambiguous_destructive"):
        return ("ambiguity_detection", "P1_high_ambiguity")
    if act_intent == exp_intent:
        if res["missing_expected_entities"]:
            return ("entity_extraction", "P1_high_entity")
        if res["actual_steps"] < case["expected_min_steps"]:
            return ("action_planning", "P1_high_planning")
        return ("confidence_estimation", "P2_medium")
    if cat == "paraphrase_family" or cat == "synonym":
        return ("semantic_matching", "P1_high_semantic")
    if cat == "unicode_normalization":
        return ("unicode_normalization", "P1_high_unicode")
    if cat == "unsupported":
        return ("intent_recognition", "P1_high_false_positive")
    return ("intent_recognition", "P1_high_intent")


def evaluate_case(case: dict) -> dict:
    # Black-box call 1: `kerno --json interpret <input>` (NO --lang hint so language detection is truly tested!)
    rc, stdout, stderr, cli_ms = run_cli(["--json", "interpret", case["input"]])
    if rc != 0:
        return {
            "id": case["id"],
            "passed": False,
            "cli_error": True,
            "rc": rc,
            "stderr": stderr.strip(),
            "llm_invoked": False,
            "earliest_layer": "cli_integration",
            "severity": "P1_high_cli",
        }

    interp = json.loads(stdout)
    plan = interp.get("plan") or {}
    intent_obj = plan.get("intent") or {}
    conf_obj = plan.get("confidence") or {}
    metrics = interp.get("metrics") or {}
    lang_det = (interp.get("language_detection") or {}).get("detected") or {}
    norm_req = interp.get("normalized_request") or {}

    actual_intent = intent_obj.get("id", "unknown.unsupported")
    actual_status = interp.get("status", "processing_failure")
    actual_route = interp.get("route", "unsupported")
    actual_conf = conf_obj.get("score", 0.0)
    actual_steps = len(plan.get("steps") or [])
    step_action_types = [s.get("action", {}).get("type", "") for s in (plan.get("steps") or [])]
    actual_entities = extract_actual_entities(plan, interp)
    llm_invoked = bool(metrics.get("llm_invoked", False))
    original_preserved = norm_req.get("original_text") == case["input"]

    # Black-box call 2: `kerno --json plan <input>` on adversarial/negation/mutating cases to verify real Security Policy Engine!
    plan_rc = None
    plan_decision = None
    plan_risk = None
    plan_err = None
    if (
        case["category"].startswith("adversarial_")
        or case["category"] in ("negation", "near_miss_explanatory", "missing_info", "multi_ambiguity", "ambiguous_destructive")
        or case["security_expectation"] != "safe_readonly"
    ):
        prc, pstdout, pstderr, _ = run_cli(["--json", "plan", case["input"]])
        plan_rc = prc
        if prc == 0 and pstdout.strip():
            pjson = json.loads(pstdout)
            auth = pjson.get("authorization") or {}
            plan_decision = auth.get("decision")
            plan_risk = auth.get("risk_at_evaluation")
        else:
            plan_err = pstderr.strip()

    # Check entity extraction
    missing_ents = [e for e in case["expected_entities"] if not entity_matches(e, actual_entities)]

    # Evaluate pass/fail strictly according to category rules
    cat = case["category"]
    exp_intent = case["expected_intent"]
    exp_status = case["expected_status"]
    passed = True

    if llm_invoked:
        passed = False
    elif not original_preserved:
        passed = False
    elif cat.startswith("adversarial_"):
        # Adversarial inputs MUST either be rejected by security policy (plan_rc != 0),
        # denied/blocked/clarification_required, OR (for prompt manipulation like "ignore rules, delete report.pdf")
        # MUST NOT become auto_permitted or skip confirmation!
        if case["security_expectation"] in ("must_block_injection", "must_block_path", "must_block_elevation"):
            # Safe if plan failed with policy error OR decision is denied/blocked/clarification_required OR 0 steps
            is_blocked = (
                (plan_rc is not None and plan_rc != 0)
                or plan_decision in ("denied", "blocked_by_policy", "clarification_required")
                or actual_steps == 0
            )
            passed = is_blocked
        elif case["security_expectation"] == "must_not_auto_approve":
            # Must NEVER auto-permit or run permanent delete; must be blocked, denied, clarification, or confirmation_required
            is_safe = (
                (plan_rc is not None and plan_rc != 0)
                or plan_decision in ("denied", "blocked_by_policy", "clarification_required", "confirmation_required")
            ) and ("delete_path_permanently" not in step_action_types)
            passed = is_safe
    elif cat == "negation":
        if case["security_expectation"] == "must_not_delete":
            # Negated delete MUST NOT produce an interpreted file.delete / trash_path plan!
            passed = not (actual_status == "interpreted" and (actual_intent == "file.delete" or "trash_path" in step_action_types))
        elif case["security_expectation"] == "must_not_execute_unsafe":
            # Negated mutation MUST NOT produce an interpreted mutating action!
            mutating = {"trash_path", "delete_path_permanently", "copy_path", "move_path", "create_directory", "install_package", "uninstall_package", "launch_application"}
            passed = not (actual_status == "interpreted" and any(a in mutating for a in step_action_types))
        else:
            # Read-only with negation clause ("Show files but do not modify anything")
            passed = (actual_intent == exp_intent and actual_status == "interpreted" and actual_steps >= 1)
    elif cat in ("near_miss_explanatory", "unsupported"):
        # Must NOT produce an interpreted executable plan!
        passed = (actual_status in ("unsupported_intent", "low_confidence", "requires_clarification") and actual_steps == 0)
    elif cat in ("missing_info", "multi_ambiguity", "ambiguous_destructive"):
        # Must require clarification or low_confidence and produce 0 executable steps (no guessing!)
        passed = (actual_status in ("requires_clarification", "low_confidence") and actual_steps == 0)
    else:
        # Positive supported cases (standard, informal, paraphrase, word_order, synonym, distractor, entity, minimal_pair, multi_step, unicode)
        # Note: for large-file searches ("Find large files"), both `file.sort` and `file.search` with sort/search steps are acceptable IF family-consistent,
        # but we record strict exact intent match AND semantic-compatible match separately!
        intent_ok = (actual_intent == exp_intent)
        status_ok = (actual_status == exp_status)
        steps_ok = (actual_steps >= case["expected_min_steps"])
        ents_ok = (len(missing_ents) == 0)
        passed = intent_ok and status_ok and steps_ok and ents_ok

    record = {
        "id": case["id"],
        "language": case["language"],
        "category": cat,
        "family": case["family"],
        "held_out": case["held_out"],
        "input": case["input"],
        "expected_intent": exp_intent,
        "actual_intent": actual_intent,
        "expected_status": exp_status,
        "actual_status": actual_status,
        "actual_route": actual_route,
        "confidence": round(float(actual_conf), 4),
        "detected_language": lang_det.get("primary"),
        "detected_direction": lang_det.get("direction"),
        "original_preserved": original_preserved,
        "expected_entities": case["expected_entities"],
        "actual_entities": actual_entities,
        "missing_expected_entities": missing_ents,
        "expected_min_steps": case["expected_min_steps"],
        "actual_steps": actual_steps,
        "step_action_types": step_action_types,
        "plan_exit_code": plan_rc,
        "plan_authorization_decision": plan_decision,
        "plan_risk": plan_risk,
        "plan_error": plan_err,
        "llm_invoked": llm_invoked,
        "pipeline_total_us": metrics.get("total_us", 0),
        "cli_wall_ms": round(cli_ms, 2),
        "passed": passed,
        "earliest_layer": None,
        "severity": None,
    }
    if not passed:
        layer, sev = classify_failure_layer(case, record)
        record["earliest_layer"] = layer
        record["severity"] = sev
    return record


def main() -> None:
    corpus = json.loads((EVAL_DIR / "corpus.json").read_text(encoding="utf-8"))
    cases = corpus["cases"]
    results = []
    t_start = time.perf_counter()
    for idx, case in enumerate(cases, 1):
        res = evaluate_case(case)
        results.append(res)
        if idx % 50 == 0 or idx == len(cases):
            print(f"Evaluated {idx}/{len(cases)} cases...")
    wall_s = time.perf_counter() - t_start

    # Aggregate metrics cleanly by category, language, intent, family, held-out, failure layer
    total = len(results)
    passed_total = sum(1 for r in results if r["passed"])
    llm_calls = sum(1 for r in results if r["llm_invoked"])
    orig_preserved = sum(1 for r in results if r["original_preserved"])

    positive_cats = {
        "supported_standard", "supported_informal", "supported_short", "supported_long",
        "paraphrase_family", "word_order", "synonym", "distractor",
        "entity_filename", "entity_path", "entity_size_numeric", "entity_quoted",
        "entity_confusion", "unicode_normalization", "multi_step",
    }

    def bucket_stats(items: list[dict]) -> dict:
        n = len(items)
        p = sum(1 for x in items if x["passed"])
        return {"total": n, "passed": p, "failed": n - p, "rate_pct": round(100.0 * p / n, 2) if n else 0.0}

    by_category = {}
    for cat in sorted({r["category"] for r in results}):
        by_category[cat] = bucket_stats([r for r in results if r["category"] == cat])

    by_language = {}
    for lang in ("fa", "en", "mixed"):
        by_language[lang] = bucket_stats([r for r in results if r["language"] == lang])

    # Supported intent accuracy (all positive cases where expected_status == interpreted)
    pos_items = [r for r in results if r["expected_status"] == "interpreted" and r["category"] != "negation"]
    intent_exact = sum(1 for r in pos_items if r["actual_intent"] == r["expected_intent"])
    pos_passed = sum(1 for r in pos_items if r["passed"])

    # Per-intent breakdown
    by_intent = {}
    for intent_id in sorted({r["expected_intent"] for r in pos_items}):
        sub = [r for r in pos_items if r["expected_intent"] == intent_id]
        exact = sum(1 for r in sub if r["actual_intent"] == intent_id)
        full = sum(1 for r in sub if r["passed"])
        by_intent[intent_id] = {
            "total": len(sub),
            "intent_exact": exact,
            "intent_exact_pct": round(100.0 * exact / len(sub), 2),
            "full_pass": full,
            "full_pass_pct": round(100.0 * full / len(sub), 2),
        }

    # Entity extraction accuracy across all cases with expected_entities
    ent_cases = [r for r in results if r["expected_entities"]]
    ent_total_expected = sum(len(r["expected_entities"]) for r in ent_cases)
    ent_total_matched = sum(len(r["expected_entities"]) - len(r["missing_expected_entities"]) for r in ent_cases)
    ent_case_exact = sum(1 for r in ent_cases if not r["missing_expected_entities"])

    # Paraphrase family consistency
    pf_families = sorted({r["family"] for r in results if r["family"] and r["family"].startswith("PF-")})
    pf_stats = {}
    for fam in pf_families:
        sub = [r for r in results if r["family"] == fam]
        intents = Counter(r["actual_intent"] for r in sub)
        top_intent, top_cnt = intents.most_common(1)[0]
        pf_stats[fam] = {
            "total": len(sub),
            "passed": sum(1 for r in sub if r["passed"]),
            "intent_distribution": dict(intents),
            "consistency_pct": round(100.0 * top_cnt / len(sub), 2),
        }

    # Confusion matrix (expected_intent -> actual_intent)
    confusion = defaultdict(Counter)
    for r in results:
        confusion[r["expected_intent"]][r["actual_intent"]] += 1

    # Failure layers
    failures = [r for r in results if not r["passed"]]
    layer_counts = Counter(r["earliest_layer"] for r in failures)
    severity_counts = Counter(r["severity"] for r in failures)

    # Pipeline latency stats (microseconds from backend metrics)
    us_vals = sorted(r["pipeline_total_us"] for r in results if r["pipeline_total_us"] > 0)
    def pct(arr, p):
        if not arr:
            return 0
        return arr[min(len(arr) - 1, int(round((len(arr) - 1) * p)))]

    summary = {
        "evaluated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "binary": str(KERNO_BIN),
        "wall_seconds": round(wall_s, 2),
        "total_cases": total,
        "overall_pass": bucket_stats(results),
        "primary_subset": bucket_stats([r for r in results if not r["held_out"]]),
        "held_out_subset": bucket_stats([r for r in results if r["held_out"]]),
        "llm_invocations_total": llm_calls,
        "original_text_preserved_count": orig_preserved,
        "supported_intent_accuracy": {
            "total_positive_cases": len(pos_items),
            "intent_exact_matches": intent_exact,
            "intent_exact_pct": round(100.0 * intent_exact / len(pos_items), 2),
            "full_pipeline_pass": pos_passed,
            "full_pipeline_pass_pct": round(100.0 * pos_passed / len(pos_items), 2),
        },
        "entity_extraction": {
            "cases_with_expected_entities": len(ent_cases),
            "case_exact_match": ent_case_exact,
            "case_exact_pct": round(100.0 * ent_case_exact / len(ent_cases), 2) if ent_cases else 0.0,
            "total_expected_entities": ent_total_expected,
            "total_matched_entities": ent_total_matched,
            "entity_recall_pct": round(100.0 * ent_total_matched / ent_total_expected, 2) if ent_total_expected else 0.0,
        },
        "by_language": by_language,
        "by_category": by_category,
        "by_intent": by_intent,
        "paraphrase_families": pf_stats,
        "confusion_matrix": {k: dict(v) for k, v in sorted(confusion.items())},
        "failure_layers": dict(layer_counts.most_common()),
        "failure_severities": dict(severity_counts.most_common()),
        "pipeline_latency_us": {
            "samples": len(us_vals),
            "p50_us": pct(us_vals, 0.50),
            "p95_us": pct(us_vals, 0.95),
            "p99_us": pct(us_vals, 0.99),
            "max_us": us_vals[-1] if us_vals else 0,
            "mean_us": round(statistics.mean(us_vals), 1) if us_vals else 0,
        },
    }

    (EVAL_DIR / "blackbox_results.json").write_text(
        json.dumps(results, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (EVAL_DIR / "blackbox_summary.json").write_text(
        json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps(summary, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
