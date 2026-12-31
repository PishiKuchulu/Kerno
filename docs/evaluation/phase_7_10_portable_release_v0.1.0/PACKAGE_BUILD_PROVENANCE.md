# Package Build Provenance — `Kerno-0.1.0-KERNO_CORE-Windows-x64.zip`

- **Generated At (UTC):** `2026-12-28T12:32:20Z`
- **Source Release Inputs:** `release/` (manifest `9/9` verified, `SHA256SUMS.txt` `3/3` verified), `docs/INSTALLATION.md`, `docs/evaluation/phase_7_10_portable_release_v0.1.0/RELEASE_DOCUMENTATION.md` (packaged as `FIRST_RUN_EN_FA.md`)
- **Packaged Release Binaries (Unchanged From Phase 7.8/7.9):**
  - `cli/windows-x86_64/kerno.exe`: `6,412,288` bytes, SHA-256 `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66`
  - `windows/kerno-desktop.exe`: `10,220,032` bytes, SHA-256 `0a67b531dcb438722884502ee2068e995e980450650d2c8d0e8e01e607e59c64`
  - `windows/WebView2Loader.dll`: `160,880` bytes, SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`
- **Deterministic ZIP Parameters:**
  - Tool: Python standard library `zipfile.ZipFile` (`ZIP_DEFLATED`, `compresslevel=9`)
  - Entry ordering: Lexicographically sorted POSIX relative paths (`/`)
  - Fixed DOS timestamp: `2026-12-28 00:00:00`
  - Normalized metadata: `create_system = 3`, `create_version = 20`, `extract_version = 20`, `flag_bits = 0`, `extra = b""`, external mode `0o100755` (`.exe`/`.dll`) / `0o100644` (docs/data)
- **Dual-Build Reproducibility Verification:**
  - Build #1 (`dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip`): `7,695,026` bytes, SHA-256 `2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035`
  - Build #2 (`%TEMP%\KernoP710ReproCheck\build2.zip`): `7,695,026` bytes, SHA-256 `2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035`
  - **Byte-for-Byte Match:** **`True`** (`temp cleaned = True`)
- **Repository Provenance Limitation:** Workspace has no Git metadata (`is_git_repo = false`); provenance is anchored to verified SHA-256 file hashes and archived Phase 7.8/7.9/Authorization records rather than a Git commit SHA.
- **Distribution Status:** Local staged portable ZIP only. **NOT published or uploaded to any external service.**
- **Qualified Scope:** Windows 10 Pro `10.0.19045` `x86_64`, `KERNO_CORE` Level 1 Core Offline under `WAIVER-P79-010-CORE-L1-v0.1.0`. Strict Offline (`Level 2`) is `NOT_IMPLEMENTED` / `NOT_QUALIFIED`; Phase 8 is `NOT_STARTED`.
