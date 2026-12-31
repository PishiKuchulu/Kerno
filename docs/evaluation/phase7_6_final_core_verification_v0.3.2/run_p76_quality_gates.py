#!/usr/bin/env python3
"""Phase 7.6 — Quality Gates & Release Build Runner recording exact exit codes, timing & counts."""
import json
import pathlib
import re
import shutil
import subprocess
import time
from datetime import datetime, timezone

P76_DIR = pathlib.Path(__file__).resolve().parent
RAW = P76_DIR / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)
REPO = P76_DIR.parents[2]


def run_gate(name: str, cmd: list[str], cwd: pathlib.Path | None = None, timeout: int = 600) -> dict:
    started = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    t0 = time.perf_counter()
    p = subprocess.run(cmd, cwd=str(cwd or REPO), capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout)
    wall = round(time.perf_counter() - t0, 2)
    ended = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    rec = {
        "name": name,
        "cmd": " ".join(cmd),
        "started_at": started,
        "ended_at": ended,
        "wall_s": wall,
        "exit_code": p.returncode,
        "stdout_tail": p.stdout[-4000:],
        "stderr_tail": p.stderr[-2500:],
    }
    if name == "cargo_test":
        passed_nums = [int(m) for m in re.findall(r"test result: ok\. (\d+) passed;", p.stdout)]
        failed_nums = [int(m) for m in re.findall(r"test result: \w+\. \d+ passed; (\d+) failed;", p.stdout)]
        rec["total_passed"] = sum(passed_nums)
        rec["total_failed"] = sum(failed_nums)
    if name == "frontend_vitest":
        m = re.search(r"Tests\s+(\d+)\s+passed", p.stdout)
        rec["total_passed"] = int(m.group(1)) if m else None
    print(f"[{name}] rc={p.returncode} ({wall}s)" + (f" passed={rec.get('total_passed')}" if 'total_passed' in rec else ""))
    if p.returncode != 0:
        print("  STDERR:", p.stderr[-800:])
        print("  STDOUT:", p.stdout[-800:])
    return rec


def main() -> None:
    # Auto-format our new files first? No, check fmt strictly first (we'll know immediately if anything needs fmt)
    gates = {}
    gates["cargo_fmt"] = run_gate("cargo_fmt", ["cargo", "fmt", "--all", "--", "--check"])
    if gates["cargo_fmt"]["exit_code"] != 0:
        subprocess.run(["cargo", "fmt", "--all"], cwd=str(REPO), check=True)
        gates["cargo_fmt"] = run_gate("cargo_fmt", ["cargo", "fmt", "--all", "--", "--check"])

    gates["cargo_clippy"] = run_gate("cargo_clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])
    gates["cargo_test"] = run_gate("cargo_test", ["cargo", "test", "--workspace"])
    gates["frontend_typecheck"] = run_gate("frontend_typecheck", ["npm.cmd", "run", "typecheck"], cwd=REPO / "apps/command-desktop")
    gates["frontend_vitest"] = run_gate("frontend_vitest", ["npm.cmd", "test"], cwd=REPO / "apps/command-desktop")

    if all(g["exit_code"] == 0 for g in gates.values()):
        gates["release_build"] = run_gate("release_build", ["cargo", "build", "--release", "-p", "command-cli", "-p", "command-desktop"], timeout=900)
        if gates["release_build"]["exit_code"] == 0:
            # Stage ALL 3 Windows release files (fixing missing WebView2Loader.dll!)
            shutil.copy2(REPO / "target/release/kerno.exe", REPO / "release/cli/windows-x86_64/kerno.exe")
            shutil.copy2(REPO / "target/release/kerno-desktop.exe", REPO / "release/windows/kerno-desktop.exe")
            shutil.copy2(REPO / "target/release/WebView2Loader.dll", REPO / "release/windows/WebView2Loader.dll")
            print("Staged kerno.exe, kerno-desktop.exe, AND WebView2Loader.dll into release/!")

    (RAW / "quality_gates_raw.json").write_text(json.dumps(gates, ensure_ascii=False, indent=2), encoding="utf-8")
    if not all(g["exit_code"] == 0 for g in gates.values()):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
