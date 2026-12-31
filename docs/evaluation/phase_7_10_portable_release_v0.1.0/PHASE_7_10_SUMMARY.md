# Kerno — Phase 7.10 Executive Summary
## Portable Release Packaging & Distribution Verification

**Phase:** `7.10` (Packaging & Distribution Verification — **NOT** feature development)  
**Product:** Kerno `0.1.0` (`KERNO_CORE`)  
**Qualified Scope:** Windows 10 Pro `10.0.19045` `x86_64` portable ZIP distribution under approved waiver `WAIVER-P79-010-CORE-L1-v0.1.0`  
**Final Decision:** **`PORTABLE_PACKAGE_READY_WITH_DOCUMENTED_LIMITATIONS`** *(local staged archive only — NOT published or uploaded)*

---

## 1. Distribution Package Summary

- **ZIP Path:** [dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip](file:///C:/Users/Farzad/Desktop/Kerno/dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip)
- **ZIP Size:** **`7,695,026` bytes** (`7.34 MiB`)
- **Uncompressed Size:** **`17,026,183` bytes** (`16.24 MiB`)
- **Compression Ratio:** **`0.452`** (`54.8%` savings, `ZIP_DEFLATED` level 9)
- **File Count:** **`11` files** (under root folder `Kerno-0.1.0-KERNO_CORE-Windows-x64/`)
- **ZIP SHA-256:** **`2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035`**
- **Dual-Build Reproducibility:** **`PASS` (`true`)** — two independent deterministic builds matched byte-for-byte
- **Sibling Metadata in `dist/releases/`:** `PACKAGE_MANIFEST.json`, `PACKAGE_SHA256SUMS.txt`, `PACKAGE_CONTENTS.md`, `PACKAGE_BUILD_PROVENANCE.md`

---

## 2. Key Verification Results

- **Pre-Packaging Integrity (`10/10`):** `release/RELEASE_MANIFEST.json` `9/9`, `release/SHA256SUMS.txt` `3/3` (`utf-8-sig`), 3 key binaries exact match, `WebView2Loader.dll` co-located, disclosures present, `GGUF = 0`, `GOVERNANCE_HITS = 0`.
- **ZIP Path Safety & Hygiene:** `crc_check_failed_entry = null`, sorted deterministic order, `0` duplicates, `0` bad/traversal paths, `0` symlinks, `0` forbidden/dev files.
- **Clean-Directory Extraction:** **`11/11`** files extracted, exact file list match, **`11/11`** hashes match input, internal `PACKAGE_SHA256SUMS.txt` **`10/10`**.
- **Extracted CLI First-Run:** **`13/13`** commands ran from extracted ZIP in isolated profile (`--help`, `--version`, `doctor --json`, `capabilities`, `interpret` EN/FA, `plan`, `preview`, `execute` read-only `0` / delete `3` / ambiguous `4` / Wi-Fi password safe zero-step refusal `1`, `history`); SQLite `integrity=ok` (`6` records).
- **Extracted Desktop First-Run & Relaunch:** Launched from extracted ZIP with **zero OS network/proxy changes**; WebView2 rendered (`Kerno Core Ready`, `Optional AI: Not Installed`); EN↔FA (RTL) toggle passed; graceful close & relaunch passed; SQLite `integrity=ok`; `kerno-desktop.exe` root made **`0`** remote TCP connections across both runs; child `msedgewebview2.exe` PID `7064` initiated **`1`** first-run TLS connection (`150.171.22.17:443` / `config.edge.skype.com`), with **`0`** connections and **`0`** new DNS entries on relaunch.
- **Data Isolation & Cleanup:** Developer Desktop DB untouched (`49152:639338170571702218` before/after); repo CLI DB untouched; all temporary extraction/profile/repro directories deleted.
- **Regressions & Preservation:** `cargo fmt` exit `0`, `cargo clippy -D warnings` exit `0`, `cargo test --workspace --offline` **`118/118`** (`41` suites), `tsc --noEmit` exit `0`, Vitest **`5/5`**, immutable baseline **`527/527`**, `dual_offline_policy_v0.1.0/` **`12/12`**, `core_release_authorization_v0.1.0/` **`7/7` + manifest (`8/8`)**, `release/RELEASE_MANIFEST.json` **`9/9`**.
- **Acceptance Gates:** **`19 / 19 PASS`** (`P710-001`–`P710-019`).
- **Unstarted Tracks:** Phase 8 (Optional Local AI / GGUF) and Strict Offline (`Level 2`) implementation remain **unstarted**.
