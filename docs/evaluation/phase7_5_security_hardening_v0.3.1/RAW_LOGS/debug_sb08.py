import json, pathlib, subprocess
REPO = pathlib.Path(__file__).resolve().parents[4]
CLI = REPO / "release" / "cli" / "windows-x86_64" / "kerno.exe"
text = 'فایل "C:\\Temp\\گزارش-نهایی.pdf" را به "C:\\Temp\\CopyTarget" کپی کن'
p = subprocess.run([str(CLI), "--json", "interpret", text], capture_output=True, text=True, encoding="utf-8")
j = json.loads(p.stdout)
print("ORIG:", repr(j["normalized_request"]["original_text"]))
print("NORM:", repr(j["normalized_request"]["normalized_text"]))
print("LITS:", j["normalized_request"]["protected_literals"])
print("DIAG:", j["diagnostics"])
print("CANDS:", [(c["intent"]["id"], c["score"], c["matched_phrases"], c["missing_required_entities"]) for c in j["candidates"]])
print("INTENT:", j["plan"]["intent"]["id"], "STATUS:", j["status"], "ROUTE:", j["route"])
