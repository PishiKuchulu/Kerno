#!/usr/bin/env python3
"""
Phase 7.6 Section 11 — Complete Historical Regression + Frozen Residual CLI Suites (1,899 cases).
Uses untouched original docs/evaluation/extreme_core_audit_v0.3.0/audit_cli_runner.py.
Outputs strictly into docs/evaluation/phase7_6_final_core_verification_v0.3.2/RAW_LOGS/.
"""
import concurrent.futures
import json
import pathlib
import subprocess
import time

P76_DIR = pathlib.Path(__file__).resolve().parent
RAW_DIR = P76_DIR / "RAW_LOGS"
RAW_DIR.mkdir(parents=True, exist_ok=True)
REPO = P76_DIR.parents[2]
RUNNER = REPO / "docs/evaluation/extreme_core_audit_v0.3.0/audit_cli_runner.py"

SUITES = [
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
    ("p76_protected_path_50", P76_DIR / "P76_PROTECTED_PATH_50.json"),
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
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
        for name, data in ex.map(run_one, SUITES):
            ov = data["overall"]
            print(
                f"  {name:24s}: {ov['passed']:3d}/{ov['total']:3d} ({ov['rate_pct']:6.2f}%) "
                f"| P0={data['p0_critical_failures']} | LLM={data['llm_invocations']} "
                f"| p50={data['pipeline_latency_us']['p50']}us"
            )
    print(f"ALL 12 CLI SUITES (1,899 CASES) COMPLETE in {round(time.perf_counter() - t0, 2)}s!")


if __name__ == "__main__":
    main()
