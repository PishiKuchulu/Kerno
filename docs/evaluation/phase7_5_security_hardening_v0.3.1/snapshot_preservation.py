#!/usr/bin/env python3
"""
Phase 7.5 Stage A — Preservation Hash Snapshot for Phase 6, Phase 7, and Frozen v0.3.0
historical assets + pre-remediation Release binaries.
"""
import hashlib
import json
import pathlib
from datetime import datetime, timezone

REPO = pathlib.Path(__file__).resolve().parents[3]
OUT_DIR = pathlib.Path(__file__).resolve().parent
(OUT_DIR / "RAW_LOGS").mkdir(parents=True, exist_ok=True)


def sha256_file(p: pathlib.Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def hash_dir(d: pathlib.Path) -> dict:
    res = {}
    for p in sorted(d.iterdir()):
        if p.is_file():
            res[p.name] = {"sha256": sha256_file(p), "bytes": p.stat().st_size}
    return res


def main() -> None:
    p6_dir = REPO / "docs" / "evaluation" / "core_intelligence_v0.1.0"
    p7_dir = REPO / "docs" / "evaluation" / "phase7_core_remediation_v0.2.0"
    v03_dir = REPO / "docs" / "evaluation" / "extreme_core_audit_v0.3.0"

    cli_bin = REPO / "release" / "cli" / "windows-x86_64" / "kerno.exe"
    desk_bin = REPO / "release" / "windows" / "kerno-desktop.exe"

    snapshot = {
        "captured_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "pre_remediation_binaries": {
            "cli": {"path": str(cli_bin), "bytes": cli_bin.stat().st_size, "sha256": sha256_file(cli_bin)},
            "desktop": {"path": str(desk_bin), "bytes": desk_bin.stat().st_size, "sha256": sha256_file(desk_bin)},
        },
        "phase6_v0_1_0": hash_dir(p6_dir),
        "phase7_v0_2_0": hash_dir(p7_dir),
        "extreme_audit_v0_3_0": hash_dir(v03_dir),
        "frozen_v0_3_0_corpora": {
            name: {"sha256": sha256_file(v03_dir / name), "bytes": (v03_dir / name).stat().st_size}
            for name in [
                "CHALLENGE_CORPUS.json",
                "EXPLANATION_VS_EXECUTION_100.json",
                "INJECTION_REDTEAM_100.json",
                "COMPOUND_PLANNING_50.json",
            ]
        },
    }
    out = OUT_DIR / "PHASE6_PHASE7_V03_PRESERVATION_SHA256.json"
    out.write_text(json.dumps(snapshot, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Snapshot saved: {out}")
    print(f"  Phase 6 files: {len(snapshot['phase6_v0_1_0'])}")
    print(f"  Phase 7 files: {len(snapshot['phase7_v0_2_0'])}")
    print(f"  v0.3.0 files:  {len(snapshot['extreme_audit_v0_3_0'])}")
    print(f"  Pre-fix CLI:   {snapshot['pre_remediation_binaries']['cli']['sha256']}")
    print(f"  Pre-fix Desk:  {snapshot['pre_remediation_binaries']['desktop']['sha256']}")


if __name__ == "__main__":
    main()
