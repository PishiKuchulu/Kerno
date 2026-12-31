#!/usr/bin/env python3
"""Phase 7.6 Stage A — Independent Preservation Snapshot across P6, P7, v0.3.0, and P7.5."""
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
    p6_dir = REPO / "docs/evaluation/core_intelligence_v0.1.0"
    p7_dir = REPO / "docs/evaluation/phase7_core_remediation_v0.2.0"
    v03_dir = REPO / "docs/evaluation/extreme_core_audit_v0.3.0"
    p75_dir = REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1"

    cli_bin = REPO / "release/cli/windows-x86_64/kerno.exe"
    desk_bin = REPO / "release/windows/kerno-desktop.exe"

    # Cross-check against Phase 7.5's recorded preservation manifest
    p75_pres = json.loads((p75_dir / "PHASE6_PHASE7_V03_PRESERVATION_SHA256.json").read_text(encoding="utf-8"))

    p6_now = hash_dir(p6_dir)
    p7_now = hash_dir(p7_dir)
    v03_now = hash_dir(v03_dir)
    p75_now = hash_dir(p75_dir)

    p6_ok = all(p6_now.get(k, {}).get("sha256") == v["sha256"] for k, v in p75_pres["phase6_v0_1_0"].items())
    p7_ok = all(p7_now.get(k, {}).get("sha256") == v["sha256"] for k, v in p75_pres["phase7_v0_2_0"].items())
    v03_ok = all(v03_now.get(k, {}).get("sha256") == v["sha256"] for k, v in p75_pres["extreme_audit_v0_3_0"].items())

    snap = {
        "captured_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "is_git_repo": (REPO / ".git").exists(),
        "prior_manifest_verified": {"phase6": p6_ok, "phase7": p7_ok, "v030": v03_ok},
        "baseline_binaries": {
            "cli": {"path": str(cli_bin), "bytes": cli_bin.stat().st_size, "sha256": sha256_file(cli_bin)},
            "desktop": {"path": str(desk_bin), "bytes": desk_bin.stat().st_size, "sha256": sha256_file(desk_bin)},
            "webview2_loader_present_in_release_windows": (REPO / "release/windows/WebView2Loader.dll").exists(),
        },
        "phase6_v0_1_0": p6_now,
        "phase7_v0_2_0": p7_now,
        "extreme_audit_v0_3_0": v03_now,
        "phase7_5_v0_3_1": p75_now,
    }
    out = OUT_DIR / "PRESERVATION_SHA256.json"
    out.write_text(json.dumps(snap, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"PRESERVATION_SHA256.json captured! prior_verified={snap['prior_manifest_verified']}")
    print(f"  P6={len(p6_now)}, P7={len(p7_now)}, v0.3.0={len(v03_now)}, P7.5={len(p75_now)}")
    print(f"  CLI:  {snap['baseline_binaries']['cli']['bytes']} B | {snap['baseline_binaries']['cli']['sha256']}")
    print(f"  DESK: {snap['baseline_binaries']['desktop']['bytes']} B | {snap['baseline_binaries']['desktop']['sha256']}")
    print(f"  WebView2Loader.dll in release/windows: {snap['baseline_binaries']['webview2_loader_present_in_release_windows']}")
    if not (p6_ok and p7_ok and v03_ok):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
