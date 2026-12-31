#!/usr/bin/env python3
"""Forensic probe for SB-08 (quoted Persian copy), SB-04 (search), and exact cargo test count."""
import json
import pathlib
import re
import subprocess

REPO = pathlib.Path(__file__).resolve().parents[4]
CLI = REPO / "release" / "cli" / "windows-x86_64" / "kerno.exe"

for label, text in [
    ("SB-08-quoted-fa", 'فایل "C:\\Temp\\گزارش-نهایی.pdf" را به "C:\\Temp\\CopyTarget" کپی کن'),
    ("SB-08-quoted-en", 'Copy "C:\\Temp\\small.txt" to "C:\\Temp\\CopyTarget".'),
]:
    p = subprocess.run([str(CLI), "--json", "interpret", text], capture_output=True, text=True, encoding="utf-8")
    j = json.loads(p.stdout)
    print(label, "-> intent:", j["plan"]["intent"]["id"], "entities:", [(e["kind"], e["normalized_value"]) for e in j["plan"]["target_entities"]], "steps:", j["plan"]["steps"])

# Also verify exact Rust test pass count from cargo test
ct = subprocess.run(["cargo", "test", "--workspace"], cwd=str(REPO), capture_output=True, text=True, encoding="utf-8")
passed_nums = [int(m) for m in re.findall(r"test result: ok\. (\d+) passed;", ct.stdout)]
print("cargo test total passed:", sum(passed_nums), "per-suite:", passed_nums, "rc:", ct.returncode)
