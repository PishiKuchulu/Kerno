# Final Portable Release Decision — Phase 7.10

**Document ID:** `FINAL_PORTABLE_RELEASE_DECISION`  
**Decision Date:** `2026-12-28`  
**Product:** Kerno `0.1.0` (`KERNO_CORE`)  
**Distribution Form:** Portable Windows ZIP (**NOT an installer**)  
**Publication Status:** Local staged archive ONLY — **NOT published or uploaded to any external service**

---

## 1. Final Decision

# **`PORTABLE_PACKAGE_READY_WITH_DOCUMENTED_LIMITATIONS`**

### Exact Verified Archive Details
- **ZIP Path:** `dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip`
- **ZIP Size:** **`7,695,026` bytes** (`7.34 MiB`)
- **Uncompressed Size:** **`17,026,183` bytes** (`16.24 MiB`)
- **Compression Ratio:** **`0.452`** (`54.8%` savings)
- **File Count:** **`11` files** under `Kerno-0.1.0-KERNO_CORE-Windows-x64/`
- **ZIP SHA-256:** **`2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035`**
- **Reproducibility:** **Verified deterministic** (`Build #1 == Build #2` byte-for-byte)
- **Package Metadata:** `dist/releases/PACKAGE_MANIFEST.json`, `dist/releases/PACKAGE_SHA256SUMS.txt`, `dist/releases/PACKAGE_CONTENTS.md`, `dist/releases/PACKAGE_BUILD_PROVENANCE.md`

---

## 2. All 19 Acceptance Gates (`P710-001` through `P710-019`)

| Gate | Description | Status | Evidence |
|---|---|---|---|
| `P710-001` | Original release inputs verified | **PASS** | `RELEASE_MANIFEST.json` `9/9`, `SHA256SUMS.txt` `3/3` |
| `P710-002` | Binary hashes unchanged | **PASS** | `kerno.exe` `ea772735...`, `kerno-desktop.exe` `0a67b531...`, `WebView2Loader.dll` `86545b66...` |
| `P710-003` | Portable directory layout verified | **PASS** | `Kerno-0.1.0-KERNO_CORE-Windows-x64/` clean layout (`11` files) |
| `P710-004` | Required runtime dependencies included | **PASS** | `windows/WebView2Loader.dll` co-located beside `windows/kerno-desktop.exe` |
| `P710-005` | No unnecessary development artifacts | **PASS** | `0` forbidden/dev/cache/source/DB entries |
| `P710-006` | No GGUF files | **PASS** | `GGUF = 0` |
| `P710-007` | No internal-governance runtime artifacts | **PASS** | `GOVERNANCE_HITS = 0` |
| `P710-008` | ZIP path safety passed | **PASS** | `0` abs/traversal/dup/symlink entries; `testzip() = null` |
| `P710-009` | Package manifest matches actual archive | **PASS** | `PACKAGE_MANIFEST.json` & `PACKAGE_SHA256SUMS.txt` generated & verified |
| `P710-010` | Extracted files match package hashes | **PASS** | `11/11` extracted files match; internal `PACKAGE_SHA256SUMS.txt` `10/10` |
| `P710-011` | CLI first-run passed | **PASS** | `13/13` commands from extracted ZIP, SQLite `integrity=ok` (`6` records) |
| `P710-012` | Desktop first-run passed | **PASS** | Launch, WebView2 render, EN↔FA RTL toggle, clean close, relaunch, SQLite `integrity=ok` |
| `P710-013` | Clean-profile isolation passed | **PASS** | Isolated temp profiles used & cleaned up |
| `P710-014` | Developer data remains untouched | **PASS** | Dev Desktop DB `49152:639338170571702218` unchanged; repo CLI DB absent |
| `P710-015` | WebView2 behavior accurately disclosed | **PASS** | First-run `msedgewebview2.exe` PID `7064` → `150.171.22.17:443` / `config.edge.skype.com`; relaunch `0`; zero unverified harmlessness claims |
| `P710-016` | Regression checks passed | **PASS** | `fmt` `0`, `clippy` `0`, `118/118` Rust (`41` suites), `tsc` `0`, Vitest `5/5` |
| `P710-017` | Historical evidence preserved | **PASS** | `527/527` immutable, `12/12` `dual_offline_policy_v0.1.0/`, `8/8` `core_release_authorization_v0.1.0/` |
| `P710-018` | User documentation is complete | **PASS** | Bilingual EN/FA `FIRST_RUN_EN_FA.md` + `README.md` + `RELEASE_NOTES.md` + `INSTALLATION.md` |
| `P710-019` | Final release decision is evidence-backed | **PASS** | All claims trace directly to live Phase 7.10 logs & checksums |

**Totals:** **`19 PASS | 0 FAIL | 0 BLOCKED`** *(within the approved Windows 10 Pro `10.0.19045` `x86_64` Core Offline Level 1 scope).*

---

## 3. Documented Limitations (Why `..._WITH_DOCUMENTED_LIMITATIONS`)

1. **Waived Level 1 Scope Only (`WAIVER-P79-010-CORE-L1-v0.1.0`):** `P79-010` is `WAIVED_WITH_APPROVED_SCOPE_EXCEPTION` for Core Offline Level 1 portable Windows 10 release only and remains **`BLOCKED_ENVIRONMENT`** for Strict Offline.
2. **WebView2 First-Run Behavior:** Child `msedgewebview2.exe` initiated `1` TLS connection (`150.171.22.17:443` / `config.edge.skype.com`) on fresh-profile first run (`0` on relaunch; `0` from `kerno-desktop.exe` root).
3. **Strict Offline (`Level 2`):** `NOT_IMPLEMENTED` / `NOT_QUALIFIED`; complete process-tree airgap compliance is not claimed.
4. **Excluded Platforms & Packaging:** Windows 11, Linux, macOS, and MSI/NSIS/DEB/DMG installers are not qualified or included.
5. **Non-Portable Desktop Data Path:** Desktop stores SQLite data in `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite` and WebView2 profile in `%LOCALAPPDATA%\local.kerno.desktop\EBWebView` (not beside the executable).
6. **Repository Provenance:** Workspace has no Git metadata (`is_git_repo = false`).
7. **Unstarted Tracks:** **Phase 8 (Optional Local GGUF / `llama.cpp` AI)** and **Strict Offline implementation** remain **unstarted**.
8. **Not Published:** This archive exists locally at `dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip` and has **not** been uploaded or published externally.
