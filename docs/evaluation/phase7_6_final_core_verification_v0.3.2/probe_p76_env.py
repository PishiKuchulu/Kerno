#!/usr/bin/env python3
"""Phase 7.6 Stage A — Environment Probe (Privileges, DevMode, Symlink test, UIA, WSL/Docker, P75-REV-17)."""
import json
import os
import pathlib
import shutil
import subprocess
import tempfile

REPO = pathlib.Path(__file__).resolve().parents[3]
RAW = pathlib.Path(__file__).resolve().parent / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)
CLI = REPO / "release/cli/windows-x86_64/kerno.exe"


def run(cmd: list[str], timeout: int = 15) -> dict:
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout)
        return {"rc": p.returncode, "out": p.stdout.strip(), "err": p.stderr.strip()}
    except Exception as e:
        return {"rc": -1, "out": "", "err": str(e)}


def main() -> None:
    report = {}

    # 1. Privileges, OS, Filesystem, Developer Mode (read-only!)
    report["whoami_priv"] = run(["whoami", "/priv"])
    report["dev_mode_reg"] = run([
        "powershell", "-NoProfile", "-Command",
        "Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock' -ErrorAction SilentlyContinue | Select-Object AllowDevelopmentWithoutDevLicense, AllowAllTrustedApps | ConvertTo-Json"
    ])
    report["os_and_fs"] = run([
        "powershell", "-NoProfile", "-Command",
        "$os = Get-CimInstance Win32_OperatingSystem; $v = Get-Volume -DriveLetter C; [PSCustomObject]@{OS=$os.Caption; Version=$os.Version; Build=$os.BuildNumber; FS=$v.FileSystem; InteractiveSession=[Environment]::UserInteractive} | ConvertTo-Json"
    ])

    # 2. Safe real symlink creation probe in %TEMP%\KernoPhase76Probe\ (NO privilege/setting changes!)
    probe_dir = pathlib.Path(tempfile.gettempdir()) / "KernoPhase76Probe"
    if probe_dir.exists():
        shutil.rmtree(probe_dir, ignore_errors=True)
    probe_dir.mkdir(parents=True, exist_ok=True)
    try:
        f_tgt = probe_dir / "target.txt"
        d_tgt = probe_dir / "target_dir"
        f_tgt.write_text("probe", encoding="utf-8")
        d_tgt.mkdir()
        try:
            os.symlink(str(f_tgt), str(probe_dir / "file_sym.txt"), target_is_directory=False)
            report["file_symlink_permitted"] = {"ok": True, "err": None}
        except OSError as e:
            report["file_symlink_permitted"] = {"ok": False, "winerror": getattr(e, "winerror", None), "err": str(e)}
        try:
            os.symlink(str(d_tgt), str(probe_dir / "dir_sym"), target_is_directory=True)
            report["dir_symlink_permitted"] = {"ok": True, "err": None}
        except OSError as e:
            report["dir_symlink_permitted"] = {"ok": False, "winerror": getattr(e, "winerror", None), "err": str(e)}
    finally:
        shutil.rmtree(probe_dir, ignore_errors=True)
    report["probe_dir_cleaned"] = not probe_dir.exists()

    # 3. UIA / .NET / Python UI automation availability probe
    report["uia_dotnet"] = run([
        "powershell", "-NoProfile", "-Command",
        "Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing; $root = [System.Windows.Automation.AutomationElement]::RootElement; [PSCustomObject]@{Loaded=$true; RootName=$root.Current.Name; ScreenW=[System.Windows.Forms.SystemInformation]::VirtualScreen.Width; ScreenH=[System.Windows.Forms.SystemInformation]::VirtualScreen.Height} | ConvertTo-Json"
    ])
    report["python_uia_pkgs"] = run([
        "python", "-c",
        "import importlib.util; print({m: bool(importlib.util.find_spec(m)) for m in ['pywinauto','uiautomation','pyautogui','PIL','playwright']})"
    ])

    # 4. WSL / Docker / Linux / macOS availability probe
    report["wsl_list"] = run(["wsl", "-l", "-v"])
    report["docker_info"] = run(["docker", "info", "--format", "{{.OSType}}"])

    # 5. Pre-fix Packaging defect evidence
    report["release_windows_files"] = sorted(p.name for p in (REPO / "release/windows").iterdir() if p.is_file())
    report["target_release_webview2_loader"] = {
        "exists": (REPO / "target/release/WebView2Loader.dll").exists(),
        "bytes": (REPO / "target/release/WebView2Loader.dll").stat().st_size if (REPO / "target/release/WebView2Loader.dll").exists() else 0,
    }

    # 6. CLI doctor check (confirm Core-Only / NotInstalled / offline)
    doc = run([str(CLI), "--json", "doctor"])
    report["cli_doctor"] = json.loads(doc["out"]) if doc["rc"] == 0 else {"rc": doc["rc"], "err": doc["err"]}

    # 7. Forensic reproduction of P75-REV-17 Turn 1 via CLI
    t1 = run([str(CLI), "--json", "interpret", "فایل report.txt را به Archive منتقل کن"])
    t1_j = json.loads(t1["out"]) if t1["rc"] == 0 else {}
    report["p75_rev17_turn1"] = {
        "intent": (t1_j.get("plan") or {}).get("intent", {}).get("id"),
        "status": t1_j.get("status"),
        "route": t1_j.get("route"),
        "entities": [(e["kind"], e["raw_value"], e["normalized_value"]) for e in (t1_j.get("plan") or {}).get("target_entities", [])],
        "missing": (t1_j.get("ambiguity") or {}).get("missing_entities"),
        "steps": [s["action"] for s in (t1_j.get("plan") or {}).get("steps", [])],
        "llm_invoked": (t1_j.get("metrics") or {}).get("llm_invoked"),
    }

    (RAW / "env_and_rev17_probe.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print("FILE SYMLINK PERMITTED:", report["file_symlink_permitted"])
    print("DIR SYMLINK PERMITTED:", report["dir_symlink_permitted"])
    print("DEV MODE:", report["dev_mode_reg"]["out"])
    print("OS/FS:", report["os_and_fs"]["out"])
    print("UIA .NET:", report["uia_dotnet"]["out"])
    print("PY UIA PKGS:", report["python_uia_pkgs"]["out"])
    print("RELEASE/WINDOWS:", report["release_windows_files"])
    print("TARGET WEBVIEW2:", report["target_release_webview2_loader"])
    print("P75-REV-17 TURN 1:", json.dumps(report["p75_rev17_turn1"], ensure_ascii=False))
    print("PROBE DIR CLEANED:", report["probe_dir_cleaned"])


if __name__ == "__main__":
    main()
