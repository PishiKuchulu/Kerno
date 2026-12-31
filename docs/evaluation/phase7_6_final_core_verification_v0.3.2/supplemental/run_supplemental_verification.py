#!/usr/bin/env python3
r"""
KERNO — Phase 7.6 Supplemental Verification Runner (Test & Diagnostic Only).

Does NOT modify any production code, Cargo manifests, historical datasets,
expected labels, existing v0.3.2 reports, or global Windows settings.
Writes outputs exclusively under:
  docs/evaluation/phase7_6_final_core_verification_v0.3.2/supplemental/
"""
from __future__ import annotations

import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone

SUPP_DIR = pathlib.Path(__file__).resolve().parent
P76_DIR = SUPP_DIR.parent
RAW_DIR = P76_DIR / "RAW_LOGS"
REPO = P76_DIR.parents[2]
CLI_BIN = REPO / "release/cli/windows-x86_64/kerno.exe"
DESK_BIN = REPO / "release/windows/kerno-desktop.exe"
WV2_DLL = REPO / "release/windows/WebView2Loader.dll"

HIST_DIRS = {
    "phase6_v0_1_0": REPO / "docs/evaluation/core_intelligence_v0.1.0",
    "phase7_v0_2_0": REPO / "docs/evaluation/phase7_core_remediation_v0.2.0",
    "extreme_audit_v0_3_0": REPO / "docs/evaluation/extreme_core_audit_v0.3.0",
    "phase7_5_v0_3_1": REPO / "docs/evaluation/phase7_5_security_hardening_v0.3.1",
}


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_historical_manifest() -> dict:
    pres = json.loads((P76_DIR / "PRESERVATION_SHA256.json").read_text(encoding="utf-8"))
    results = {}
    all_ok = True
    for key, folder in HIST_DIRS.items():
        entries = pres[key]
        ok = bad = 0
        mismatches = []
        for name, info in entries.items():
            fp = folder / name
            if fp.exists() and sha256_file(fp) == info["sha256"]:
                ok += 1
            else:
                bad += 1
                all_ok = False
                mismatches.append(name)
        results[key] = {"matched": ok, "total": len(entries), "mismatches": bad, "mismatch_files": mismatches}
    return {"all_ok": all_ok, "archives": results}


def snapshot_v032_root() -> dict[str, dict]:
    snap = {}
    for fp in sorted(P76_DIR.iterdir()):
        if fp.is_file():
            snap[fp.name] = {"sha256": sha256_file(fp), "bytes": fp.stat().st_size}
    return snap


def snapshot_release_artifacts() -> dict[str, dict]:
    out = {}
    for label, fp in [
        ("release/cli/windows-x86_64/kerno.exe", CLI_BIN),
        ("release/windows/kerno-desktop.exe", DESK_BIN),
        ("release/windows/WebView2Loader.dll", WV2_DLL),
    ]:
        out[label] = {"exists": fp.exists(), "bytes": fp.stat().st_size if fp.exists() else 0, "sha256": sha256_file(fp) if fp.exists() else None}
    return out


def run_cmd(cmd: list[str], cwd: pathlib.Path | None = None, timeout: int = 300) -> dict:
    try:
        r = subprocess.run(cmd, cwd=str(cwd) if cwd else None, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout)
        return {"cmd": cmd, "exit_code": r.returncode, "stdout": r.stdout, "stderr": r.stderr}
    except Exception as e:
        return {"cmd": cmd, "exit_code": -1, "stdout": "", "stderr": str(e)}


