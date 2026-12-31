#!/usr/bin/env python3
"""
Phase 7.9 Remediation — P79-003: Updates `release/RELEASE_MANIFEST.json` strictly from
actual on-disk file sizes & SHA-256 hashes, then independently validates every entry,
cross-checks `release/SHA256SUMS.txt`, and verifies zero binary modifications.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
from datetime import datetime, timezone

REPO = pathlib.Path(__file__).resolve().parents[3]
REL = REPO / "release"
RAW = pathlib.Path(__file__).resolve().parent / "RAW_LOGS"

ORDERED_ARTIFACTS = [
    "windows/kerno-desktop.exe",
    "windows/WebView2Loader.dll",
    "cli/windows-x86_64/kerno.exe",
    "SBOM/kerno-0.1.0-sbom.cdx.json",
    "LICENSES/THIRD_PARTY_LICENSES.md",
    "model-installation/MODEL_SETUP_GUIDE.md",
    "README.md",
    "RELEASE_NOTES.md",
    "SHA256SUMS.txt",
]


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for ch in iter(lambda: f.read(1048576), b""):
            h.update(ch)
    return h.hexdigest()


def main() -> None:
    artifacts = []
    for rel_p in ORDERED_ARTIFACTS:
        fp = REL / rel_p
        if not fp.exists():
            raise FileNotFoundError(f"Expected release artifact missing: {fp}")
        artifacts.append({
            "path": rel_p,
            "size_bytes": fp.lstat().st_size,
            "sha256": sha256_file(fp),
        })

    # Verify no unexpected extra files exist inside release/ (except RELEASE_MANIFEST.json itself)
    actual_rel_files = {
        p.relative_to(REL).as_posix()
        for p in REL.rglob("*")
        if p.is_file() and p.relative_to(REL).as_posix() != "RELEASE_MANIFEST.json"
    }
    missing_from_manifest = sorted(actual_rel_files - set(ORDERED_ARTIFACTS))
    if missing_from_manifest:
        raise RuntimeError(f"Files present in release/ but omitted from manifest: {missing_from_manifest}")

    manifest = {
        "product": "Kerno",
        "version": "0.1.0",
        "edition": "KERNO_CORE",
        "distribution_form": "staged_portable_release_build",
        "installer_available": False,
        "release_decision": "CORE_RELEASE_BLOCKED",
        "target_verified_os": "windows-x86_64",
        "verified_host_os": "Windows 10 Pro 10.0.19045 x86_64",
        "webview2_runtime_verified": "158.0.4370.33",
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "artifacts": artifacts,
        "blockers": [
            "P79-010 (BLOCKED_ENVIRONMENT): OS-level airgap test (NIC disabled / Windows Firewall block) not executed without owner/admin authorization; child msedgewebview2.exe Chromium runtime may initiate background Microsoft network requests unless OS-isolated (Kerno Rust Core binaries import 0 network DLLs and initiate 0 outbound calls)"
        ],
        "platform_limitations": [
            "Windows 11 x86_64: supported by target architecture, not independently verified locally",
            "Linux x86_64: native runtime/CI verification pending (BLOCKED_ENVIRONMENT)",
            "macOS arm64/x86_64: native runtime/CI verification pending (BLOCKED_ENVIRONMENT)",
            "Installers: no MSI/NSIS/DEB/DMG installer bundle included; staged portable release only",
            "Optional Local AI (Phase 8): not bundled and not started"
        ],
    }

    man_path = REL / "RELEASE_MANIFEST.json"
    man_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    # Independent re-read verification
    loaded = json.loads(man_path.read_text(encoding="utf-8"))
    checks = []
    all_ok = True
    for entry in loaded["artifacts"]:
        fp = REL / entry["path"]
        exists = fp.exists()
        actual_sz = fp.lstat().st_size if exists else None
        actual_sha = sha256_file(fp) if exists else None
        ok = exists and actual_sz == entry["size_bytes"] and actual_sha == entry["sha256"]
        if not ok:
            all_ok = False
        checks.append({
            "path": f"release/{entry['path']}",
            "exists": exists,
            "size_bytes": actual_sz,
            "sha256": actual_sha,
            "matches_manifest": ok,
        })

    # Cross-check release/SHA256SUMS.txt
    sums_checks = []
    for raw_line in (REL / "SHA256SUMS.txt").read_text(encoding="utf-8-sig").splitlines():
        line = raw_line.strip()
        if not line:
            continue
        expected, rpath = line.split()
        actual = sha256_file(REL / rpath)
        ok = actual == expected.lower()
        if not ok:
            all_ok = False
        sums_checks.append({"path": f"release/{rpath}", "expected": expected.lower(), "actual": actual, "match": ok})

    # Verify binaries unchanged vs pre-remediation baseline
    base = json.loads((RAW / "baseline_before.json").read_text(encoding="utf-8"))
    bin_unchanged = []
    for rpath, meta in base["release_binaries_before"].items():
        actual = sha256_file(REPO / rpath)
        ok = actual == meta["sha256"]
        if not ok:
            all_ok = False
        bin_unchanged.append({"path": rpath, "before": meta["sha256"], "after": actual, "unchanged": ok})

    out_json = {
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "manifest_all_ok": all_ok,
        "manifest_checks": checks,
        "sha256sums_checks": sums_checks,
        "binaries_unchanged_checks": bin_unchanged,
        "missing_from_manifest": missing_from_manifest,
    }
    (pathlib.Path(__file__).resolve().parent / "RELEASE_ARTIFACT_INTEGRITY.json").write_text(
        json.dumps(out_json, indent=2), encoding="utf-8"
    )
    print(f"MANIFEST_ALL_OK={all_ok} ENTRIES={len(checks)} SUMS={len(sums_checks)} BIN_UNCHANGED={all(x['unchanged'] for x in bin_unchanged)}")
    for c in checks:
        print(f"  {c['path']}: {c['size_bytes']} B | ok={c['matches_manifest']}")


if __name__ == "__main__":
    main()
