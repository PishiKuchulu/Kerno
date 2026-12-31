# Extracted Package Verification — Phase 7.10

**Source Archive:** `dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip` (`2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035`)  
**Extraction Target:** `%TEMP%\KernoPhase710Extracted\Kerno-0.1.0-KERNO_CORE-Windows-x64\` *(completely separate from `release/` and source tree)*  
**Result:** **`PASS`** (`P710-010`)

---

## Verification Summary (`RAW_LOGS/p710_extract_and_cli.json`)

| Check | Result |
|---|---|
| Expected vs actual extracted file count | **`11 / 11`** |
| Exact relative file list match (no missing or extra files) | **`true`** |
| Every extracted file matches package input SHA-256 & byte size | **`11 / 11` (`all_hashes_match = true`)** |
| Internal `PACKAGE_SHA256SUMS.txt` verified against extracted files | **`10 / 10`** |
| `windows/WebView2Loader.dll` beside `windows/kerno-desktop.exe` | **`true`** |
| Zero developer-specific / database / governance / GGUF files | **`true`** |
| Application started directly from extracted directory | **`true`** (both CLI & Desktop) |
| Temporary extraction directory removed post-test | **`true`** (`temp_dirs_cleaned = true`) |
