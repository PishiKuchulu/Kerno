# Package Integrity Report — Phase 7.10

**Archive:** `dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip`  
**Overall Result:** **`PASS`** (`P710-001`–`P710-009` all passed)

---

## 1. Pre-Packaging Integrity Gate (`10 / 10 PASS`)

| # | Check | Result |
|---|---|---|
| 1 | `release/RELEASE_MANIFEST.json` matches disk | **`9 / 9` PASS** |
| 2 | `release/SHA256SUMS.txt` matches disk (`utf-8-sig`) | **`3 / 3` PASS** |
| 3–5 | Approved binary hashes & sizes exact match (`kerno.exe` `6,412,288` B, `kerno-desktop.exe` `10,220,032` B, `WebView2Loader.dll` `160,880` B) | **`3 / 3` PASS** |
| 6 | `WebView2Loader.dll` co-located beside `kerno-desktop.exe` | **`True` PASS** |
| 7–8 | `release/README.md`, `release/RELEASE_NOTES.md`, `docs/INSTALLATION.md` current with `config.edge.skype.com:443`, `WAIVER-P79-010-CORE-L1-v0.1.0`, `10.0.19045` | **`3 / 3` PASS** |
| 9 | GGUF model files in workspace (excl. `node_modules`/`target`/`.git`) | **`0` PASS** |
| 10 | internal-governance runtime hits across `release/`, `crates/`, `apps/`, `Cargo.toml` | **`0` PASS** |

---

## 2. Archive Safety, Hygiene & Reproducibility Audit

| Check | Result |
|---|---|
| CRC32 integrity (`ZipFile.testzip()`) | **`null` (no corrupt entries)** |
| Deterministic sorted POSIX path ordering | **`true`** |
| Duplicate archive entries | **`0` (`[]`)** |
| Absolute paths, drive letters, backslashes, or `..` traversal | **`0` (`[]`)** |
| Symbolic link entries (`S_ISLNK`) | **`0` (`[]`)** |
| Forbidden/dev files (`.gguf`, `.sqlite`, `.db`, `.pdb`, `node_modules`, `/target/`, `internal_governance_generator`, `.env`, `.git/`, dotfiles) | **`0` (`[]`)** |
| Dual-build reproducibility (Build #1 == Build #2) | **`true`** (`7,695,026` B, SHA-256 `2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035`) |
| Repro temp directory cleanup (`%TEMP%\KernoP710ReproCheck`) | **`true`** |

Raw JSON evidence: [RAW_LOGS/p710_package_build.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_portable_release_v0.1.0/RAW_LOGS/p710_package_build.json).
