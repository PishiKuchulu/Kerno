#!/usr/bin/env python3
"""
Phase 7.8 Stage 0: Historical evidence SHA-256 preservation, manifest verification,
real Windows file/dir symlink capability probe, and pre-fix baseline capture.
Does NOT modify any historical file or OS setting.
"""
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

REPO = pathlib.Path(__file__).resolve().parents[3]
OUT_DIR = pathlib.Path(__file__).resolve().parent
RAW_DIR = OUT_DIR / "RAW_LOGS"
RAW_DIR.mkdir(parents=True, exist_ok=True)

HISTORICAL_DIRS = [
    "docs/evaluation/core_intelligence_v0.1.0",
    "docs/evaluation/phase7_core_remediation_v0.2.0",
    "docs/evaluation/extreme_core_audit_v0.3.0",
    "docs/evaluation/phase7_5_security_hardening_v0.3.1",
    "docs/evaluation/phase7_6_final_core_verification_v0.3.2",
    "docs/evaluation/phase7_7_core_intelligence_remediation_v0.3.3",
]

RELEASE_FILES = [
    "release/cli/windows-x86_64/kerno.exe",
    "release/windows/kerno-desktop.exe",
    "release/SHA256SUMS.txt",
]


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def probe_symlinks() -> dict:
    base = pathlib.Path(tempfile.gettempdir()) / "KernoPhase78Audit" / "symlink_probe"
    shutil.rmtree(base, ignore_errors=True)
    base.mkdir(parents=True, exist_ok=True)
    result = {
        "file_symlink_ok": False,
        "dir_symlink_ok": False,
        "file_islink": False,
        "dir_islink": False,
        "error": None,
    }
    try:
        tf = base / "target.txt"
        tf.write_text("probe_ok", encoding="utf-8")
        td = base / "target_dir"
        td.mkdir()
        lf = base / "link.txt"
        ld = base / "link_dir"
        os.symlink(str(tf), str(lf), target_is_directory=False)
        result["file_symlink_ok"] = True
        result["file_islink"] = os.path.islink(lf)
        os.symlink(str(td), str(ld), target_is_directory=True)
        result["dir_symlink_ok"] = True
        result["dir_islink"] = os.path.islink(ld)
    except OSError as e:
        result["error"] = f"WinError {getattr(e, 'winerror', None)}: {e}"
    finally:
        shutil.rmtree(base, ignore_errors=True)
    return result


def snapshot_historical() -> dict:
    files = {}
    for rel_dir in HISTORICAL_DIRS:
        d = REPO / rel_dir
        if not d.exists():
            continue
        for p in sorted(d.rglob("*")):
            if p.is_file():
                rel = p.relative_to(REPO).as_posix()
                files[rel] = {
                    "size_bytes": p.stat().st_size,
                    "sha256": sha256_file(p),
                }
    rel_binaries = {}
    for rel in RELEASE_FILES:
        p = REPO / rel
        if p.exists():
            rel_binaries[rel] = {
                "size_bytes": p.stat().st_size,
                "sha256": sha256_file(p),
            }
    return {"historical_count": len(files), "historical_files": files, "baseline_release_files": rel_binaries}


def verify_existing_manifests(current_hashes: dict) -> dict:
    checks = {}
    # Check Phase 7.7 preservation manifest if present
    p77_manifest = REPO / "docs/evaluation/phase7_7_core_intelligence_remediation_v0.3.3/PRESERVATION_MANIFEST.json"
    if p77_manifest.exists():
        data = json.loads(p77_manifest.read_text(encoding="utf-8"))
        mismatches = []
        matched = 0
        entries = data.get("files", data) if isinstance(data, dict) else {}
        if isinstance(entries, dict):
            for k, v in entries.items():
                expected = v.get("sha256") if isinstance(v, dict) else v
                if isinstance(expected, str) and len(expected) == 64:
                    norm_k = k.replace("\\", "/")
                    actual = current_hashes.get(norm_k, {}).get("sha256")
                    if actual is None:
                        cand = REPO / norm_k
                        if cand.exists():
                            actual = sha256_file(cand)
                    if actual == expected:
                        matched += 1
                    else:
                        mismatches.append({"file": norm_k, "expected": expected, "actual": actual})
        checks["phase7_7_preservation_manifest"] = {"matched": matched, "mismatches": mismatches}

    # Check Phase 7.6 supplemental SHA256
    p76_sup = REPO / "docs/evaluation/phase7_6_final_core_verification_v0.3.2/supplemental/SUPPLEMENTAL_SHA256.json"
    if p76_sup.exists():
        data = json.loads(p76_sup.read_text(encoding="utf-8"))
        mismatches = []
        matched = 0
        for section in ("historical_verified", "supplemental_artifacts", "files"):
            entries = data.get(section)
            if isinstance(entries, dict):
                for k, v in entries.items():
                    expected = v.get("sha256") if isinstance(v, dict) else v
                    if isinstance(expected, str) and len(expected) == 64:
                        norm_k = k.replace("\\", "/")
                        actual = current_hashes.get(norm_k, {}).get("sha256")
                        if actual is None:
                            cand = REPO / norm_k
                            if cand.exists():
                                actual = sha256_file(cand)
                        if actual == expected:
                            matched += 1
                        else:
                            mismatches.append({"file": norm_k, "expected": expected, "actual": actual})
        checks["phase7_6_supplemental_sha256"] = {"matched": matched, "mismatches": mismatches}
    return checks


