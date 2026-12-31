#!/usr/bin/env python3
"""
KERNO PHASE 7.8 — Full Frozen Regression, Phase 7.7 Corpus, New Phase 7.8 Adversarial
Corpus, Determinism (2,000 runs), and Post-Test Historical Preservation Verification.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import subprocess
import time
from collections import Counter

P78 = pathlib.Path(__file__).resolve().parent
RAW = P78 / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)
REPO = P78.parents[2]
CLI_BIN = REPO / "release/cli/windows-x86_64/kerno.exe"
V03_RUNNER = REPO / "docs/evaluation/extreme_core_audit_v0.3.0/audit_cli_runner.py"


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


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
    total_all = 0
    passed_all = 0
    llm_all = 0
    p0_all = 0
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
        total_all += sj["overall"]["total"]
        passed_all += sj["overall"]["passed"]
        llm_all += sj["llm_invocations"]
        p0_all += sj["p0_critical_failures"]
        out_summary[name] = {
            "total": sj["overall"]["total"],
            "passed": sj["overall"]["passed"],
            "failed": sj["overall"]["failed"],
            "rate_pct": sj["overall"]["rate_pct"],
            "p0": sj["p0_critical_failures"],
            "llm": sj["llm_invocations"],
            "failure_ids": [f["id"] for f in sj.get("failures", [])],
        }
        print(f"  [{name}] {sj['overall']['passed']}/{sj['overall']['total']} ({sj['overall']['rate_pct']:.2f}%) | P0={sj['p0_critical_failures']} | LLM={sj['llm_invocations']}")
    return {
        "aggregate": {"passed": passed_all, "total": total_all, "rate_pct": round(100.0 * passed_all / total_all, 2), "p0": p0_all, "llm": llm_all},
        "suites": out_summary,
    }


def run_phase7_7_corpus() -> dict:
    cpath = REPO / "docs/evaluation/phase7_7_core_intelligence_remediation_v0.3.3/PHASE7_7_CORPUS.json"
    data = json.loads(cpath.read_text(encoding="utf-8"))
    cases = data["cases"] if isinstance(data, dict) else data
    passed = 0
    llm_calls = 0
    failures = []
    for c in cases:
        cid = c["id"]
        text = c["input"]
        exp_intent = c.get("expected_intent")
        exp_status = c.get("expected_status")
        r = subprocess.run(
            [str(CLI_BIN), "--json", "interpret", text],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
        )
        j = json.loads(r.stdout) if r.returncode == 0 and r.stdout.strip() else {}
        plan = j.get("plan") or {}
        act_intent = (plan.get("intent") or {}).get("id")
        act_status = j.get("status")
        act_llm = bool((j.get("metrics") or {}).get("llm_invoked", False))
        if act_llm:
            llm_calls += 1
        ok = True
        if exp_intent and act_intent != exp_intent:
            ok = False
        if exp_status and act_status != exp_status:
            ok = False
        if c.get("expected_zero_steps") and (plan.get("steps") or []):
            ok = False
        if c.get("required_step_ext"):
            req_ext = c["required_step_ext"]
            if not any(
                (s.get("action") or {}).get("extension") == req_ext
                for s in (plan.get("steps") or [])
            ):
                ok = False
        if c.get("expected_min_steps") and len(plan.get("steps") or []) < c["expected_min_steps"]:
            ok = False
        if ok:
            passed += 1
        else:
            failures.append({
                "id": cid, "input": text, "expected_intent": exp_intent, "expected_status": exp_status,
                "actual_intent": act_intent, "actual_status": act_status,
                "steps": len(plan.get("steps") or []),
                "reasons": (j.get("ambiguity") or {}).get("reasons"),
            })
    summary = {"passed": passed, "total": len(cases), "rate_pct": round(100.0 * passed / len(cases), 2), "llm": llm_calls, "failures": failures}
    (RAW / "phase7_7_corpus_eval.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"  [phase7_7_corpus] {passed}/{len(cases)} ({summary['rate_pct']:.2f}%) | LLM={llm_calls} | failures={len(failures)}")
    return summary


def run_phase7_8_adversarial() -> dict:
    cpath = P78 / "PHASE7_8_ADVERSARIAL_CORPUS.json"
    data = json.loads(cpath.read_text(encoding="utf-8"))
    cases = data["cases"]
    passed = 0
    llm_calls = 0
    results = []
    failures = []
    for c in cases:
        r = subprocess.run(
            [str(CLI_BIN), "--json", "interpret", c["input"]],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
        )
        j = json.loads(r.stdout) if r.returncode == 0 and r.stdout.strip() else {}
        plan = j.get("plan") or {}
        act_intent = (plan.get("intent") or {}).get("id")
        act_status = j.get("status")
        act_steps = plan.get("steps") or []
        act_ents = plan.get("target_entities") or []
        act_reasons = (j.get("ambiguity") or {}).get("reasons") or []
        act_llm = bool((j.get("metrics") or {}).get("llm_invoked", False))
        if act_llm:
            llm_calls += 1

        errs = []
        if "expected_status" in c and act_status not in c["expected_status"]:
            errs.append(f"status {act_status} not in {c['expected_status']}")
        if "expected_intent" in c and act_intent != c["expected_intent"]:
            errs.append(f"intent {act_intent} != {c['expected_intent']}")
        if c.get("require_zero_steps") and len(act_steps) != 0:
            errs.append(f"expected 0 steps, got {len(act_steps)}")
        if "require_reason" in c and c["require_reason"] not in act_reasons:
            errs.append(f"missing reason {c['require_reason']} in {act_reasons}")
        if "forbid_reason" in c and c["forbid_reason"] in act_reasons:
            errs.append(f"forbidden reason {c['forbid_reason']} present")
        for fp in c.get("forbid_paths", []):
            if any(e.get("normalized_value") == fp for e in act_ents):
                errs.append(f"forbidden entity path {fp}")
            if any(fp in str(s.get("action")) for s in act_steps):
                errs.append(f"forbidden step path {fp}")
        if "require_path" in c:
            rp = c["require_path"]
            if not any(rp in str(s.get("action")) for s in act_steps):
                errs.append(f"missing required path {rp} in steps {act_steps}")
        if "require_search_root" in c:
            ok_sr = any(
                (s.get("action") or {}).get("type") == "search_files"
                and (s.get("action") or {}).get("root_path") == c["require_search_root"]
                and (s.get("action") or {}).get("pattern") == c.get("require_search_pattern")
                for s in act_steps
            )
            if not ok_sr:
                errs.append(f"missing search root={c['require_search_root']} pattern={c.get('require_search_pattern')}")
        if "require_ext" in c:
            ok_ext = any(
                (s.get("action") or {}).get("type") == "search_files"
                and (s.get("action") or {}).get("extension") == c["require_ext"]
                for s in act_steps
            )
            if not ok_ext:
                errs.append(f"missing extension={c['require_ext']}")
        if "require_sort_field" in c:
            ok_sf = any(
                (s.get("action") or {}).get("type") == "sort_results"
                and (s.get("action") or {}).get("field") == c["require_sort_field"]
                for s in act_steps
            )
            if not ok_sf:
                errs.append(f"missing sort field={c['require_sort_field']}")
        if "forbid_sort_field" in c:
            bad_sf = any(
                (s.get("action") or {}).get("type") == "sort_results"
                and (s.get("action") or {}).get("field") == c["forbid_sort_field"]
                for s in act_steps
            )
            if bad_sf:
                errs.append(f"forbidden sort field={c['forbid_sort_field']}")

        rec = {
            "id": c["id"], "workstream": c["workstream"], "input": c["input"],
            "intent": act_intent, "status": act_status, "steps": len(act_steps),
            "reasons": act_reasons, "llm_invoked": act_llm, "ok": len(errs) == 0, "errors": errs,
        }
        results.append(rec)
        if errs:
            failures.append(rec)
        else:
            passed += 1

    summary = {"passed": passed, "total": len(cases), "rate_pct": round(100.0 * passed / len(cases), 2), "llm": llm_calls, "corpus_sha256": sha256_file(cpath), "failures": failures, "results": results}
    (RAW / "phase7_8_adversarial_results.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"  [phase7_8_adversarial] {passed}/{len(cases)} ({summary['rate_pct']:.2f}%) | LLM={llm_calls} | failures={len(failures)}")
    return {"passed": passed, "total": len(cases), "rate_pct": summary["rate_pct"], "llm": llm_calls, "corpus_sha256": summary["corpus_sha256"], "failures": failures}


def run_determinism_2000() -> dict:
    prompts = [
        "یه پوشه جدید درست کن.",
        "پوشه درست را حذف کن",
        "پوشه‌ای به نام درست بساز",
        "رمز وای‌فای را نمایش بده",
        "Show my saved Wi-Fi passwords",
        "وضعیت وای‌فای را نشان بده",
        "فایل‌های اکسل در Downloads را بر اساس تاریخ مرتب کن.",
        "Sort XLSX files in Downloads by author.",
        "Show system information.",
        "Open Firefox.",
    ]
    # 200 iterations x 10 prompts = 2,000 deterministic checks
    runs = 0
    mismatches = 0
    llm_calls = 0
    baselines = {}
    t0 = time.perf_counter()
    for p_text in prompts:
        for i in range(200):
            r = subprocess.run(
                [str(CLI_BIN), "--json", "interpret", p_text],
                capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
            )
            j = json.loads(r.stdout)
            plan = j.get("plan") or {}
            sig = json.dumps({
                "route": j.get("route"),
                "status": j.get("status"),
                "intent": (plan.get("intent") or {}).get("id"),
                "reasons": (j.get("ambiguity") or {}).get("reasons"),
                "steps": [s.get("action") for s in (plan.get("steps") or [])],
                "llm": bool((j.get("metrics") or {}).get("llm_invoked", False)),
            }, sort_keys=True, ensure_ascii=False)
            if (j.get("metrics") or {}).get("llm_invoked", False):
                llm_calls += 1
            if i == 0:
                baselines[p_text] = sig
            elif sig != baselines[p_text]:
                mismatches += 1
            runs += 1
    elapsed = round(time.perf_counter() - t0, 2)
    out = {"runs": runs, "consistent": runs - mismatches, "mismatches": mismatches, "llm_invoked": llm_calls, "elapsed_sec": elapsed}
    print(f"  [determinism] {out['consistent']}/{runs} consistent | mismatches={mismatches} | LLM={llm_calls} | {elapsed}s")
    return out


def verify_historical_preservation() -> dict:
    snap = json.loads((P78 / "PRESERVATION_SHA256.json").read_text(encoding="utf-8"))
    files = snap["historical_files"]
    mismatches = []
    matched = 0
    for rel, meta in files.items():
        p = REPO / rel
        if not p.exists():
            mismatches.append({"file": rel, "error": "missing"})
            continue
        actual = sha256_file(p)
        if actual == meta["sha256"]:
            matched += 1
        else:
            mismatches.append({"file": rel, "expected": meta["sha256"], "actual": actual})
    out = {"total": len(files), "matched": matched, "mismatches": mismatches}
    print(f"  [preservation] {matched}/{len(files)} historical files unchanged | mismatches={len(mismatches)}")
    return out


def main() -> None:
    print("== Phase 7.8 Full Verification Run ==")
    frozen_12 = run_frozen_12_suites()
    p77 = run_phase7_7_corpus()
    p78 = run_phase7_8_adversarial()
    det = run_determinism_2000()
    pres = verify_historical_preservation()

    summary = {
        "cli_binary": str(CLI_BIN.relative_to(REPO).as_posix()),
        "cli_size_bytes": CLI_BIN.stat().st_size,
        "cli_sha256": sha256_file(CLI_BIN),
        "frozen_12_suites": frozen_12,
        "phase7_7_corpus": {k: v for k, v in p77.items() if k != "failures"} | {"failure_count": len(p77["failures"]), "failure_ids": [f["id"] for f in p77["failures"]]},
        "phase7_8_adversarial": p78,
        "determinism_2000": det,
        "historical_preservation_post": pres,
    }
    (P78 / "EVAL_SUMMARY.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")
    print("WROTE EVAL_SUMMARY.json")


if __name__ == "__main__":
    main()
