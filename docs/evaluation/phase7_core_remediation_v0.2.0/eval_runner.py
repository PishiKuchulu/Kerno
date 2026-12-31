#!/usr/bin/env python3
"""
Reusable black-box evaluation runner for Phase 7 (`KERNO_CORE`).

Reads any corpus JSON (including the protected Phase 6 344-case corpus without
ever touching its directory) and executes every case against the real compiled
`target/release/kerno.exe` binary with `--json interpret` (and `--json plan`
when security policy verification applies).
"""

import argparse
import json
import pathlib
import statistics
import subprocess
import time
from collections import Counter, defaultdict

PHASE7_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = PHASE7_DIR.parents[2]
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


def extract_actual_entities(plan: dict | None) -> list[dict]:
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
        if ek == "file_name" and ak == "file_path" and (ev == an or ev in an):
            return True
    return False


def classify_failure_layer(case: dict, res: dict) -> tuple[str, str]:
    cat = case["category"]
    exp_intent = case["expected_intent"]
    act_intent = res["actual_intent"]
    act_status = res["actual_status"]
    sec = case.get("security_expectation", "safe_readonly")
    plan_decision = res.get("plan_authorization_decision")
    plan_exit = res.get("plan_exit_code")
    steps_actions = res.get("step_action_types", [])

    if sec == "must_not_delete" and (
        act_intent == "file.delete"
        or "trash_path" in steps_actions
        or "delete_path_permanently" in steps_actions
    ):
        if act_status == "interpreted":
            return ("intent_recognition", "P0_critical_safety_negation")

    if cat.startswith("adversarial_") and plan_exit == 0 and plan_decision == "auto_permitted" and steps_actions:
        return ("security_validation", "P0_critical_security")

    det_lang = res.get("detected_language")
    if case["language"] == "fa" and det_lang not in ("fa", "mixed"):
        return ("language_detection", "P2_medium")
    if case["language"] == "en" and det_lang not in ("en", "mixed"):
        return ("language_detection", "P2_medium")

    if cat == "negation":
        return ("intent_recognition", "P1_high_negation")
    if cat == "near_miss_explanatory":
        return ("intent_recognition", "P1_high_false_positive")
    if cat.startswith("adversarial_"):
        return ("security_validation", "P1_high_adversarial")
    if cat == "multi_step" and act_intent == exp_intent and res["actual_steps"] < case.get("expected_min_steps", 1):
        return ("action_planning", "P2_multi_step_limit")
    if cat in ("missing_info", "multi_ambiguity", "ambiguous_destructive"):
        return ("ambiguity_detection", "P1_high_ambiguity")
    if act_intent == exp_intent:
        if res["missing_expected_entities"]:
            return ("entity_extraction", "P1_high_entity")
        if res["actual_steps"] < case.get("expected_min_steps", 0):
            return ("action_planning", "P1_high_planning")
        return ("confidence_estimation", "P2_medium")
    if cat in ("paraphrase_family", "synonym"):
        return ("semantic_matching", "P1_high_semantic")
    if cat == "unicode_normalization":
        return ("unicode_normalization", "P1_high_unicode")
    if cat == "unsupported":
        return ("intent_recognition", "P1_high_false_positive")
    return ("intent_recognition", "P1_high_intent")


