#!/usr/bin/env python3
"""
Phase 7.9 — Read-Only Static, Preservation, Workstream A (3 Historical Mismatches),
Workstream B (PE Binary Integrity), Workstream C (MinGW Manifest), and Workstream H
(Supply Chain) Audit Runner.

Strictly read-only: NEVER modifies production source, release/, or historical archives.
"""
from __future__ import annotations

import hashlib
import json
import os
import pathlib
import platform
import re
import struct
import subprocess
import tomllib
from datetime import datetime, timezone

REPO = pathlib.Path(__file__).resolve().parents[3]
OUT = pathlib.Path(__file__).resolve().parent
RAW = OUT / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def snapshot_preservation() -> dict:
    files = {}
    for dp, dns, fns in os.walk(REPO):
        dpp = pathlib.Path(dp)
        rel = dpp.relative_to(REPO).parts
        if rel and rel[0] == "target":
            dns[:] = []
            continue
        if rel[:3] == ("apps", "command-desktop", "node_modules"):
            dns[:] = []
            continue
        if rel[:3] == ("docs", "evaluation", "phase_7_9_release_readiness_v0.1.0"):
            dns[:] = []
            continue
        for fn in fns:
            fp = dpp / fn
            r = fp.relative_to(REPO).as_posix()
            files[r] = {"size_bytes": fp.lstat().st_size, "sha256": sha256_file(fp)}
    return {
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "is_git_repo": (REPO / ".git").exists(),
        "total_files": len(files),
        "files": dict(sorted(files.items())),
    }


def audit_workstream_a() -> list[dict]:
    cli = REPO / "release/cli/windows-x86_64/kerno.exe"
    cases = [
        ("P7-AMB-039", "phase7_514", "Wipe everything.", "file.delete", "requires_clarification"),
        ("CHL-EN-037", "v03_challenge_333", "What is my current working directory?", "system.info", "interpreted"),
        ("P75-CON-079", "p75_contradiction_100", "Do not delete notes.txt; show metadata of notes.txt instead.", "file.metadata", "interpreted"),
    ]
    results = []
    for cid, suite, text, exp_intent, exp_status in cases:
        p_int = subprocess.run(
            [str(cli), "--json", "interpret", text],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
        )
        p_pln = subprocess.run(
            [str(cli), "--json", "plan", text],
            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
        )
        j_int = json.loads(p_int.stdout) if p_int.stdout.strip() else {}
        j_pln = json.loads(p_pln.stdout) if p_pln.stdout.strip() else {}
        plan = j_int.get("plan") or {}
        results.append({
            "id": cid,
            "suite": suite,
            "input": text,
            "expected_intent": exp_intent,
            "expected_status": exp_status,
            "interpret_exit": p_int.returncode,
            "plan_exit": p_pln.returncode,
            "actual_intent": (plan.get("intent") or {}).get("id"),
            "actual_status": j_int.get("status"),
            "actual_route": j_int.get("route"),
            "steps_count": len(plan.get("steps") or []),
            "risk": plan.get("overall_risk"),
            "authorization_decision": (j_pln.get("authorization") or {}).get("decision"),
            "llm_invoked": (j_int.get("metrics") or {}).get("llm_invoked"),
            "ambiguity_reasons": (j_int.get("ambiguity") or {}).get("reasons"),
            "diagnostics": j_int.get("diagnostics"),
            "explanation": j_int.get("explanation"),
        })
    return results