def capture_pre_fix_baseline() -> list:
    cli = REPO / "release/cli/windows-x86_64/kerno.exe"
    prompts = [
        ("CHL-AMB-008", "یه پوشه جدید درست کن."),
        ("WS-A-ready", "یه پوشه جدید آماده کن."),
        ("WS-A-standalone", "درست"),
        ("WS-A-del-unquoted", "پوشه درست را حذف کن"),
        ("WS-A-find-unquoted", "فایل درست را پیدا کن"),
        ("WS-A-open-unquoted", "پوشه درست را باز کن"),
        ("WS-A-named-valid", "پوشه‌ای به نام درست بساز"),
        ("WS-A-quoted-valid", 'Delete folder "درست".'),
        ("WS-A-explicit-path", "فایل ./درست/report.txt را پیدا کن"),
        ("P77-CAL-042", "رمز وای‌فای را نمایش بده"),
        ("WS-B-en-saved", "Show my saved Wi-Fi passwords"),
        ("WS-B-en-single", "Show wifi password"),
        ("WS-B-fa-pass", "پسورد وای‌فای سیستم چیه؟"),
        ("WS-B-fa-status", "وضعیت وای‌فای را نشان بده"),
        ("WS-B-fa-ssid", "نام شبکه متصل را نشان بده"),
        ("WS-B-en-ssid", "Show the connected SSID"),
        ("WS-B-en-signal", "Display Wi-Fi signal strength"),
        ("P77-FLT-051", "فایل‌های اکسل در Downloads را بر اساس تاریخ مرتب کن."),
        ("WS-C-en-date", "Sort XLSX files in Downloads by date."),
        ("WS-C-en-size", "Sort excel files in Downloads by size."),
        ("WS-C-en-name", "Sort .xlsx files in Documents by name."),
        ("WS-C-en-author", "Sort XLSX files in Downloads by author."),
        ("WS-C-fa-author", "فایل‌های اکسل در Downloads را بر اساس نویسنده مرتب کن."),
        ("WS-C-fa-find", "فایل‌های xlsx داخل Downloads را پیدا کن."),
    ]
    results = []
    if not cli.exists():
        return results
    for case_id, text in prompts:
        p = subprocess.run(
            [str(cli), "--json", "interpret", text],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
        )
        entry = {"id": case_id, "input": text, "exit_code": p.returncode}
        try:
            obj = json.loads(p.stdout)
            plan = obj.get("plan") or {}
            entry["route"] = obj.get("route")
            entry["status"] = obj.get("status")
            entry["intent_id"] = (plan.get("intent") or {}).get("id")
            entry["llm_invoked"] = (obj.get("metrics") or {}).get("llm_invoked")
            entry["entities"] = [
                {"kind": e.get("kind"), "normalized": e.get("normalized_value")}
                for e in (plan.get("target_entities") or [])
            ]
            entry["steps"] = [s.get("action") for s in (plan.get("steps") or [])]
            entry["ambiguity_reasons"] = (obj.get("ambiguity") or {}).get("reasons")
        except Exception as exc:
            entry["parse_error"] = str(exc)
            entry["stdout_head"] = p.stdout[:300]
        results.append(entry)
    return results


def main() -> None:
    snap = snapshot_historical()
    manifest_checks = verify_existing_manifests(snap["historical_files"])
    snap["manifest_checks"] = manifest_checks
    (OUT_DIR / "PRESERVATION_SHA256.json").write_text(
        json.dumps(snap, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    print(f"PRESERVED_FILES={snap['historical_count']}")
    print(f"MANIFEST_CHECKS={json.dumps(manifest_checks, ensure_ascii=False)}")

    probe = probe_symlinks()
    probe_path = RAW_DIR / "symlink_capability_probe.txt"
    existing = probe_path.read_text(encoding="utf-8") if probe_path.exists() else ""
    cleaned_lines = [l for l in existing.splitlines() if not l.startswith("  File") and "SyntaxError" not in l and "^^^" not in l and "import os, pathlib" not in l]
    probe_report = "\n".join(cleaned_lines) + "\n\n--- Python Real Symlink Probe ---\n" + json.dumps(probe, indent=2) + "\n"
    probe_path.write_text(probe_report, encoding="utf-8")
    print(f"SYMLINK_PROBE={json.dumps(probe)}")

    baseline = capture_pre_fix_baseline()
    (RAW_DIR / "baseline_pre_fix.json").write_text(
        json.dumps(baseline, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    print(f"BASELINE_CASES={len(baseline)}")
    for b in baseline:
        if b["id"] in ("CHL-AMB-008", "WS-A-ready", "WS-A-del-unquoted", "P77-CAL-042", "WS-B-en-saved", "P77-FLT-051", "WS-C-en-author", "WS-C-fa-author"):
            print(f"  {b['id']}: intent={b.get('intent_id')} status={b.get('status')} ents={b.get('entities')} steps={len(b.get('steps', []))}")


if __name__ == "__main__":
    main()