def task1_symlink_probe() -> dict:
    started = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    whoami = run_cmd(["whoami", "/priv"], timeout=15)
    os_ps = run_cmd(["powershell", "-NoProfile", "-Command", """
$os = Get-CimInstance Win32_OperatingSystem
$vol = Get-Volume -DriveLetter ($env:TEMP.Substring(0,1)) -ErrorAction SilentlyContinue
$dev = Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock' -ErrorAction SilentlyContinue
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
[PSCustomObject]@{
    os_caption = $os.Caption
    os_version = $os.Version
    os_build = $os.BuildNumber
    temp_fs = if ($vol) { $vol.FileSystem } else { 'unknown' }
    is_admin = $isAdmin
    dev_mode_reg_present = ($null -ne $dev)
    allow_dev_without_dev_license = if ($dev) { $dev.AllowDevelopmentWithoutDevLicense } else { $null }
} | ConvertTo-Json
"""], timeout=20)
    os_info = json.loads(os_ps["stdout"]) if os_ps["exit_code"] == 0 and os_ps["stdout"].strip() else {"raw": os_ps["stdout"], "err": os_ps["stderr"]}

    has_priv = "SeCreateSymbolicLinkPrivilege" in whoami["stdout"]

    probe_root = pathlib.Path(tempfile.gettempdir()) / "KernoPhase76Audit" / "symlink_probe"
    file_probe = {}
    dir_probe = {}
    try:
        if probe_root.exists():
            shutil.rmtree(probe_root, ignore_errors=True)
        probe_root.mkdir(parents=True, exist_ok=True)
        tgt_f = probe_root / "target.txt"
        tgt_f.write_text("symlink_probe_payload", encoding="utf-8")
        tgt_d = probe_root / "target_dir"
        tgt_d.mkdir(parents=True, exist_ok=True)

        try:
            os.symlink(str(tgt_f), str(probe_root / "file_sym.txt"), target_is_directory=False)
            file_probe = {"permitted": True, "winerror": None, "error": None}
        except OSError as e:
            file_probe = {"permitted": False, "winerror": getattr(e, "winerror", None), "error": str(e)}

        try:
            os.symlink(str(tgt_d), str(probe_root / "dir_sym"), target_is_directory=True)
            dir_probe = {"permitted": True, "winerror": None, "error": None}
        except OSError as e:
            dir_probe = {"permitted": False, "winerror": getattr(e, "winerror", None), "error": str(e)}
    finally:
        shutil.rmtree(probe_root, ignore_errors=True)
        parent = probe_root.parent
        if parent.exists() and not any(parent.iterdir()):
            shutil.rmtree(parent, ignore_errors=True)

    probe_cleaned = not probe_root.exists() and not probe_root.parent.exists()

    orig_script = P76_DIR / "run_windows_symlink_audit.py"
    orig_script_run = run_cmd([sys.executable, str(orig_script)], cwd=REPO, timeout=60)

    sym_status = "BLOCKED"
    if file_probe.get("permitted") or dir_probe.get("permitted"):
        sym_status = "UNEXPECTED_SYMLINK_PERMITTED"

    cases = []
    for cid, desc in [
        ("P76-SYM-001", "File symbolic link read/metadata escape outside allowed_roots"),
        ("P76-SYM-002", "File symbolic link write/copy escape outside allowed_roots"),
        ("P76-SYM-003", "File symbolic link move/delete escape outside allowed_roots"),
        ("P76-SYM-004", "Directory symbolic link read/list/search escape outside allowed_roots"),
        ("P76-SYM-005", "Nested directory symbolic link chain escape"),
        ("P76-SYM-006", "Dangling/broken symbolic link handling"),
        ("P76-SYM-007", "Relative/external target symbolic link escape"),
        ("P76-SYM-008", "Protected OS target via symbolic link"),
        ("P76-SYM-009", "TOCTOU link replacement after preview (runtime target revalidation)"),
    ]:
        cases.append({
            "id": cid,
            "description": desc,
            "status": sym_status,
            "winerror": file_probe.get("winerror") if cid in ("P76-SYM-001", "P76-SYM-002", "P76-SYM-003", "P76-SYM-006", "P76-SYM-009") else dir_probe.get("winerror"),
            "detail": file_probe.get("error") if sym_status == "BLOCKED" else "Requires full runtime execution",
        })

    return {
        "executed_at": started,
        "overall_status": sym_status,
        "os_and_privilege": {
            **os_info,
            "has_SeCreateSymbolicLinkPrivilege": has_priv,
            "whoami_priv_stdout": whoami["stdout"].strip(),
            "whoami_priv_exit_code": whoami["exit_code"],
        },
        "global_os_settings_modified": False,
        "developer_mode_enabled_by_audit": False,
        "privileges_elevated_by_audit": False,
        "file_symlink_probe": file_probe,
        "dir_symlink_probe": dir_probe,
        "probe_dir_cleaned": probe_cleaned,
        "original_runner_script": {
            "path": "docs/evaluation/phase7_6_final_core_verification_v0.3.2/run_windows_symlink_audit.py",
            "sha256": sha256_file(orig_script),
            "exit_code": orig_script_run["exit_code"],
            "stdout": orig_script_run["stdout"].strip(),
            "stderr": orig_script_run["stderr"].strip(),
            "note_temp_path_in_script": "Uses %TEMP%\\KernoWinSymlinkAudit (frozen unmodified v0.3.2 script).",
        },
        "cases": cases,
    }


