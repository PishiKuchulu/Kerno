#!/usr/bin/env python3
"""KERNO PHASE 7.7 — Quality Gates, Full Workspace Tests, Release Build & Staging."""
from __future__ import annotations

import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import time
from datetime import datetime, timezone

P77 = pathlib.Path(__file__).resolve().parent
RAW = P77 / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)
REPO = P77.parents[2]
ANSI_RE = re.compile(r"\x1b\[[0-9;]*m")


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_step(name: str, cmd: list[str], cwd: pathlib.Path) -> dict:
    t0 = time.monotonic()
    s = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    r = subprocess.run(cmd, cwd=str(cwd), capture_output=True, text=True, encoding="utf-8", errors="replace")
    e = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    wall = round(time.monotonic() - t0, 2)
    out_clean = ANSI_RE.sub("", r.stdout)
    err_clean = ANSI_RE.sub("", r.stderr)
    entry = {
        "name": name,
        "cmd": " ".join(cmd),
        "started_at": s,
        "ended_at": e,
        "wall_s": wall,
        "exit_code": r.returncode,
        "stdout_tail": out_clean[-4000:],
        "stderr_tail": err_clean[-2000:],
    }
    if name == "cargo_test":
        passed = sum(int(m.group(1)) for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed", out_clean))
        failed = sum(int(m.group(2)) for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed", out_clean))
        entry["total_passed"] = passed
        entry["total_failed"] = failed
    elif name == "frontend_vitest":
        m = re.search(r"Tests\s+(\d+)\s+passed", out_clean)
        entry["total_passed"] = int(m.group(1)) if m else None
    print(f"[{name}] rc={r.returncode} ({wall}s)" + (f" passed={entry.get('total_passed')}" if 'total_passed' in entry else ""))
    if r.returncode != 0:
        print("STDOUT_TAIL:\n", out_clean[-1500:])
        print("STDERR_TAIL:\n", err_clean[-1500:])
    return entry


def main() -> None:
    subprocess.run(["cargo", "fmt", "--all"], cwd=str(REPO), check=True)
    results = {}
    steps = [
        ("cargo_fmt", ["cargo", "fmt", "--all", "--", "--check"], REPO),
        ("cargo_clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], REPO),
        ("cargo_test", ["cargo", "test", "--workspace"], REPO),
        ("frontend_typecheck", ["npm.cmd", "run", "typecheck"], REPO / "apps/command-desktop"),
        ("frontend_vitest", ["npm.cmd", "test"], REPO / "apps/command-desktop"),
        ("release_build", ["cargo", "build", "--release", "-p", "command-cli", "-p", "command-desktop"], REPO),
    ]
    for name, cmd, cwd in steps:
        res = run_step(name, cmd, cwd)
        results[name] = res
        if res["exit_code"] != 0:
            (RAW / "quality_gates_raw.json").write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8")
            raise SystemExit(res["exit_code"])

    # Stage updated Release binaries & WebView2Loader.dll
    staging_pairs = [
        (REPO / "target/release/kerno.exe", REPO / "release/cli/windows-x86_64/kerno.exe", "cli/windows-x86_64/kerno.exe"),
        (REPO / "target/release/kerno-desktop.exe", REPO / "release/windows/kerno-desktop.exe", "windows/kerno-desktop.exe"),
        (REPO / "target/release/WebView2Loader.dll", REPO / "release/windows/WebView2Loader.dll", "windows/WebView2Loader.dll"),
    ]
    sum_lines = []
    staged_meta = {}
    for src, dst, rel_key in staging_pairs:
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
        h = sha256_file(dst)
        sz = dst.stat().st_size
        sum_lines.append(f"{h}  {rel_key}")
        staged_meta[rel_key] = {"path": str(dst), "bytes": sz, "sha256": h}
    (REPO / "release/SHA256SUMS.txt").write_text("\n".join(sum_lines) + "\n", encoding="utf-8")
    results["staged_artifacts"] = staged_meta

    (RAW / "quality_gates_raw.json").write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8")
    print("ALL PHASE 7.7 QUALITY GATES & RELEASE STAGING PASSED!")


if __name__ == "__main__":
    main()
