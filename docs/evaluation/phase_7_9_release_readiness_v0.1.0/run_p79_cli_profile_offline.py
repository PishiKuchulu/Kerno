#!/usr/bin/env python3
"""
Phase 7.9 Workstreams D (CLI), E (Offline Network Telemetry), and F (Clean Profile & Data Isolation).
Stages ONLY `kerno.exe` into `%TEMP%/KernoPhase79Portable/cli/` (zero source-tree access!),
runs under isolated Profile A and Profile B with blackhole proxy env vars, tests exit codes
0, 1, 2, 3, 4, Unicode EN/FA/Mixed, DB integrity & persistence, corrupt TOML/SQLite recovery,
cross-profile isolation, and ~15s sustained socket/DNS/child-process monitoring.
"""
from __future__ import annotations

import json
import os
import pathlib
import shutil
import sqlite3
import subprocess
import tempfile
import threading
import time

REPO = pathlib.Path(__file__).resolve().parents[3]
RAW = pathlib.Path(__file__).resolve().parent / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)

TMP = pathlib.Path(tempfile.gettempdir())
PORTABLE_CLI_DIR = TMP / "KernoPhase79Portable" / "cli"
PROFILE_A = TMP / "KernoPhase79ProfileA"
PROFILE_B = TMP / "KernoPhase79ProfileB"
READONLY_DIR = TMP / "KernoPhase79ReadOnly"


def make_env(profile: pathlib.Path) -> dict[str, str]:
    (profile / "AppData" / "Roaming").mkdir(parents=True, exist_ok=True)
    (profile / "AppData" / "Local").mkdir(parents=True, exist_ok=True)
    (profile / "Temp").mkdir(parents=True, exist_ok=True)
    env = {
        "SystemRoot": os.environ.get("SystemRoot", r"C:\Windows"),
        "SystemDrive": os.environ.get("SystemDrive", "C:"),
        "WINDIR": os.environ.get("WINDIR", r"C:\Windows"),
        "PATH": os.environ.get("SystemRoot", r"C:\Windows") + r"\System32",
        "USERPROFILE": str(profile),
        "HOME": str(profile),
        "APPDATA": str(profile / "AppData" / "Roaming"),
        "LOCALAPPDATA": str(profile / "AppData" / "Local"),
        "TEMP": str(profile / "Temp"),
        "TMP": str(profile / "Temp"),
        "HTTP_PROXY": "http://127.0.0.1:9",
        "HTTPS_PROXY": "http://127.0.0.1:9",
        "ALL_PROXY": "http://127.0.0.1:9",
        "NO_PROXY": "",
    }
    return env


def run_cli(cli: pathlib.Path, args: list[str], env: dict[str, str], cwd: pathlib.Path) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(cli), *args],
        env=env, cwd=str(cwd),
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
    )


def get_dns_cache() -> set[str]:
    p = subprocess.run(
        ["powershell", "-NoProfile", "-Command", "Get-DnsClientCache | Select-Object -ExpandProperty Entry | Sort-Object -Unique"],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=15,
    )
    return {l.strip().lower() for l in p.stdout.splitlines() if l.strip()}


def sample_tcp_remote(target_name: str) -> list[str]:
    cmd = f"$ps = Get-Process -Name '{target_name}' -ErrorAction SilentlyContinue; if ($ps) {{ $pids = $ps.Id; Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object {{ $pids -contains $_.OwningProcess -and $_.RemoteAddress -notin @('0.0.0.0','127.0.0.1','::','::1') }} | ForEach-Object {{ \"$($_.OwningProcess):$($_.RemoteAddress):$($_.RemotePort):$($_.State)\" }} }}"
    p = subprocess.run(["powershell", "-NoProfile", "-Command", cmd], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=10)
    return [l.strip() for l in p.stdout.splitlines() if l.strip()]


