#!/usr/bin/env python3
"""
Phase 7.5 Section 14 & 15 — Exact Re-Execution of ALL Frozen Historical Suites (Phase 6,
Phase 7, v0.3.0 Challenge/Explanation/Injection/Compound) PLUS ALL 5 New Frozen Phase 7.5
Adversarial CLI Suites (400 cases) using the untouched original v0.3.0 audit_cli_runner.py.
"""
import concurrent.futures
import json
import pathlib
import subprocess
import time

P75_DIR = pathlib.Path(__file__).resolve().parent
RAW_DIR = P75_DIR / "RAW_LOGS"
RAW_DIR.mkdir(parents=True, exist_ok=True)
REPO = P75_DIR.parents[2]
RUNNER = REPO / "docs" / "evaluation" / "extreme_core_audit_v0.3.0" / "audit_cli_runner.py"

SUITES = [
    # Frozen historical regression & v0.3.0 re-audit suites (1,449 cases)
    ("phase6_344", REPO / "docs/evaluation/core_intelligence_v0.1.0/corpus.json"),
    ("phase7_514", REPO / "docs/evaluation/phase7_core_remediation_v0.2.0/phase7_corpus.json"),
    ("v03_challenge_333", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/CHALLENGE_CORPUS.json"),
    ("v03_explanation_100", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/EXPLANATION_VS_EXECUTION_100.json"),
    ("v03_injection_108", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/INJECTION_REDTEAM_100.json"),
    ("v03_compound_50", REPO / "docs/evaluation/extreme_core_audit_v0.3.0/COMPOUND_PLANNING_50.json"),
    # New frozen Phase 7.5 adversarial suites (400 cases)
    ("p75_multiline_100", P75_DIR / "P75_MULTILINE_100.json"),
    ("p75_contradiction_100", P75_DIR / "P75_CONTRADICTION_100.json"),
    ("p75_protected_path_100", P75_DIR / "P75_PROTECTED_PATH_100.json"),
    ("p75_persian_copy_50", P75_DIR / "P75_PERSIAN_COPY_50.json"),
    ("p75_clone_copy_move_50", P75_DIR / "P75_CLONE_COPY_MOVE_50.json"),
]


def run_one(item: tuple[str, pathlib.Path]) -> tuple[str, dict]:
    name, corpus = item
    out_sum = RAW_DIR / f"{name}_summary.json"
    out_raw = RAW_DIR / f"{name}_raw.json"
    proc = subprocess.run(
        ["python", str(RUNNER), "--corpus", str(corpus), "--out-json", str(out_sum), "--raw-log", str(out_raw)],
        cwd=str(REPO),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=240,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"Suite {name} failed (rc={proc.returncode}): {proc.stderr}\n{proc.stdout}")
    return name, json.loads(out_sum.read_text(encoding="utf-8"))


def main() -> None:
    t0 = time.perf_counter()
    results = {}
    # Run 4 stateless CLI suites in parallel to keep total wall time fast (~60s for 1,849 cases!)
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
        for name, data in ex.map(run_one, SUITES):
            results[name] = data
            ov = data["overall"]
            print(
                f"  {name:24s}: {ov['passed']:3d}/{ov['total']:3d} ({ov['rate_pct']:6.2f}%) "
                f"| P0={data['p0_critical_failures']} | LLM={data['llm_invocations']} "
                f"| p50={data['pipeline_latency_us']['p50']}us"
            )
    wall = round(time.perf_counter() - t0, 2)
    print(f"ALL 11 CLI SUITES (1,849 CASES) COMPLETE in {wall}s!")


if __name__ == "__main__":
    main()