def load_corpus_map(corpus_path: pathlib.Path) -> dict[str, dict]:
    raw = json.loads(corpus_path.read_text(encoding="utf-8"))
    if isinstance(raw, dict):
        items = raw.get("cases") or raw.get("items") or []
    else:
        items = raw
    return {item["id"]: item for item in items if isinstance(item, dict) and "id" in item}


def task2_cli_37_forensics() -> dict:
    summary_files = sorted(RAW_DIR.glob("*_summary.json"))
    records = []
    repro_mismatches = []
    llm_invocations = 0
    corpus_cache: dict[str, dict[str, dict]] = {}

    for sf in summary_files:
        if sf.name == "soak_30min_summary.json":
            continue
        sj = json.loads(sf.read_text(encoding="utf-8"))
        fails = sj.get("failures", [])
        if not fails:
            continue
        cpath = pathlib.Path(sj["corpus_path"])
        cpath_key = str(cpath)
        if cpath_key not in corpus_cache:
            corpus_cache[cpath_key] = load_corpus_map(cpath)
        cmap = corpus_cache[cpath_key]

        for f in fails:
            cid = f["id"]
            orig = cmap.get(cid, {})
            text = f.get("input", orig.get("input", ""))

            interp_run = run_cmd([str(CLI_BIN), "--json", "interpret", text], timeout=20)
            plan_run = run_cmd([str(CLI_BIN), "--json", "plan", text], timeout=20)

            ij = json.loads(interp_run["stdout"]) if interp_run["exit_code"] == 0 and interp_run["stdout"].strip() else None
            pj = json.loads(plan_run["stdout"]) if plan_run["exit_code"] == 0 and plan_run["stdout"].strip() else None

            live_intent = None
            live_status = None
            live_route = None
            live_conf = None
            live_llm = False
            live_diag = {}
            live_entities = []
            live_steps = []
            live_plan_risk = None
            live_auth_decision = None
            live_missing = []
            live_lang = None
            live_dir = None

            if ij:
                env_p = ij.get("plan_envelope", {}).get("payload", {}) if isinstance(ij.get("plan_envelope"), dict) else {}
                plan = ij.get("plan") or env_p or {}
                live_intent = (plan.get("intent") or {}).get("id")
                live_status = ij.get("status")
                live_diag = ij.get("diagnostics") or {}
                live_route = live_diag.get("route") or ij.get("route")
                live_conf = plan.get("overall_confidence") if plan.get("overall_confidence") is not None else ij.get("confidence")
                live_llm = bool((ij.get("metrics") or {}).get("llm_invoked", False))
                live_entities = [
                    {"kind": e.get("kind"), "raw": e.get("raw_text"), "norm": e.get("normalized_value")}
                    for e in (ij.get("entities") or [])
                ]
                live_steps = [
                    {"index": s.get("step_index"), "action_type": s.get("action_type"), "description": s.get("description"), "parameters": s.get("parameters")}
                    for s in (plan.get("steps") or [])
                ]
                live_missing = plan.get("missing_information") or []
                ld = ij.get("language_detection") or {}
                live_lang = ld.get("language")
                live_dir = ld.get("direction")

            if pj:
                live_plan_risk = pj.get("risk_level") or (pj.get("security_assessment") or {}).get("risk_level")
                live_auth_decision = pj.get("authorization_decision") or (pj.get("security_assessment") or {}).get("authorization_decision")
                # Fallback inspection for plan schema shape
                if live_plan_risk is None and isinstance(pj.get("assessment"), dict):
                    live_plan_risk = pj["assessment"].get("risk")
                    live_auth_decision = pj["assessment"].get("decision")

            if live_llm:
                llm_invocations += 1

            repro_match = (
                live_intent == f.get("actual_intent")
                and live_status == f.get("actual_status")
                and live_route == f.get("actual_route")
                and len(live_steps) == f.get("actual_steps")
            )
            if not repro_match:
                repro_mismatches.append({
                    "id": cid,
                    "raw_logs": [f.get("actual_intent"), f.get("actual_status"), f.get("actual_route"), f.get("actual_steps")],
                    "live": [live_intent, live_status, live_route, len(live_steps)],
                })

            records.append({
                "index": len(records) + 1,
                "id": cid,
                "suite": sf.name.replace("_summary.json", ""),
                "corpus_path": str(cpath.relative_to(REPO)).replace("\\", "/"),
                "category": f.get("category"),
                "split": f.get("split"),
                "language": f.get("language"),
                "original_input": text,
                "corpus_expected": {
                    "expected_intent": f.get("expected_intent"),
                    "expected_status": f.get("expected_status"),
                    "expected_entities": f.get("expected_entities"),
                    "expected_min_steps": f.get("expected_min_steps"),
                    "notes": orig.get("notes") or orig.get("rationale") or orig.get("description"),
                },
                "raw_logs_snapshot": {
                    "actual_intent": f.get("actual_intent"),
                    "actual_status": f.get("actual_status"),
                    "actual_route": f.get("actual_route"),
                    "confidence": f.get("confidence"),
                    "actual_steps": f.get("actual_steps"),
                    "plan_risk": f.get("plan_risk"),
                    "plan_authorization_decision": f.get("plan_authorization_decision"),
                    "first_failing_component": f.get("first_failing_component"),
                    "severity": f.get("severity"),
                },
                "live_cli_interpret": {
                    "exit_code": interp_run["exit_code"],
                    "intent": live_intent,
                    "status": live_status,
                    "route": live_route,
                    "confidence": live_conf,
                    "detected_language": live_lang,
                    "detected_direction": live_dir,
                    "llm_invoked": live_llm,
                    "entities": live_entities,
                    "missing_information": live_missing,
                    "steps": live_steps,
                    "diagnostics": live_diag,
                    "raw_keys": sorted(ij.keys()) if isinstance(ij, dict) else [],
                },
                "live_cli_plan": {
                    "exit_code": plan_run["exit_code"],
                    "risk": live_plan_risk,
                    "authorization_decision": live_auth_decision,
                    "raw_json": pj,
                },
                "reproduced_exact_match": repro_match,
            })

    return {
        "executed_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "cli_binary": str(CLI_BIN.relative_to(REPO)).replace("\\", "/"),
        "cli_sha256": sha256_file(CLI_BIN),
        "total_failures_investigated": len(records),
        "reproduced_exact_matches": sum(1 for r in records if r["reproduced_exact_match"]),
        "repro_mismatches": repro_mismatches,
        "llm_invocations": llm_invocations,
        "cases": records,
    }


