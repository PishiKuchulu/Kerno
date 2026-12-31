# R1 Third-Party License Evidence Report

**Gate Reference:** `R1-014`  
**Packaged Location in R1 ZIP:** `LICENSES/THIRD_PARTY_LICENSES.md` + `LICENSES/texts/` (`14` files)  
**Status:** **`PASS`** (with transparent disclosure of `10` published crates.io tarballs omitting a standalone `LICENSE` file; no files fabricated)

---

## 1. Microsoft `WebView2Loader.dll` Upstream Verification

- **Source Package:** `https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3800.47/microsoft.web.webview2.1.0.3800.47.nupkg` (`8,973,762` B, SHA-256 `56c9f26bdd07916a2d1949fb58a5c7e434dfa1173577dca879206050c4e718db`)
- **DLL Match:** `runtimes/win-x64/native/WebView2Loader.dll` (`160,880` B, SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`) — **exact byte-for-byte match (`true`)**
- **Extracted Verbatim License:** `LICENSES/texts/LICENSE-WEBVIEW2-LOADER-MICROSOFT.txt` (`1,487` B, SHA-256 `0af8f1b807512aae39c2ac1aa4d0cae65cabecb6fd554b8439a5162a0d6eca55`, BSD-3-Clause)
- **Raw Log:** [RAW_LOGS/r1_webview2_upstream.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_webview2_upstream.json)

## 2. Verbatim Harvest Coverage (`232 / 242` Upstream Files + `14` Canonical Texts)

- **`232 / 242`** runtime-shipped components had standalone/nested upstream license files present locally (including nested files `libsqlite3-sys/sqlcipher/LICENSE`, `regex-syntax/src/unicode_tables/LICENSE-UNICODE`, `rfd/.../LICENSE`). Every one was copied verbatim into `LICENSES/texts/NOTICES-AND-COPYRIGHTS.txt`.
- **`10`** crates.io packages omit a standalone `LICENSE` file in their published tarball (`alloc-stdlib@0.3.0`, `jsonschema-graph@0.67.0`, `jsonschema-regex@0.67.0`, `jsonschema-value@0.67.0`, `selectors@0.41.0`, `uuid-simd@0.8.0`, `vsimd@0.8.0`, `webview2-com-sys@0.39.1`, `webview2-com@0.39.1`, `winapi-x86_64-pc-windows-gnu@0.4.0`). Each is transparently documented in `R1_THIRD_PARTY_LICENSES.md` with its exact `Cargo.toml` SPDX declaration and repository URL; no upstream file was fabricated, and canonical license texts for every declared SPDX license are bundled in `LICENSES/texts/`.
- **MPL-2.0 Section 3.2 Notices:** Explicit upstream source repository URLs are recorded for `cssparser@0.38.0`, `dtoa-short@0.3.5`, `option-ext@0.2.0`, and `selectors@0.41.0`.
- **Canonical License Texts (`14` files in `LICENSES/texts/`):** `LICENSE-KERNO-MIT.txt`, `LICENSE-MIT.txt`, `LICENSE-APACHE-2.0.txt`, `LICENSE-BSD-3-CLAUSE.txt`, `LICENSE-BSD-2-CLAUSE.txt`, `LICENSE-ISC.txt`, `LICENSE-MPL-2.0.txt`, `LICENSE-UNICODE-3.0.txt`, `LICENSE-ZLIB.txt`, `LICENSE-UNLICENSE.txt`, `LICENSE-MIT-0.txt`, `LICENSE-CC0-1.0.txt`, `LICENSE-WEBVIEW2-LOADER-MICROSOFT.txt`, `NOTICES-AND-COPYRIGHTS.txt` (exact per-file sources & SHA-256 recorded in `RAW_LOGS/r1_license_audit.json`).
