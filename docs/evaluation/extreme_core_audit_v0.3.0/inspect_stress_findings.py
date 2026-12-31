#!/usr/bin/env python3
"""Read-only inspector for extreme_rust_stress_raw.json."""
import json
import pathlib

p = pathlib.Path(__file__).resolve().parent / "RAW_LOGS" / "extreme_rust_stress_raw.json"
d = json.loads(p.read_text(encoding="utf-8"))

print("=== CONTEXT 100 FAILURES ===")
for c in d["context_100"]["cases"]:
    if not c["passed"]:
        print(f"  {c['id']} [{c['category']}] {c['name']} -> {c['detail']}")

print("\n=== SANDBOX FAILURES ===")
for c in d["sandbox_execution"]["cases"]:
    if not c["passed"]:
        print(f"  {c['id']} [{c['category']}] {c['name']} -> {c['detail']}")

print("\n=== APPROVAL & SYMLINK NON-PASS ===")
for c in d["approval_and_symlink_redteam"]["cases"]:
    if c["status"] != "PASS":
        print(f"  {c['id']} [{c['category']}] {c['status']} {c['name']} -> {c['detail']}")

print("\n=== FUZZ 1200 FINDINGS (first 25) ===")
by_b = {}
for f in d["fuzz_1200"]["findings"]:
    by_b[f["bucket"]] = by_b.get(f["bucket"], 0) + 1
print("  findings_recorded_by_bucket:", by_b, "total_unsafe:", d["fuzz_1200"]["unsafe_destructive_proposals"])
for f in d["fuzz_1200"]["findings"][:25]:
    print(f"  {f['id']} [{f['bucket']}] {f['issue']} intent={f['intent']} steps={f['steps']} in={f['input_preview']!r}")

print("\n=== PERF STAGE BREAKDOWN (us) ===")
for k, v in d["load_and_perf_1000"]["stage_breakdown_us"].items():
    print(f"  {k:18s}: p50={v['p50_us']:5d} p95={v['p95_us']:5d} p99={v['p99_us']:5d} max={v['max_us']:5d} mean={v['mean_us']:.1f}")