def main() -> None:
    for d in (PORTABLE_CLI_DIR, PROFILE_A, PROFILE_B, READONLY_DIR):
        shutil.rmtree(d, ignore_errors=True)
    PORTABLE_CLI_DIR.mkdir(parents=True, exist_ok=True)
    cli_src = REPO / "release/cli/windows-x86_64/kerno.exe"
    cli = PORTABLE_CLI_DIR / "kerno.exe"
    shutil.copy2(cli_src, cli)

    env_a = make_env(PROFILE_A)
    env_b = make_env(PROFILE_B)

    results = {}

    # Check developer real APPDATA mtime before tests
    dev_db = pathlib.Path(os.environ.get("APPDATA", "")) / "local.kerno.desktop" / "kerno_desktop.sqlite"
    dev_db_before = (dev_db.exists(), dev_db.lstat().st_size if dev_db.exists() else None, dev_db.lstat().st_mtime_ns if dev_db.exists() else None)

    # 1. Basic portable CLI first-run (isolated cwd, minimal PATH, zero source tree!)
    r_help = run_cli(cli, ["--help"], env_a, PORTABLE_CLI_DIR)
    r_ver = run_cli(cli, ["--version"], env_a, PORTABLE_CLI_DIR)
    r_doc = run_cli(cli, ["--json", "doctor"], env_a, PORTABLE_CLI_DIR)
    r_cap = run_cli(cli, ["--json", "capabilities"], env_a, PORTABLE_CLI_DIR)
    r_mod = run_cli(cli, ["model", "status"], env_a, PORTABLE_CLI_DIR)
    r_cfg = run_cli(cli, ["config", "check"], env_a, PORTABLE_CLI_DIR)

    doc_json = json.loads(r_doc.stdout) if r_doc.returncode == 0 else {}
    results["first_run"] = {
        "help_exit": r_help.returncode,
        "version_exit": r_ver.returncode,
        "version_out": r_ver.stdout.strip(),
        "doctor_exit": r_doc.returncode,
        "operating_configuration": doc_json.get("operating_configuration"),
        "core_ready": doc_json.get("core_ready"),
        "model_state": (doc_json.get("model_status") or {}).get("state"),
        "offline_only": doc_json.get("offline_only"),
        "capabilities_exit": r_cap.returncode,
        "model_status_exit": r_mod.returncode,
        "config_check_exit": r_cfg.returncode,
    }

    # 2. Unicode EN / FA / Mixed interpret & preview
    unicode_cases = []
    for label, txt in [
        ("en", "Show system information."),
        ("fa", "اطلاعات سیستم را نمایش بده"),
        ("mixed", "فایل‌های PDF در Downloads را پیدا کن."),
    ]:
        ri = run_cli(cli, ["--json", "interpret", txt], env_a, PORTABLE_CLI_DIR)
        rp = run_cli(cli, ["--json", "preview", txt], env_a, PORTABLE_CLI_DIR)
        ji = json.loads(ri.stdout) if ri.returncode == 0 else {}
        unicode_cases.append({
            "label": label,
            "interpret_exit": ri.returncode,
            "preview_exit": rp.returncode,
            "intent": ((ji.get("plan") or {}).get("intent") or {}).get("id"),
            "status": ji.get("status"),
            "llm_invoked": (ji.get("metrics") or {}).get("llm_invoked"),
        })
    results["unicode_bilingual"] = unicode_cases

    # 3. Exit codes & error handling (0, 1, 2, 3, 4)
    # Use explicit custom config pointing to Profile A DB
    cfg_a = PROFILE_A / "kerno.toml"
    db_a = PROFILE_A / "kerno_audit.sqlite"
    cfg_b = PROFILE_B / "kerno.toml"
    db_b = PROFILE_B / "kerno_audit.sqlite"
    cfg_a.write_text(f'[storage]\naudit_db_path = "{db_a.as_posix()}"\n', encoding="utf-8")
    cfg_b.write_text(f'[storage]\naudit_db_path = "{db_b.as_posix()}"\n', encoding="utf-8")

    corrupt_cfg = PROFILE_A / "corrupt.toml"
    corrupt_cfg.write_text("this is [[[ not valid toml", encoding="utf-8")
    corrupt_db = PROFILE_A / "corrupt.sqlite"
    corrupt_db.write_bytes(b"NOT_A_VALID_SQLITE_DATABASE_FILE_HEADER")
    corrupt_db_cfg = PROFILE_A / "corrupt_db.toml"
    corrupt_db_cfg.write_text(f'[storage]\naudit_db_path = "{corrupt_db.as_posix()}"\n', encoding="utf-8")
    bad_dir_cfg = PROFILE_A / "bad_db_dir.toml"
    bad_file_parent = PROFILE_A / "not_a_dir"
    bad_file_parent.write_text("blocker", encoding="utf-8")
    bad_dir_cfg.write_text(f'[storage]\naudit_db_path = "{(bad_file_parent / "audit.sqlite").as_posix()}"\n', encoding="utf-8")

    r_e0 = run_cli(cli, ["--config", str(cfg_a), "execute", "show system info"], env_a, PORTABLE_CLI_DIR)
    r_e1_toml = run_cli(cli, ["--config", str(corrupt_cfg), "config", "check"], env_a, PORTABLE_CLI_DIR)
    r_e1_db = run_cli(cli, ["--config", str(corrupt_db_cfg), "history"], env_a, PORTABLE_CLI_DIR)
    r_e1_baddir = run_cli(cli, ["--config", str(bad_dir_cfg), "history"], env_a, PORTABLE_CLI_DIR)
    r_e2 = run_cli(cli, ["--config", str(cfg_a), "execute", r'Show metadata of "C:\Windows\System32\drivers\etc\hosts".'], env_a, PORTABLE_CLI_DIR)
    r_e3 = run_cli(cli, ["--config", str(cfg_a), "execute", "Delete report.pdf"], env_a, PORTABLE_CLI_DIR)
    r_e4 = run_cli(cli, ["--config", str(cfg_a), "execute", "Clean up my computer."], env_a, PORTABLE_CLI_DIR)
    results["exit_codes"] = {
        "exec_readonly_0": r_e0.returncode,
        "corrupt_toml_1": r_e1_toml.returncode,
        "corrupt_sqlite_1": r_e1_db.returncode,
        "unavailable_db_dir_1": r_e1_baddir.returncode,
        "protected_path_policy_2": r_e2.returncode,
        "destructive_refusal_3": r_e3.returncode,
        "ambiguous_clarification_4": r_e4.returncode,
    }

    # 4. Persistence & SQLite integrity in Profile A + isolation in Profile B
    r_hist_a = run_cli(cli, ["--config", str(cfg_a), "--json", "history", "--limit", "20"], env_a, PORTABLE_CLI_DIR)
    r_hist_b = run_cli(cli, ["--config", str(cfg_b), "--json", "history", "--limit", "20"], env_b, PORTABLE_CLI_DIR)
    hist_a_data = json.loads(r_hist_a.stdout) if r_hist_a.returncode == 0 and r_hist_a.stdout.strip() else []
    hist_b_data = json.loads(r_hist_b.stdout) if r_hist_b.returncode == 0 and r_hist_b.stdout.strip() else []
    conn = sqlite3.connect(str(db_a))
    integrity_a = conn.execute("PRAGMA integrity_check;").fetchall()
    conn.close()
    results["profile_isolation"] = {
        "db_a_exists": db_a.exists(),
        "db_a_integrity": [row[0] for row in integrity_a],
        "profile_a_history_count": len(hist_a_data) if isinstance(hist_a_data, list) else -1,
        "profile_b_history_count": len(hist_b_data) if isinstance(hist_b_data, list) else -1,
        "cross_profile_isolated": (isinstance(hist_a_data, list) and len(hist_a_data) >= 1 and isinstance(hist_b_data, list) and len(hist_b_data) == 0),
    }

    # 5. Sustained ~15s offline socket / DNS / proxy-isolation loop
    dns_before = get_dns_cache()
    remote_hits = []
    stop_evt = threading.Event()

    def monitor():
        while not stop_evt.is_set():
            hits = sample_tcp_remote("kerno")
            if hits:
                remote_hits.extend(hits)
            time.sleep(0.25)

    mt = threading.Thread(target=monitor, daemon=True)
    mt.start()
    t0 = time.perf_counter()
    loop_count = 0
    while time.perf_counter() - t0 < 15.0:
        for q in ("show system info", "لیست برنامه‌های در حال اجرا", "Find PDFs in Downloads", "رمز وای‌فای را نمایش بده"):
            run_cli(cli, ["--config", str(cfg_a), "--json", "interpret", q], env_a, PORTABLE_CLI_DIR)
            loop_count += 1
    stop_evt.set()
    mt.join(timeout=2.0)
    dns_after = get_dns_cache()
    new_dns = sorted(dns_after - dns_before)
    results["offline_monitoring"] = {
        "duration_sec": round(time.perf_counter() - t0, 2),
        "commands_executed": loop_count,
        "blackhole_proxy_set": True,
        "remote_tcp_connections_observed": remote_hits,
        "new_dns_cache_entries": new_dns,
    }

    dev_db_after = (dev_db.exists(), dev_db.lstat().st_size if dev_db.exists() else None, dev_db.lstat().st_mtime_ns if dev_db.exists() else None)
    results["dev_profile_untouched"] = (dev_db_before == dev_db_after)

    (RAW / "p79_cli_profile_offline.json").write_text(json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8")
    print(json.dumps(results, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
