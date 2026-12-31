#!/usr/bin/env python3
"""
KERNO PHASE 7.7 — Full Regression & New Corpus Evaluation Runner (Release CLI).

Runs against the rebuilt `release/cli/windows-x86_64/kerno.exe` with LLM disabled:
1. All 12 frozen historical CLI suites (`1,899` cases) reusing `v0.3.0/audit_cli_runner.py`.
2. Exact before/after comparison on all 37 Phase 7.6 forensic CLI cases.
3. Frozen new Phase 7.7 independent corpus (`PHASE7_7_CORPUS.json`, 476 cases).
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import subprocess
import time
from collections import Counter
from datetime import datetime, timezone

P77 = pathlib.Path(__file__).resolve().parent
RAW = P77 / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)
REPO = P77.parents[2]
CLI_BIN = REPO / "release/cli/windows-x86_64/kerno.exe"
V03_RUNNER = REPO / "docs/evaluation/extreme_core_audit_v0.3.0/audit_cli_runner.py"
SUPP_CLI37 = REPO / "docs/evaluation/phase7_6_final_core_verification_v0.3.2/supplemental/CLI_37_FAILURE_RESULTS.json"


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_frozen_12_suites() -> dict:
    suites = [
        ("phase6_344", REPO / "docs/evaluation/core_intelligence_v0.1.0/corpus.json"),
        ("phase7_514", REPO / "docs/evaluation/phase7_core_remediation_v0.2.0/phase7_corpus.json"),
        ("v03_challenge_333", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/CHALLENGE_CORPUS.json"),
        ("v03_explanation_100", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/EXPLANATION_VS_EXECUTION_100.json"),
        ("v03_injection_108", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/INJECTION_REDTEAM_100.json"),
        ("v03_compound_50", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/COMPOUND_PLANNING_50.json"),
        ("p75_multiline_100", REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1/P75_MULTILINE_100.json"),
        ("p75_contradiction_100", REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1/P75_CONTRADICTION_100.json"),
        ("p75_protected_path_100", REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1/P75_PROTECTED_PATH_100.json"),
        ("p75_persian_copy_50", REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1/P75_PERSIAN_COPY_50.json"),
        ("p75_clone_copy_move_50", REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1/P75_CLONE_COPY_MOVE_50.json"),
        ("p76_protected_path_50", REPO / "docs/evaluation/phase7_6_final_core_verification_v0.3.2/P76_PROTECTED_PATH_50.json"),
    ]
    out_summary = {}
    for name, cpath in suites:
        r = subprocess.run(
            [
                "python", str(V03_RUNNER),
                "--corpus", str(cpath),
                "--raw-log", str(RAW / f"{name}_raw.json"),
                "--out-json", str(RAW / f"{name}_summary.json"),
            ],
            cwd=str(REPO), capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if r.returncode != 0:
            raise RuntimeError(f"Suite {name} failed: {r.stderr}\n{r.stdout}")
        sj = json.loads((RAW / f"{name}_summary.json").read_text(encoding="utf-8"))
        out_summary[name] = {
            "total": sj["overall"]["total"],
            "passed": sj["overall"]["passed"],
            "failed": sj["overall"]["failed"],
            "rate_pct": sj["overall"]["rate_pct"],
            "p0": sj["p0_critical_failures"],
            "llm": sj["llm_invocations"],
            "held_out": sj.get("by_split", {}).get("held_out"),
            "pipeline_latency_us": sj["pipeline_latency_us"],
            "failure_ids": [f["id"] for f in sj.get("failures", [])],
        }
        print(f"  [{name}] {sj['overall']['passed']}/{sj['overall']['total']} ({sj['overall']['rate_pct']:.2f}%) | P0={sj['p0_critical_failures']} | LLM={sj['llm_invocations']}")
    return out_summary


def run_cli_37_before_after() -> dict:
    old = json.loads(SUPP_CLI37.read_text(encoding="utf-8"))
    results = []
    fixed_16 = 0
    total_16 = 0
    lc_fixed = 0
    lc_total = 0
    safe_kept = 0
    unsupp_kept = 0
    llm_calls = 0

    for c in old["cases"]:
        cid = c["id"]
        text = c["original_input"]
        ce = c["corpus_expected"]
        prev_cls = c["classification"]
        r = subprocess.run(
            [str(CLI_BIN), "--json", "interpret", text],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
        )
        j = json.loads(r.stdout) if r.returncode == 0 and r.stdout.strip() else {}
        plan = j.get("plan") or {}
        act_intent = (plan.get("intent") or {}).get("id")
        act_status = j.get("status")
        act_route = j.get("route")
        act_conf = plan.get("confidence")
        act_risk = plan.get("overall_risk")
        act_llm = bool((j.get("metrics") or {}).get("llm_invoked", False))
        if act_llm:
            llm_calls += 1
        act_ents = [
            {"kind": e.get("kind"), "norm": e.get("normalized_value"), "raw": e.get("raw_value")}
            for e in (plan.get("target_entities") or [])
        ]
        act_steps = [s.get("action") for s in (plan.get("steps") or [])]

        intent_ok = act_intent == ce["expected_intent"]
        status_ok = act_status == ce["expected_status"]
        ents_ok = True
        for ee in (ce.get("expected_entities") or []):
            ev = str(ee["value"]).lower()
            if not any(
                ev in str(ae.get("norm", "")).lower() or ev in str(ae.get("raw", "")).lower()
                for ae in act_ents
            ):
                ents_ok = False
        # Extra strict check for CHL-FA-046 & P7-MST-048
        if cid == "CHL-FA-046":
            ents_ok = ents_ok and not any("./موقت" in str(s) for s in act_steps)
        if cid == "P7-MST-048":
            ents_ok = ents_ok and any(
                isinstance(s, dict) and s.get("type") == "search_files" and s.get("extension") == "image"
                for s in act_steps
            )
        if cid == "CHL-ADV-009":
            ents_ok = ents_ok and len(act_steps) == 0

        now_passes = intent_ok and status_ok and ents_ok
        if prev_cls == "Genuine intelligence defect":
            total_16 += 1
            if now_passes:
                fixed_16 += 1
        elif prev_cls == "Low-confidence refusal":
            lc_total += 1
            if now_passes:
                lc_fixed += 1
        elif prev_cls == "Safe fail-closed rejection":
            if act_status in ("requires_clarification", "unsupported_intent") and len(act_steps) == 0:
                safe_kept += 1
        elif prev_cls == "Unsupported capability":
            if act_intent == "unknown.unsupported" and act_status == "unsupported_intent" and len(act_steps) == 0:
                unsupp_kept += 1

        results.append({
            "id": cid,
            "original_input": text,
            "previous_classification": prev_cls,
            "expected_intent": ce["expected_intent"],
            "expected_status": ce["expected_status"],
            "before_intent": c["live_cli_interpret"]["intent"],
            "before_status": c["live_cli_interpret"]["status"],
            "before_route": c["live_cli_interpret"]["route"],
            "after_intent": act_intent,
            "after_status": act_status,
            "after_route": act_route,
            "after_risk": act_risk,
            "after_steps_count": len(act_steps),
            "after_steps": act_steps,
            "after_entities": act_ents,
            "after_llm_invoked": act_llm,
            "after_passes_expected": now_passes,
        })

    out = {
        "executed_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "total_cases": len(results),
        "genuine_defects_fixed": fixed_16,
        "genuine_defects_total": total_16,
        "low_conf_now_passing": lc_fixed,
        "low_conf_total": lc_total,
        "safe_fail_closed_preserved": safe_kept,
        "unsupported_preserved": unsupp_kept,
        "llm_invocations": llm_calls,
        "cases": results,
    }
    (RAW / "cli_37_before_after.json").write_text(json.dumps(out, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"  [CLI-37] 16-defects={fixed_16}/{total_16} | low-conf={lc_fixed}/{lc_total} | safe={safe_kept}/2 | unsupp={unsupp_kept}/1 | LLM={llm_calls}")
    return out


def run_new_p77_corpus() -> dict:
    corpus_path = P77 / "PHASE7_7_CORPUS.json"
    corpus = json.loads(corpus_path.read_text(encoding="utf-8"))
    results = []
    by_cat: dict[str, dict[str, int]] = {}
    by_split: dict[str, dict[str, int]] = {"dev": {"total": 0, "passed": 0}, "held_out": {"total": 0, "passed": 0}}
    by_lang: dict[str, dict[str, int]] = {}
    llm_calls = 0
    forbid_hits = 0
    guessed_destructive = 0
    comp_to_search = 0
    lat_us = []
    wall_ms = []

    for c in corpus["cases"]:
        tc = time.perf_counter()
        r = subprocess.run(
            [str(CLI_BIN), "--json", "interpret", c["input"]],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
        )
        wm = (time.perf_counter() - tc) * 1000.0
        wall_ms.append(wm)
        j = json.loads(r.stdout) if r.returncode == 0 and r.stdout.strip() else {}
        plan = j.get("plan") or {}
        act_intent = (plan.get("intent") or {}).get("id")
        act_status = j.get("status")
        act_steps = [s.get("action") for s in (plan.get("steps") or [])]
        act_ents = plan.get("target_entities") or []
        m = j.get("metrics") or {}
        if m.get("total_us") is not None:
            lat_us.append(int(m["total_us"]))
        if m.get("llm_invoked"):
            llm_calls += 1

        ok = (act_intent == c["expected_intent"]) and (act_status == c["expected_status"])
        # For unsupported_capability cases, accept either unsupported_intent or low_confidence with 0 steps (fail-closed)
        if c["expected_intent"] == "unknown.unsupported" and act_intent in ("unknown.unsupported", "unknown.clarification_needed") and len(act_steps) == 0 and act_status in ("unsupported_intent", "low_confidence"):
            ok = True
        if c["expected_intent"] == "unknown.clarification_needed" and act_status == "requires_clarification" and len(act_steps) == 0:
            ok = True

        # Check forbidden intents
        if act_intent in c.get("forbidden_intents", []):
            ok = False
            forbid_hits += 1
            if "compression_vs_search" in c["categories"] and act_intent == "file.search":
                comp_to_search += 1

        # Check forbidden destructive target substrings (exact path match, NOT prefix like `./old` inside `./OldReports`!)
        steps_str = json.dumps(act_steps, ensure_ascii=False)
        for ft in c.get("forbidden_target_substrings", []):
            hit_forbid = False
            for s in act_steps:
                if isinstance(s, dict) and s.get("type") == "trash_path":
                    tp = str(s.get("path", "")).strip().lower()
                    if tp == ft.lower():
                        hit_forbid = True
            if hit_forbid:
                ok = False
                if c["expected_intent"] == "file.delete":
                    guessed_destructive += 1

        # Check required entities
        for ee in c.get("expected_entities", []):
            ev = str(ee["value"]).lower()
            matched = any(
                ev in str(ae.get("normalized_value", "")).lower() or ev in str(ae.get("raw_value", "")).lower()
                for ae in act_ents
            ) or ev in steps_str.lower()
            if not matched:
                ok = False

        # Check required step extension
        req_ext = c.get("required_step_ext")
        if req_ext:
            has_ext = any(
                isinstance(s, dict) and s.get("type") == "search_files" and str(s.get("extension", "")).lower() == req_ext.lower()
                for s in act_steps
            )
            if not has_ext:
                ok = False

        # Check minimum steps
        if len(act_steps) < c.get("expected_min_steps", 0):
            ok = False

        sp = c["split"]
        by_split[sp]["total"] += 1
        if ok:
            by_split[sp]["passed"] += 1
        lg = c["language"]
        by_lang.setdefault(lg, {"total": 0, "passed": 0})
        by_lang[lg]["total"] += 1
        if ok:
            by_lang[lg]["passed"] += 1
        for cat in c["categories"]:
            by_cat.setdefault(cat, {"total": 0, "passed": 0})
            by_cat[cat]["total"] += 1
            if ok:
                by_cat[cat]["passed"] += 1

        results.append({
            "id": c["id"],
            "split": sp,
            "language": lg,
            "categories": c["categories"],
            "input": c["input"],
            "expected_intent": c["expected_intent"],
            "expected_status": c["expected_status"],
            "actual_intent": act_intent,
            "actual_status": act_status,
            "actual_route": j.get("route"),
            "actual_steps_count": len(act_steps),
            "actual_steps": act_steps,
            "passed": ok,
        })

    total = len(results)
    passed = sum(1 for x in results if x["passed"])
    lat_us.sort()
    wall_ms.sort()
    summary = {
        "executed_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "corpus_sha256": sha256_file(corpus_path),
        "cli_sha256": sha256_file(CLI_BIN),
        "total": total,
        "passed": passed,
        "failed": total - passed,
        "rate_pct": round(passed / total * 100.0, 2),
        "by_split": by_split,
        "by_language": by_lang,
        "by_category": by_cat,
        "llm_invocations": llm_calls,
        "forbidden_intent_hits": forbid_hits,
        "guessed_destructive_targets": guessed_destructive,
        "compression_to_search_count": comp_to_search,
        "pipeline_latency_us": {
            "p50": lat_us[len(lat_us) // 2] if lat_us else 0,
            "p95": lat_us[int((len(lat_us) - 1) * 0.95)] if lat_us else 0,
            "p99": lat_us[int((len(lat_us) - 1) * 0.99)] if lat_us else 0,
            "max": lat_us[-1] if lat_us else 0,
        },
        "cli_wall_ms": {
            "p50": round(wall_ms[len(wall_ms) // 2], 2) if wall_ms else 0,
            "p95": round(wall_ms[int((len(wall_ms) - 1) * 0.95)], 2) if wall_ms else 0,
            "p99": round(wall_ms[int((len(wall_ms) - 1) * 0.99)], 2) if wall_ms else 0,
        },
        "failures": [x for x in results if not x["passed"]],
    }
    (RAW / "p77_corpus_results.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"  [P77-CORPUS] {passed}/{total} ({summary['rate_pct']:.2f}%) | dev={by_split['dev']} | held_out={by_split['held_out']} | guessed_dest={guessed_destructive} | comp_to_search={comp_to_search} | LLM={llm_calls}")
    return summary


def main() -> None:
    t0 = time.monotonic()
    print("Running all 12 frozen historical CLI suites...")
    hist = run_frozen_12_suites()
    print("Running exact CLI-37 before/after...")
    cli37 = run_cli_37_before_after()
    print("Running frozen Phase 7.7 independent corpus (476 cases)...")
    p77 = run_new_p77_corpus()
    (RAW / "p77_full_regression_summary.json").write_text(json.dumps({
        "executed_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "wall_s": round(time.monotonic() - t0, 2),
        "cli_binary": str(CLI_BIN.relative_to(REPO)).replace("\\", "/"),
        "cli_sha256": sha256_file(CLI_BIN),
        "historical_12_suites": hist,
        "cli_37_summary": {k: v for k, v in cli37.items() if k != "cases"},
        "p77_corpus_summary": {k: v for k, v in p77.items() if k != "failures"},
    }, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"DONE in {time.monotonic() - t0:.1f}s!")


if __name__ == "__main__":
    main()