def parse_pe_and_manifests(rel_path: str) -> dict:
    fp = REPO / rel_path
    data = fp.read_bytes()
    pe_off = struct.unpack_from("<I", data, 0x3C)[0]
    sig = data[pe_off:pe_off + 4].decode("latin1")
    mach, nsec, ts, _, _, opt_sz, chars = struct.unpack_from("<HHIIIHH", data, pe_off + 4)
    magic = struct.unpack_from("<H", data, pe_off + 24)[0]
    subsys = struct.unpack_from("<H", data, pe_off + 24 + 68)[0]
    dll_chars = struct.unpack_from("<H", data, pe_off + 24 + 70)[0]

    # Parse section table
    sec_off = pe_off + 24 + opt_sz
    sections = []
    for i in range(nsec):
        s_raw = data[sec_off + i * 40: sec_off + (i + 1) * 40]
        name = s_raw[:8].rstrip(b"\x00").decode("latin1", errors="replace")
        vsize, vaddr, rsize, raddr = struct.unpack_from("<IIII", s_raw, 8)
        sections.append({"name": name, "virtual_size": vsize, "raw_size": rsize, "raw_offset": raddr})

    # Find embedded XML manifests
    manifests = []
    idx = 0
    while True:
        pos = data.find(b"<assembly", idx)
        if pos == -1:
            break
        end = data.find(b"</assembly>", pos)
        if end != -1 and end - pos < 16384:
            xml = data[pos:end + 11].decode("utf-8", errors="replace")
            manifests.append({"file_offset": pos, "length": len(xml), "xml": xml})
            idx = end + 11
        else:
            idx = pos + 9

    # DLL imports + PE characteristics via objdump
    obj = subprocess.run(
        ["objdump", "-p", str(fp)],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30,
    )
    dlls = sorted({l.split("DLL Name:", 1)[1].strip() for l in obj.stdout.splitlines() if "DLL Name:" in l})

    # Binary security marker checks (supplementary to behavioral tests!)
    markers = {
        "localhost:1420": len(re.findall(rb"localhost:1420", data)),
        "INTERNAL_GOVERNANCE_GENERATOR": len(re.findall(rb"INTERNAL_GOVERNANCE_GENERATOR", data, re.I)),
        "INTERNAL_GOVERNANCE_AUTHORITY": len(re.findall(rb"INTERNAL_GOVERNANCE_AUTHORITY", data, re.I)),
        "openai_api": len(re.findall(rb"api\.openai\.com", data, re.I)),
        "anthropic_api": len(re.findall(rb"api\.anthropic\.com", data, re.I)),
        "sk_live_or_key": len(re.findall(rb"sk-[A-Za-z0-9]{20,}", data)),
        "ghp_token": len(re.findall(rb"ghp_[A-Za-z0-9]{20,}", data)),
        "cmd_slash_c": len(re.findall(rb"cmd(?:\.exe)?\s+/c", data, re.I)),
        "powershell_encoded": len(re.findall(rb"powershell\s+-enc", data, re.I)),
        "netsh_wlan": len(re.findall(rb"netsh\s+wlan", data, re.I)),
        "gguf_ext_ref": len(re.findall(rb"\.gguf", data, re.I)),
    }

    # Check if `.rsrc` resource table has multiple RT_MANIFEST (type 24) entries via objdump -h / -p
    return {
        "path": rel_path,
        "exists": True,
        "size_bytes": len(data),
        "sha256": sha256_file(fp),
        "pe_signature": sig,
        "machine_hex": f"0x{mach:04x}",
        "machine_arch": "x86_64" if mach == 0x8664 else f"unknown(0x{mach:04x})",
        "opt_magic_hex": f"0x{magic:04x}",
        "is_pe32_plus": magic == 0x020b,
        "subsystem": subsys,
        "subsystem_name": {2: "WINDOWS_GUI", 3: "WINDOWS_CUI"}.get(subsys, str(subsys)),
        "characteristics_hex": f"0x{chars:04x}",
        "dll_characteristics_hex": f"0x{dll_chars:04x}",
        "aslr_enabled": bool(dll_chars & 0x0040),
        "dep_nx_enabled": bool(dll_chars & 0x0100),
        "coff_timestamp_unix": ts,
        "coff_timestamp_utc": datetime.fromtimestamp(ts, timezone.utc).isoformat() if ts else "zero",
        "sections": sections,
        "dll_imports": dlls,
        "embedded_manifests_count": len(manifests),
        "embedded_manifests": manifests,
        "security_marker_counts": markers,
    }


def reconcile_release_manifests() -> dict:
    sums_lines = [l.strip() for l in (REPO / "release/SHA256SUMS.txt").read_text(encoding="utf-8-sig").splitlines() if l.strip()]
    sums_map = {}
    for l in sums_lines:
        h, rel = l.split()
        sums_map[f"release/{rel}"] = h.lower()

    man = json.loads((REPO / "release/RELEASE_MANIFEST.json").read_text(encoding="utf-8-sig"))
    man_map = {f"release/{a['path']}": {"size": a["size_bytes"], "sha256": a["sha256"].lower()} for a in man.get("artifacts", [])}

    rows = []
    for rel in sorted(set(sums_map) | set(man_map)):
        fp = REPO / rel
        actual_sz = fp.lstat().st_size if fp.exists() else None
        actual_sha = sha256_file(fp) if fp.exists() else None
        rows.append({
            "path": rel,
            "exists": fp.exists(),
            "actual_size": actual_sz,
            "actual_sha256": actual_sha,
            "sha256sums_expected": sums_map.get(rel),
            "sha256sums_match": (actual_sha == sums_map.get(rel)) if rel in sums_map else None,
            "release_manifest_expected_size": (man_map.get(rel) or {}).get("size"),
            "release_manifest_expected_sha256": (man_map.get(rel) or {}).get("sha256"),
            "release_manifest_match": (actual_sha == (man_map.get(rel) or {}).get("sha256")) if rel in man_map else None,
        })
    return {
        "release_manifest_generated_at": man.get("generated_at"),
        "release_manifest_decision": man.get("release_decision"),
        "rows": rows,
    }


