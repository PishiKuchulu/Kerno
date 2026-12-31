# R1 Final Release Decision (`phase_7_10_r1_release_hygiene_v0.1.0`)

**Decision Date:** `2026-12-29`  
**Product:** Kerno `0.1.0` (`KERNO_CORE`, Revision `R1`)  
**R1 Package:** `dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64-R1.zip`  
**Size:** **`7,838,840` bytes** (`7.48 MiB`) | **Files:** `24` | **SHA-256:** **`58a8bede0ac443f3c7ed937a009e50fbc1eb8f07e0476ef2a98120edee660cef`**

---

## 1. Final Release Decision

# **`R1_PORTABLE_PACKAGE_READY_WITH_DOCUMENTED_LIMITATIONS`**

---

## 2. All 21 Acceptance Gates (`R1-001` through `R1-021`)

| Gate ID | Requirement | Verification Method | Evidence Reference | Actual Result | Status | Limitation / Notes |
|---|---|---|---|---|---|---|
| `R1-001` | Original package hash verified | SHA-256 + size check | `R1_ORIGINAL_PACKAGE_INTEGRITY.md` | `7,695,026` B, `2b4d2cb3...` | **PASS** | Exact match |
| `R1-002` | Original release preserved unchanged | Post-run hash compare | `R1_REGRESSION_TEST_REPORT.md` | `5/5` dist, `10/10` `release/`, `15/15` Phase 7.10 | **PASS** | Zero modifications |
| `R1-003` | Documentation references verified | Automated regex ref auditor | `R1_DOCUMENTATION_AUDIT.md` | `0` broken package refs across 4 docs | **PASS** | External OS `msedgewebview2.exe` excluded |
| `R1-004` | Platform scope consistent | Manual + automated scan | `R1_PLATFORM_SCOPE_AUDIT.md` | Windows 10 Pro `10.0.19045` `x86_64` only | **PASS** | Win11/Linux/macOS explicitly excluded |
| `R1-005` | Unimplemented Phase 8 excluded from release claims | Forbidden-phrase auditor | `R1_DOCUMENTATION_AUDIT.md` | `0` hits in `README`/`INSTALLATION`/`FIRST_RUN`; `MODEL_SETUP_GUIDE.md` excluded | **PASS** | `RELEASE_NOTES.md` cites removal history only |
| `R1-006` | Binary privacy scan completed | Python + GNU `strings`/`objdump` + PE parser | `R1_BINARY_PRIVACY_SCAN.md` | All 3 executables scanned (ASCII/UTF-8/UTF-16LE/PE) | **PASS** | Tool outputs archived |
| `R1-007` | Developer-specific path leakage resolved or formally blocked | Before/after leak compare | `R1_BINARY_PRIVACY_SCAN.md` | `Farzad`: `0`, `C:\Users\`: `0`, hostname: `0`, `Desktop\Kerno`: `0`, `.pdb`: `0` in Kerno bins | **PASS** | Non-identifying `/user\.cargo\...` & `/user\.rustup\...` remain; zero PII/machine path |
| `R1-008` | Build configuration reviewed | Build invocation & env audit | `R1_BUILD_CONFIGURATION.md` | Isolated `--remap-path-prefix` / `-ffile-prefix-map` rebuild (`exit 0`) | **PASS** | Order generic prefix first in future CI |
| `R1-009` | R1 SBOM generated | Target-filtered `cargo metadata` + `package-lock.json` | `R1_SBOM_REPORT.md` | `531` Windows x64 components (`dist/releases/R1_SBOM.cdx.json`) | **PASS** | No Linux/macOS crates |
| `R1-010` | SBOM schema validation passed | Offline Rust `jsonschema 0.67.0` Draft-07 | `R1_SBOM_VALIDATION.md` | `valid: true`, `error_count: 0`, `exit 0` | **PASS** | Validated against official CycloneDX 1.5 schemas |
| `R1-011` | SBOM dependency relationships verified | Edge referential-integrity check | `R1_SBOM_REPORT.md` | `532` entries, `1,094` edges, `100%` resolve | **PASS** | Zero fabricated edges |
| `R1-012` | Runtime/build dependency scope distinguished | BFS reachability classification | `R1_SBOM_REPORT.md` | `256` `required` vs `275` `excluded` | **PASS** | Explicit `kerno:dependency_scope` property |
| `R1-013` | Third-party license inventory completed | Automated harvest from Cargo/npm/NuGet | `R1_LICENSE_INVENTORY.md` | `242` runtime-shipped (`0` GPL/AGPL/LGPL, `4` MPL-2.0, `0` unknown) | **PASS** | Build/dev separated |
| `R1-014` | Required license texts and notices included | Verbatim file copy + NuGet match | `R1_LICENSE_EVIDENCE.md` | `232/242` upstream files + `14` canonical texts + Microsoft `WebView2Loader.dll` `LICENSE.txt` | **PASS** | `10` crates.io tarballs omitting standalone file transparently documented |
| `R1-015` | R1 manifest generated | Generated from final R1 ZIP | `dist/releases/R1_RELEASE_MANIFEST.json` | Valid JSON, all fields populated | **PASS** | Aligned to final archive |
| `R1-016` | R1 checksums generated and verified | SHA-256 verification | `R1_CHECKSUM_VERIFICATION.md` | `R1_SHA256SUMS.txt` (`3` lines) + internal `R1_PACKAGE_SHA256SUMS.txt` (`23/23`) | **PASS** | Computed from final artifacts |
| `R1-017` | ZIP integrity verified | `testzip()` + safety + dual-build | `R1_CHECKSUM_VERIFICATION.md` | `bad_crc: null`, `repro_ok: true`, `0` bad/dup/symlink/forbidden | **PASS** | Byte-for-byte reproducible |
| `R1-018` | Clean extraction verified | Extract to `%TEMP%\KernoR1Extracted` | `R1_CHECKSUM_VERIFICATION.md` | `24/24` hashes & exact file list match | **PASS** | Temp cleaned afterward |
| `R1-019` | Rust & frontend regression tests passed | Live CLI test commands | `R1_REGRESSION_TEST_REPORT.md` | `fmt` `0`, `clippy` `0`, `118/118` Rust (`41` suites), `tsc` `0`, Vitest `5/5`, build `0` | **PASS** | Pre-existing harmless MinGW `.rsrc` warning |
| `R1-020` | Clean-package CLI & Desktop runtime checks passed | Live isolated first-run & relaunch | `R1_RUNTIME_VERIFICATION.md` | `13/13` CLI cmds + Desktop launch/EN↔FA/close/relaunch, SQLite `ok`, dev DB untouched | **PASS** | WebView2 first-run DNS `config.edge.skype.com`; relaunch `0` |
| `R1-021` | Governance & historical preservation verified | Post-run SHA-256 & governance/GGUF scan | `R1_REGRESSION_TEST_REPORT.md` | `527/527` immutable, `7/7` auth, `GOVERNANCE_HITS=0`, `GGUF=0` | **PASS** | Waiver scope unchanged |

**Totals:** **`21 PASS | 0 FAIL | 0 BLOCKED`**

---

## 3. Documented Limitations & Preserved Boundaries
1. **Non-identifying remapped prefixes** (`/user\.cargo\...`, `/user\.rustup\...`) remain inside `kerno.exe` and `kerno-desktop.exe` (zero username, hostname, drive letter, or workspace path); order generic `--remap-path-prefix` first in future CI builds.
2. **10 published crates.io tarballs** omit standalone `LICENSE` files; canonical SPDX license texts are bundled and each crate is transparently documented.
3. **Level 1 Core Offline only** under approved waiver **`WAIVER-P79-010-CORE-L1-v0.1.0`** (`Windows 10 Pro 10.0.19045 x86_64` portable ZIP only). WebView2 first-run `config.edge.skype.com:443` disclosed without unverified payload claims.
4. **Strict Offline (`Level 2`):** **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`**; `P79-010` remains **`BLOCKED_ENVIRONMENT`** for Strict Offline.
5. **Phase 8 (Optional Local AI / GGUF):** **`NOT_STARTED`** and excluded.
6. **Desktop storage path:** `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite` (no beside-executable portable-data mode).
7. **Not published externally** and **no Git metadata** (`is_git_repo = false`).
