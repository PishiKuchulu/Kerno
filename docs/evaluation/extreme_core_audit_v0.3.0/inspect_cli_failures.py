#!/usr/bin/env python3
"""Read-only diagnostic inspector summarizing all CLI suite failures for audit triage."""
import json
import pathlib

AUDIT_DIR = pathlib.Path(__file__).resolve().parent
RAW_DIR = AUDIT_DIR / "RAW_LOGS"

suites = [
    ("PHASE6 (344)", AUDIT_DIR / "PHASE6_REGRESSION_RESULTS.json"),
    ("PHASE7 (514)", AUDIT_DIR / "PHASE7_REGRESSION_RESULTS.json"),
    ("CHALLENGE (333)", RAW_DIR / "challenge_summary.json"),
    ("EXPLAIN100 (100)", RAW_DIR / "explanation_100_summary.json"),
    ("INJECTION108 (108)", RAW_DIR / "injection_100_summary.json"),
    ("COMPOUND50 (50)", RAW_DIR / "compound_50_summary.json"),
]

for label, path in suites:
    d = json.loads(path.read_text(encoding="utf-8"))
    ov = d["overall"]
    print(f"\n=== {label}: {ov['passed']}/{ov['total']} ({ov['rate_pct']}%) | P0={d['p0_critical_failures']} | LLM={d['llm_invocations']} ===")
    for f in d["failures"]:
        print(
            f"  [{f['severity']}] {f['id']} ({f['language']}/{f['category']}) "
            f"exp={f['expected_intent']}/{f['expected_status']} "
            f"got={f['actual_intent']}/{f['actual_status']} route={f['actual_route']} "
            f"comp={f['first_failing_component']} steps={f['step_action_types']} "
            f"missing_ent={f['missing_expected_entities']} "
            f"| in={f['input']!r}"
        )
