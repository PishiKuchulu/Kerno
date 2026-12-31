#!/usr/bin/env python3
"""
KERNO PHASE 7.7 — Pre-Edit Preservation Snapshot & Verification.

Verifies ALL protected historical archives BEFORE any Phase 7.7 code change:
- docs/evaluation/core_intelligence_v0.1.0/ (10 files)
- docs/evaluation/phase7_core_remediation_v0.2.0/ (14 files)
- docs/evaluation/extreme_core_audit_v0.3.0/ (32 files)
- docs/evaluation/phase7_5_security_hardening_v0.3.1/ (30 files)
- docs/evaluation/phase7_6_final_core_verification_v0.3.2/ (28 root files)
- docs/evaluation/phase7_6_final_core_verification_v0.3.2/supplemental/ (7 deliverables)
Plus snapshots pre-fix Release binaries.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
from datetime import datetime, timezone

P77_DIR = pathlib.Path(__file__).resolve().parent
RAW_DIR = P77_DIR / "RAW_LOGS"
REPO = P77_DIR.parents[2]
P76_DIR = REPO / "docs/evaluation/phase7_6_final_core_verification_v0.3.2"
SUPP_DIR = P76_DIR / "supplemental"


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_map(folder: pathlib.Path, expected: dict) -> dict:
    ok = bad = 0
    mismatches = []
    for name, info in expected.items():
        fp = folder / name
        if fp.exists() and sha256_file(fp) == info["sha256"]:
            ok += 1
        else:
            bad += 1
            mismatches.append(name)
    return {"matched": ok, "total": len(expected), "mismatches": bad, "mismatch_files": mismatches}


def main() -> None:
    RAW_DIR.mkdir(parents=True, exist_ok=True)
    p76_pres = json.loads((P76_DIR / "PRESERVATION_SHA256.json").read_text(encoding="utf-8"))
    supp_pres = json.loads((SUPP_DIR / "SUPPLEMENTAL_SHA256.json").read_text(encoding="utf-8"))

    hist_checks = {
        "phase6_v0_1_0": verify_map(REPO / "docs/evaluation/core_intelligence_v0.1.0", p76_pres["phase6_v0_1_0"]),
        "phase7_v0_2_0": verify_map(REPO / "docs/evaluation/phase7_core_remediation_v0.2.0", p76_pres["phase7_v0_2_0"]),
        "extreme_audit_v0_3_0": verify_map(REPO / "docs/evaluation/extreme_core_audit_v0.3.0", p76_pres["extreme_audit_v0_3_0"]),
        "phase7_5_v0_3_1": verify_map(REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1", p76_pres["phase7_5_v0_3_1"]),
        "phase7_6_v0_3_2_root": verify_map(P76_DIR, supp_pres["v032_root_snapshot"]),
        "phase7_6_supplemental": verify_map(SUPP_DIR, supp_pres["supplemental_deliverables"]),
    }

    all_ok = all(v["mismatches"] == 0 for v in hist_checks.values())
    if not all_ok:
        raise RuntimeError(f"HISTORICAL PRESERVATION MISMATCH: {hist_checks}")

    # Capture full file hashes for re-verification at end of Phase 7.7
    full_snapshots = {}
    for key, folder in [
        ("phase6_v0_1_0", REPO / "docs/evaluation/core_intelligence_v0.1.0"),
        ("phase7_v0_2_0", REPO / "docs/evaluation/phase7_core_remediation_v0.2.0"),
        ("extreme_audit_v0_3_0", REPO / "docs/evaluation/extreme_core_audit_v0.3.0"),
        ("phase7_5_v0_3_1", REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1"),
        ("phase7_6_v0_3_2_root", P76_DIR),
        ("phase7_6_supplemental", SUPP_DIR),
    ]:
        full_snapshots[key] = {
            fp.name: {"sha256": sha256_file(fp), "bytes": fp.stat().st_size}
            for fp in sorted(folder.iterdir())
            if fp.is_file()
        }

    baseline_bins = {}
    for rel in [
        "release/cli/windows-x86_64/kerno.exe",
        "release/windows/kerno-desktop.exe",
        "release/windows/WebView2Loader.dll",
    ]:
        fp = REPO / rel
        baseline_bins[rel] = {
            "exists": fp.exists(),
            "bytes": fp.stat().st_size if fp.exists() else 0,
            "sha256": sha256_file(fp) if fp.exists() else None,
        }

    out = {
        "captured_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "is_git_repo": (REPO / ".git").exists(),
        "all_verified": all_ok,
        "verification_summary": hist_checks,
        "baseline_binaries_v0_3_2": baseline_bins,
        "snapshots": full_snapshots,
    }
    (P77_DIR / "PRESERVATION_SHA256.json").write_text(json.dumps(out, ensure_ascii=False, indent=2), encoding="utf-8")
    print("PHASE 7.7 PRESERVATION SNAPSHOT OK:", all_ok)
    for k, v in hist_checks.items():
        print(f"  {k}: {v['matched']}/{v['total']} MATCH (bad={v['mismatches']})")


if __name__ == "__main__":
    main()
