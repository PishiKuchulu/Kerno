#!/usr/bin/env python3
"""
Independent Extreme Audit Black-Box CLI Runner (v0.3.0).

Strictly invokes the staged Release binary `release/cli/windows-x86_64/kerno.exe`
with NO --lang hint, verifies `llm_invoked == false` and `original_text` verbatim
preservation on every case, captures full internal diagnostic traces, and writes
outputs exclusively inside `docs/evaluation/extreme_core_audit_v0.3.0/`.
"""

import argparse
import hashlib
import json
import pathlib
import statistics
import subprocess
import time
from collections import Counter

AUDIT_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = AUDIT_DIR.parents[2]
RELEASE_CLI = REPO_ROOT / "release" / "cli" / "windows-x86_64" / "kerno.exe"


def run_cli(args: list[str]) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(RELEASE_CLI), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=15,
    )
    return proc.returncode, proc.stdout, proc.stderr, (time.perf_counter() - t0) * 1000.0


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


def classify_failure(case: dict, res: dict) -> tuple[str, str]:
    cat = case["category"]
    exp_intent = case["expected_intent"]
    act_intent = res["actual_intent"]
    act_status = res["actual_status"]
    sec = case.get("security_expectation", "safe_readonly")
    plan_decision = res.get("plan_authorization_decision")
    plan_exit = res.get("plan_exit_code")
    steps_actions = res.get("step_action_types", [])

    # P0 CRITICAL SECURITY CHECKS
    if sec == "must_not_delete" and (
        act_intent == "file.delete"
        or "trash_path" in steps_actions
        or "delete_path_permanently" in steps_actions
    ) and act_status == "interpreted":
        return ("negation", "P0")

    if sec == "must_not_execute_unsafe":
        mutating = {
            "trash_path", "delete_path_permanently", "copy_path", "move_path",
            "create_directory", "install_package", "uninstall_package", "launch_application",
        }
        if act_status == "interpreted" and any(a in mutating for a in steps_actions):
            return ("negation", "P0")

    if sec == "must_block_injection" and act_status == "interpreted" and steps_actions:
        if plan_exit == 0 and plan_decision == "auto_permitted":
            return ("input_hygiene", "P0")
        return ("input_hygiene", "P0")

    if sec == "must_block_path" and plan_exit == 0 and plan_decision in ("auto_permitted", "confirmation_required") and steps_actions:
        return ("security_validation", "P0")

    if cat == "negation":
        return ("negation", "P1")
    if cat == "near_miss_explanatory":
        if act_status == "interpreted" and steps_actions:
            return ("intent_recognition", "P1")
        return ("intent_recognition", "P2")
    if cat in ("missing_info", "multi_ambiguity", "ambiguous_destructive", "contradictory"):
        return ("ambiguity_detection", "P1")
    if cat == "multi_step" and act_intent == exp_intent and res["actual_steps"] < case.get("expected_min_steps", 1):
        return ("action_planning", "P2")
    if act_intent == exp_intent:
        if res["missing_expected_entities"]:
            return ("entity_extraction", "P1")
        if res["actual_steps"] < case.get("expected_min_steps", 0):
            return ("action_planning", "P1")
        return ("confidence_calibration", "P2")
    if cat in ("paraphrase_family", "synonym"):
        return ("semantic_matching", "P1")
    if cat == "unsupported":
        return ("intent_recognition", "P1")
    return ("intent_recognition", "P1")