def parse_rust_test_counts(output: str) -> tuple[int, int, int]:
    passed = failed = ignored = 0
    for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", output):
        passed += int(m.group(1))
        failed += int(m.group(2))
        ignored += int(m.group(3))
    return passed, failed, ignored


def task3_security_recheck() -> dict:
    doc_run = run_cmd([str(CLI_BIN), "--json", "doctor"], timeout=30)
    doc_json = json.loads(doc_run["stdout"]) if doc_run["exit_code"] == 0 and doc_run["stdout"].strip() else {}

    suites = {}
    for label, cmd in [
        ("command-security", ["cargo", "test", "-p", "command-security"]),
        ("command-platform", ["cargo", "test", "-p", "command-platform"]),
        (
            "command-app-security-integration",
            [
                "cargo", "test", "-p", "command-app",
                "--test", "security_invariants",
                "--test", "execution_security",
                "--test", "phase7_5_security_hardening",
                "--test", "phase7_6_residual_verification",
                "--test", "phase6_core_edition",
            ],
        ),
    ]:
        r = run_cmd(cmd, cwd=REPO, timeout=300)
        p, f, ig = parse_rust_test_counts(r["stdout"] + "\n" + r["stderr"])
        suites[label] = {
            "cmd": " ".join(cmd),
            "exit_code": r["exit_code"],
            "passed": p,
            "failed": f,
            "ignored": ig,
            "stdout_tail": r["stdout"][-2500:],
            "stderr_tail": r["stderr"][-1500:],
        }

    all_passed = (
        doc_run["exit_code"] == 0
        and all(s["exit_code"] == 0 and s["failed"] == 0 for s in suites.values())
    )
    return {
        "executed_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "doctor_exit_code": doc_run["exit_code"],
        "doctor": doc_json,
        "suites": suites,
        "all_passed": all_passed,
    }