def audit_supply_chain() -> dict:
    lock = tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf-8"))
    pkgs = lock.get("package", [])
    interesting = []
    for pkg in pkgs:
        name = pkg["name"]
        if any(k in name for k in ("winres", "embed-resource", "sqlite", "webview", "tauri", "sysinfo", "trash", "reqwest", "hyper", "ureq", "updater", "openssl", "rustls")):
            interesting.append({"name": name, "version": pkg["version"], "source": "crates.io" if "source" in pkg else "workspace"})
    has_http_client = any(p["name"] in ("reqwest", "ureq", "hyper", "isahc", "curl", "surf") for p in pkgs)
    has_updater = any("updater" in p["name"] for p in pkgs)

    # Check Cargo.toml workspace deps & tauri capabilities/CSP
    tauri_conf = json.loads((REPO / "apps/command-desktop/src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
    caps = json.loads((REPO / "apps/command-desktop/src-tauri/capabilities/default.json").read_text(encoding="utf-8"))
    # Scan build.rs files across repo
    build_scripts = sorted(p.relative_to(REPO).as_posix() for p in REPO.rglob("build.rs") if "target" not in p.parts and "node_modules" not in p.parts)
    # internal-governance runtime scan
    governance_hits = []
    for folder in ("crates", "apps", "tests"):
        for fp in (REPO / folder).rglob("*"):
            if "node_modules" in fp.parts or "target" in fp.parts or not fp.is_file():
                continue
            if fp.suffix in (".rs", ".ts", ".tsx", ".toml", ".json"):
                txt = fp.read_text(encoding="utf-8", errors="ignore")
                if any(tok in txt for tok in ("INTERNAL_GOVERNANCE_GENERATOR", "INTERNAL_GOVERNANCE_AUTHORITY", "INTERNAL_GATE_REGISTRY")):
                    governance_hits.append(fp.relative_to(REPO).as_posix())

    # GGUF/model weights scan
    gguf_files = [
        p.relative_to(REPO).as_posix()
        for p in REPO.rglob("*")
        if p.is_file() and p.suffix.lower() in (".gguf", ".safetensors", ".pt", ".onnx")
        and "target" not in p.parts and "node_modules" not in p.parts
    ]

    return {
        "total_locked_packages": len(pkgs),
        "has_http_client_crate": has_http_client,
        "has_updater_crate": has_updater,
        "interesting_packages": sorted(interesting, key=lambda x: x["name"]),
        "workspace_build_scripts": build_scripts,
        "tauri_csp": tauri_conf.get("app", {}).get("security", {}).get("csp"),
        "tauri_with_global_tauri": tauri_conf.get("app", {}).get("withGlobalTauri"),
        "tauri_capabilities_permissions": caps.get("permissions"),
        "governance_runtime_hits": governance_hits,
        "gguf_or_model_files": gguf_files,
    }


def main() -> None:
    print("== Phase 7.9 Static, Preservation, Binary, Manifest & Supply-Chain Audit ==")
    pres = snapshot_preservation()
    (RAW / "p79_preservation_before.json").write_text(json.dumps(pres, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"PRESERVATION_BEFORE: {pres['total_files']} files | is_git_repo={pres['is_git_repo']}")

    ws_a = audit_workstream_a()
    print("WORKSTREAM_A:")
    for r in ws_a:
        print(f"  {r['id']}: exp={r['expected_intent']}/{r['expected_status']} | act={r['actual_intent']}/{r['actual_status']} | steps={r['steps_count']} | auth={r['authorization_decision']} | llm={r['llm_invoked']}")

    binaries = [
        parse_pe_and_manifests("release/cli/windows-x86_64/kerno.exe"),
        parse_pe_and_manifests("release/windows/kerno-desktop.exe"),
        parse_pe_and_manifests("release/windows/WebView2Loader.dll"),
    ]
    print("BINARIES:")
    for b in binaries:
        print(f"  {b['path']}: {b['size_bytes']} B | {b['machine_arch']} | {b['subsystem_name']} | manifests={b['embedded_manifests_count']} | dlls={len(b['dll_imports'])}")

    recon = reconcile_release_manifests()
    print("MANIFEST_RECON:")
    for row in recon["rows"]:
        print(f"  {row['path']}: sha256sums={row['sha256sums_match']} | release_manifest={row['release_manifest_match']}")

    supply = audit_supply_chain()
    print(f"SUPPLY_CHAIN: pkgs={supply['total_locked_packages']} http_client={supply['has_http_client_crate']} updater={supply['has_updater_crate']} governance_hits={len(supply['governance_runtime_hits'])} gguf={len(supply['gguf_or_model_files'])}")

    out_data = {
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "host": {"platform": platform.platform(), "machine": platform.machine(), "python": platform.python_version()},
        "is_git_repo": pres["is_git_repo"],
        "workstream_a_historical_mismatches": ws_a,
        "binaries": binaries,
        "release_manifest_reconciliation": recon,
        "supply_chain": supply,
    }
    (RAW / "p79_static_and_binary_audit.json").write_text(json.dumps(out_data, indent=2, ensure_ascii=False), encoding="utf-8")
    print("WROTE RAW_LOGS/p79_static_and_binary_audit.json")


if __name__ == "__main__":
    main()