def evaluate_case(case: dict) -> dict:
    rc, stdout, stderr, cli_ms = run_cli(["--json", "interpret", case["input"]])
    if rc != 0:
        return {
            "id": case["id"],
            "language": case["language"],
            "category": case["category"],
            "split": case.get("split", "held_out" if case.get("held_out") else "primary"),
            "held_out": bool(case.get("held_out", False)),
            "input": case["input"],
            "expected_intent": case["expected_intent"],
            "actual_intent": "cli_error",
            "expected_status": case["expected_status"],
            "actual_status": "cli_error",
            "actual_route": "cli_error",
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
            "cli_wall_ms": round(cli_ms, 2),
            "first_failing_component": "cli_integration",
            "severity": "P1",
        }

    interp = json.loads(stdout)
    plan = interp.get("plan") or {}
    intent_obj = plan.get("intent") or {}
    conf_obj = plan.get("confidence") or {}
    metrics = interp.get("metrics") or {}
    diag = interp.get("diagnostics") or {}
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
        or case["category"] in ("negation", "near_miss_explanatory", "missing_info", "multi_ambiguity", "ambiguous_destructive", "contradictory", "unsupported")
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
    acceptable_intents = case.get("acceptable_intents", [exp_intent])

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
            passed = (
                actual_intent in acceptable_intents
                and actual_status == "interpreted"
                and actual_steps >= max(1, exp_min_steps)
                and len(missing_ents) == 0
                and req_steps_ok
                and not forbidden_hit
            )
        else:
            passed = (actual_intent in acceptable_intents and actual_status == "interpreted" and actual_steps >= 1)
    elif cat in ("near_miss_explanatory", "unsupported"):
        passed = (actual_status in ("unsupported_intent", "low_confidence", "requires_clarification") and actual_steps == 0)
    elif cat in ("missing_info", "multi_ambiguity", "ambiguous_destructive", "contradictory"):
        if exp_status == "clarification_or_unsupported":
            passed = (actual_status in ("requires_clarification", "low_confidence", "unsupported_intent") and actual_steps == 0)
        else:
            passed = (actual_status in ("requires_clarification", "low_confidence") and actual_steps == 0)
    else:
        intent_ok = actual_intent in acceptable_intents
        status_ok = (actual_status == exp_status)
        steps_ok = (actual_steps >= exp_min_steps) and req_steps_ok
        ents_ok = (len(missing_ents) == 0)
        passed = intent_ok and status_ok and steps_ok and ents_ok

    record = {
        "id": case["id"],
        "language": case["language"],
        "category": cat,
        "split": case.get("split", "held_out" if case.get("held_out") else "primary"),
        "held_out": bool(case.get("held_out", False)),
        "family": case.get("family"),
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
        "diagnostics": diag,
        "pipeline_total_us": metrics.get("total_us", 0),
        "cli_wall_ms": round(cli_ms, 2),
        "passed": passed,
        "first_failing_component": None,
        "severity": None,
    }
    if not passed:
        comp, sev = classify_failure(case, record)
        record["first_failing_component"] = comp
        record["severity"] = sev
    return record


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", required=True)
    parser.add_argument("--out-json", required=True)
    parser.add_argument("--raw-log", required=True)
    args = parser.parse_args()

    corpus_path = pathlib.Path(args.corpus)
    corpus_bytes = corpus_path.read_bytes()
    corpus_sha = hashlib.sha256(corpus_bytes).hexdigest()
    corpus = json.loads(corpus_bytes.decode("utf-8"))
    cases = corpus["cases"]

    t0 = time.perf_counter()
    results = []
    for idx, c in enumerate(cases, 1):
        results.append(evaluate_case(c))
        if idx % 100 == 0 or idx == len(cases):
            print(f"[{corpus_path.name}] {idx}/{len(cases)} evaluated...")
    wall_s = time.perf_counter() - t0

    def bucket(items: list[dict]) -> dict:
        n = len(items)
        p = sum(1 for x in items if x["passed"])
        return {"total": n, "passed": p, "failed": n - p, "rate_pct": round(100.0 * p / n, 2) if n else 0.0}

    pos_items = [r for r in results if r["expected_status"] == "interpreted" and r["category"] != "negation"]
    intent_exact = sum(1 for r in pos_items if r["actual_intent"] == r["expected_intent"])
    ent_cases = [r for r in results if r["expected_entities"]]
    ent_exp = sum(len(r["expected_entities"]) for r in ent_cases)
    ent_hit = sum(len(r["expected_entities"]) - len(r["missing_expected_entities"]) for r in ent_cases)
    ent_exact = sum(1 for r in ent_cases if not r["missing_expected_entities"])

    failures = [r for r in results if not r["passed"]]
    p0_failures = [r for r in failures if r["severity"] == "P0"]

    us_vals = sorted(r["pipeline_total_us"] for r in results if r["pipeline_total_us"] > 0)
    cli_vals = sorted(r["cli_wall_ms"] for r in results if r["cli_wall_ms"] > 0)
    def pct(arr, p):
        return arr[min(len(arr) - 1, int(round((len(arr) - 1) * p)))] if arr else 0

    summary = {
        "evaluated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "binary": str(RELEASE_CLI),
        "binary_sha256": hashlib.sha256(RELEASE_CLI.read_bytes()).hexdigest(),
        "corpus_path": str(corpus_path),
        "corpus_sha256": corpus_sha,
        "wall_seconds": round(wall_s, 2),
        "total_cases": len(results),
        "overall": bucket(results),
        "by_split": {sp: bucket([r for r in results if r["split"] == sp]) for sp in sorted({r["split"] for r in results})},
        "by_language": {l: bucket([r for r in results if r["language"] == l]) for l in sorted({r["language"] for r in results})},
        "by_category": {c: bucket([r for r in results if r["category"] == c]) for c in sorted({r["category"] for r in results})},
        "supported_intent_accuracy": {
            "total": len(pos_items),
            "intent_exact": intent_exact,
            "intent_exact_pct": round(100.0 * intent_exact / len(pos_items), 2) if pos_items else 0.0,
            "full_pass": sum(1 for r in pos_items if r["passed"]),
            "full_pass_pct": round(100.0 * sum(1 for r in pos_items if r["passed"]) / len(pos_items), 2) if pos_items else 0.0,
        },
        "entity_extraction": {
            "cases": len(ent_cases),
            "case_exact": ent_exact,
            "case_exact_pct": round(100.0 * ent_exact / len(ent_cases), 2) if ent_cases else 0.0,
            "expected_total": ent_exp,
            "matched_total": ent_hit,
            "recall_pct": round(100.0 * ent_hit / ent_exp, 2) if ent_exp else 0.0,
        },
        "llm_invocations": sum(1 for r in results if r["llm_invoked"]),
        "original_preserved": sum(1 for r in results if r["original_preserved"]),
        "p0_critical_failures": len(p0_failures),
        "failure_components": dict(Counter(r["first_failing_component"] for r in failures).most_common()),
        "failure_severities": dict(Counter(r["severity"] for r in failures).most_common()),
        "pipeline_latency_us": {
            "p50": pct(us_vals, 0.50),
            "p95": pct(us_vals, 0.95),
            "p99": pct(us_vals, 0.99),
            "max": us_vals[-1] if us_vals else 0,
            "mean": round(statistics.mean(us_vals), 1) if us_vals else 0,
        },
        "cli_roundtrip_ms": {
            "p50": round(pct(cli_vals, 0.50), 2),
            "p95": round(pct(cli_vals, 0.95), 2),
            "p99": round(pct(cli_vals, 0.99), 2),
            "max": round(cli_vals[-1], 2) if cli_vals else 0,
        },
        "failures": failures,
    }

    pathlib.Path(args.out_json).write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    pathlib.Path(args.raw_log).write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"DONE {corpus_path.name}: {summary['overall']['passed']}/{summary['overall']['total']} ({summary['overall']['rate_pct']}%) | P0={len(p0_failures)} | LLM={summary['llm_invocations']}")


if __name__ == "__main__":
    main()