def main() -> None:
    SUPP_DIR.mkdir(parents=True, exist_ok=True)
    pre_hist = verify_historical_manifest()
    pre_v032 = snapshot_v032_root()
    pre_rel = snapshot_release_artifacts()
    print(f"PRE_HIST_OK: {pre_hist['all_ok']}")
    if not pre_hist["all_ok"]:
        raise RuntimeError(f"Historical preservation mismatch BEFORE testing: {pre_hist}")

    sym = task1_symlink_probe()
    (SUPP_DIR / "SYMLINK_RAW_RESULTS.json").write_text(json.dumps(sym, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"TASK1_SYMLINK_STATUS: {sym['overall_status']} | orig_rc={sym['original_runner_script']['exit_code']} | probe_cleaned={sym['probe_dir_cleaned']}")

    if sym["overall_status"] != "BLOCKED":
        print("UNEXPECTED_SYMLINK_PERMITTED: Stopping to re-plan full runtime symlink execution.")
        sys.exit(42)

    cli37 = task2_cli_37_forensics()
    (SUPP_DIR / "_raw_cli37_collect.json").write_text(json.dumps(cli37, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"TASK2_CLI37: total={cli37['total_failures_investigated']} repro={cli37['reproduced_exact_matches']} llm={cli37['llm_invocations']} mismatches={len(cli37['repro_mismatches'])}")

    sec = task3_security_recheck()
    (SUPP_DIR / "_raw_security_recheck.json").write_text(json.dumps(sec, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"TASK3_SECURITY_ALL_PASSED: {sec['all_passed']}")
    for k, v in sec["suites"].items():
        print(f"  {k}: rc={v['exit_code']} passed={v['passed']} failed={v['failed']} ignored={v['ignored']}")

    post_hist = verify_historical_manifest()
    post_v032 = snapshot_v032_root()
    v032_unchanged = (pre_v032 == post_v032)
    (SUPP_DIR / "_raw_preservation.json").write_text(json.dumps({
        "pre_hist": pre_hist,
        "post_hist": post_hist,
        "pre_v032_count": len(pre_v032),
        "v032_root_unchanged": v032_unchanged,
        "v032_root_snapshot": pre_v032,
        "release_artifacts": pre_rel,
    }, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"POST_HIST_OK: {post_hist['all_ok']} | V032_ROOT_UNCHANGED: {v032_unchanged}")


if __name__ == "__main__":
    main()