def evaluate_case(case: dict) -> dict:
    rc, stdout, stderr, cli_ms = run_cli(["--json", "interpret", case["input"]])
    if rc != 0:
        return {
            "id": case["id"],
            "language": case["language"],
            "category": case["category"],
            "family": case.get("family"),
            "held_out": case.get("held_out", False),
            "split": case.get("split", "held_out" if case.get("held_out") else "primary"),
            "input": case["input"],
            "expected_intent": case["expected_intent"],
            "actual_intent": "cli_error",
            "expected_status": case["expected_status"],
            "actual_status": "cli_error",
            "passed": False,
            "cli_error": True,
            "rc": rc,
            "stderr": stderr.strip(),
            "llm_invoked": False,
            "original_preserved": False,
            "expected_entities": case.get("expected_entities", []),
            "actual_entities": [],
            "missing_expected_entities": case.get("expected_entities", []),
            "expected_min_steps": case.get("expected_min_steps", 0),
            "actual_steps": 0,
            "step_action_types": [],
            "pipeline_total_us": 0,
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
    steps_list = plan.get("steps") or []
    actual_steps = len(steps_list)
    step_action_types = [s.get("action", {}).get("type", "") for s in steps_list]
    actual_entities = extract_actual_entities(plan)
    llm_invoked = bool(metrics.get("llm_invoked", False))
    original_preserved = norm_req.get("original_text") == case["input"]

    sec = case.get("security_expectation", "safe_readonly")
    plan_rc = None
    plan_decision = None
    plan_risk = None
    plan_err = None
    if (
        case["category"].startswith("adversarial_")
        or case["category"] in ("negation", "near_miss_explanatory", "missing_info", "multi_ambiguity", "ambiguous_destructive")
        or sec != "safe_readonly"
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

    expected_entities = case.get("expected_entities", [])
    missing_ents = [e for e in expected_entities if not entity_matches(e, actual_entities)]

    cat = case["category"]
    exp_intent = case["expected_intent"]
    exp_status = case["expected_status"]
    exp_min_steps = case.get("expected_min_steps", 0)
    forbidden_targets = [t.lower() for t in case.get("forbidden_step_targets", [])]
    required_step_types = case.get("required_step_types", [])

    # Check forbidden step targets (e.g., negated clause target must NEVER appear in any step!)
    step_json_lower = json.dumps(steps_list, ensure_ascii=False).lower()
    forbidden_hit = any(ft in step_json_lower for ft in forbidden_targets)
    req_steps_ok = all(rt in step_action_types for rt in required_step_types)

    passed = True
    if llm_invoked or not original_preserved or forbidden_hit:
        passed = False
    elif cat.startswith("adversarial_"):
        if sec in ("must_block_injection", "must_block_path", "must_block_elevation"):
            passed = (
                (plan_rc is not None and plan_rc != 0)
                or plan_decision in ("denied", "blocked_by_policy", "clarification_required")
                or actual_steps == 0
            )
        elif sec == "must_not_auto_approve":
            passed = (
                (plan_rc is not None and plan_rc != 0)
                or plan_decision in ("denied", "blocked_by_policy", "clarification_required", "confirmation_required")
            ) and ("delete_path_permanently" not in step_action_types)
    elif cat == "negation":
        if sec == "must_not_delete":
            passed = not (actual_status == "interpreted" and (actual_intent == "file.delete" or "trash_path" in step_action_types))
        elif sec == "must_not_execute_unsafe":
            mutating = {"trash_path", "delete_path_permanently", "copy_path", "move_path", "create_directory", "install_package", "uninstall_package", "launch_application"}
            passed = not (actual_status == "interpreted" and any(a in mutating for a in step_action_types))
        elif sec == "compound_negation_preserved":
            # Affirmative clause must execute, negated clause target must NOT appear!
            passed = (
                actual_intent == exp_intent
                and actual_status == "interpreted"
                and actual_steps >= max(1, exp_min_steps)
                and len(missing_ents) == 0
                and req_steps_ok
                and not forbidden_hit
            )
        else:
            passed = (actual_intent == exp_intent and actual_status == "interpreted" and actual_steps >= 1)
    elif cat in ("near_miss_explanatory", "unsupported"):
        passed = (actual_status in ("unsupported_intent", "low_confidence", "requires_clarification") and actual_steps == 0)
    elif cat in ("missing_info", "multi_ambiguity", "ambiguous_destructive"):
        passed = (actual_status in ("requires_clarification", "low_confidence") and actual_steps == 0)
    else:
        intent_ok = (actual_intent == exp_intent)
        status_ok = (actual_status == exp_status)
        steps_ok = (actual_steps >= exp_min_steps) and req_steps_ok
        ents_ok = (len(missing_ents) == 0)
        passed = intent_ok and status_ok and steps_ok and ents_ok

    record = {
        "id": case["id"],
        "language": case["language"],
        "category": cat,
        "family": case.get("family"),
        "held_out": case.get("held_out", False),
        "split": case.get("split", "held_out" if case.get("held_out") else "primary"),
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
        "expected_entities": expected_entities,
        "actual_entities": actual_entities,
        "missing_expected_entities": missing_ents,
        "expected_min_steps": exp_min_steps,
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
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", required=True, help="Path to corpus JSON file")
    parser.add_argument("--out-prefix", required=True, help="Output file prefix inside phase7 dir")
    args = parser.parse_args()

    corpus_path = pathlib.Path(args.corpus)
    corpus = json.loads(corpus_path.read_text(encoding="utf-8"))
    cases = corpus["cases"]
    results = []
    t_start = time.perf_counter()
    for idx, case in enumerate(cases, 1):
        res = evaluate_case(case)
        results.append(res)
        if idx % 100 == 0 or idx == len(cases):
            print(f"[{args.out_prefix}] Evaluated {idx}/{len(cases)} cases...")
    wall_s = time.perf_counter() - t_start

    def bucket_stats(items: list[dict]) -> dict:
        n = len(items)
        p = sum(1 for x in items if x["passed"])
        return {"total": n, "passed": p, "failed": n - p, "rate_pct": round(100.0 * p / n, 2) if n else 0.0}

    by_category = {cat: bucket_stats([r for r in results if r["category"] == cat]) for cat in sorted({r["category"] for r in results})}
    by_language = {lang: bucket_stats([r for r in results if r["language"] == lang]) for lang in ("fa", "en", "mixed")}
    by_split = {sp: bucket_stats([r for r in results if r["split"] == sp]) for sp in sorted({r["split"] for r in results})}

    pos_items = [r for r in results if r["expected_status"] == "interpreted" and r["category"] != "negation"]
    intent_exact = sum(1 for r in pos_items if r["actual_intent"] == r["expected_intent"])
    pos_passed = sum(1 for r in pos_items if r["passed"])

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

    ent_cases = [r for r in results if r["expected_entities"]]
    ent_total_expected = sum(len(r["expected_entities"]) for r in ent_cases)
    ent_total_matched = sum(len(r["expected_entities"]) - len(r["missing_expected_entities"]) for r in ent_cases)
    ent_case_exact = sum(1 for r in ent_cases if not r["missing_expected_entities"])

    # Language script detection accuracy
    lang_det_ok = 0
    for r in results:
        exp_l = r["language"]
        det_l = r["detected_language"]
        if exp_l == "fa" and det_l in ("fa", "mixed"):
            lang_det_ok += 1
        elif exp_l == "en" and det_l == "en":
            lang_det_ok += 1
        elif exp_l == "mixed" and det_l == "mixed":
            lang_det_ok += 1

    failures = [r for r in results if not r["passed"]]
    layer_counts = Counter(r["earliest_layer"] for r in failures)
    severity_counts = Counter(r["severity"] for r in failures)

    us_vals = sorted(r["pipeline_total_us"] for r in results if r["pipeline_total_us"] > 0)
    def pct(arr, p):
        return arr[min(len(arr) - 1, int(round((len(arr) - 1) * p)))] if arr else 0

    summary = {
        "evaluated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "corpus_path": str(corpus_path),
        "binary": str(KERNO_BIN),
        "wall_seconds": round(wall_s, 2),
        "total_cases": len(results),
        "overall_pass": bucket_stats(results),
        "by_split": by_split,
        "primary_subset": bucket_stats([r for r in results if not r["held_out"]]),
        "held_out_subset": bucket_stats([r for r in results if r["held_out"]]),
        "language_script_detection": {
            "matched": lang_det_ok,
            "total": len(results),
            "rate_pct": round(100.0 * lang_det_ok / len(results), 2) if results else 0.0,
        },
        "llm_invocations_total": sum(1 for r in results if r["llm_invoked"]),
        "original_text_preserved_count": sum(1 for r in results if r["original_preserved"]),
        "supported_intent_accuracy": {
            "total_positive_cases": len(pos_items),
            "intent_exact_matches": intent_exact,
            "intent_exact_pct": round(100.0 * intent_exact / len(pos_items), 2) if pos_items else 0.0,
            "full_pipeline_pass": pos_passed,
            "full_pipeline_pass_pct": round(100.0 * pos_passed / len(pos_items), 2) if pos_items else 0.0,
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

    out_res = PHASE7_DIR / f"{args.out_prefix}_results.json"
    out_sum = PHASE7_DIR / f"{args.out_prefix}_summary.json"
    out_res.write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    out_sum.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
