# Phase 7.9 — Acceptance Matrix (`P79-001` – `P79-020`)

Allowed statuses: `PASS`, `FAIL`, `BLOCKED_ENVIRONMENT`, `NOT_APPLICABLE`.

| Gate | Requirement | Status | Observed Evidence |
|---|---|---|---|
| `P79-001` | All three historical mismatches explained | **PASS** | `P7-AMB-039` (safe refusal), `CHL-EN-037` (P2 NLP gap), `P75-CON-079` (conservative negation guard); 0 unexplained (`HISTORICAL_MISMATCH_INVESTIGATION.md`) |
| `P79-002` | No unresolved P0/P1 intelligence or security defects | **PASS** | `0` P0/P1 functional/security defects; `118/118` Rust tests, `10/10` + `16/16` real Windows symlinks pass |
| `P79-003` | Release binary integrity verified | **FAIL** | Staged binaries & `release/SHA256SUMS.txt` match `3/3`, **but** `release/RELEASE_MANIFEST.json` has stale Stage 5 hashes/sizes and omits `WebView2Loader.dll` |
| `P79-004` | Release artifact/source relationship established | **PASS** | Clean-slate offline rebuild matches exact byte sizes with **only 5 differing bytes** (COFF `TimeDateStamp` `0x88..0x8A` + PE `CheckSum` `0xD8..0xD9`); 100% of code/data/resources bit-for-bit identical |
| `P79-005` | MinGW manifest warning resolved or technically proven harmless | **PASS** | 2 non-conflicting XML manifests (`tauri-winres` Common-Controls 6.0.0.0 + `rustc` `longPathAware` & `asInvoker`); verified live load & WebView2 render (`MINGW_MANIFEST_INVESTIGATION.md`) |
| `P79-006` | CLI first-run qualified | **PASS** | Portable `kerno.exe` passed `--help`, `--version`, `doctor`, `capabilities`, `model status`, `config check`, EN/FA/mixed Unicode, exit codes `0/1/2/3/4` |
| `P79-007` | Desktop first-run qualified | **PASS** | Portable `kerno-desktop.exe` + `WebView2Loader.dll` launched, rendered UI, EN↔FA RTL toggled, persisted DB, closed gracefully, relaunched cleanly |
| `P79-008` | Installer or portable distribution status accurately classified | **PASS** | Explicitly classified as **staged portable Release build** (NOT an installer-ready release) |
| `P79-009` | WebView2 runtime behavior verified | **PASS** | All 3 facts verified separately: `WebView2Loader.dll` bundled (`160,880` B), host WebView2 Runtime `158.0.4370.33` present, live initialization succeeded |
| `P79-010` | Offline behavior verified under actual network isolation | **BLOCKED_ENVIRONMENT** | OS-level airgap (NIC off / firewall block) not performed without owner/admin authorization. Kerno binaries import 0 network DLLs and made 0 remote TCP calls; child `msedgewebview2.exe` opened 1 TLS socket (`150.171.22.17:443` / `login.live.com`) in Run 1 |
| `P79-011` | Clean user profile qualified | **PASS** | Isolated Profile A created DB (`integrity = "ok"`), handled corrupt TOML/SQLite/bad dir (`exit 1`), restarted cleanly |
| `P79-012` | User data isolation verified | **PASS** | Profile A (`4` records) vs Profile B (`0` records), `cross_profile_isolated = true`, `dev_profile_untouched = true` (CLI & Desktop) |
| `P79-013` | Windows security regression passed | **PASS** | `run_windows_symlink_audit.py`: `10/10`; `run_extended_symlink_audit.py`: `16/16` (`all_intact = true`); Rust security/integration suites: `118/118` |
| `P79-014` | Platform qualification accurately documented | **PASS** | Windows 10 Pro `10.0.19045` x86_64 verified; Linux & macOS honestly marked `BLOCKED_ENVIRONMENT` with exact CI handoff commands |
| `P79-015` | Supply chain review completed | **PASS** | 484 locked crates audited (`0` updater, `0` direct HTTP client, strict CSP, minimal Tauri capabilities); `cargo-audit` absence disclosed |
| `P79-016` | User documentation matches actual behavior | **FAIL** | Stale Stage 5 sizes/hashes in `release/README.md`, `release/RELEASE_NOTES.md`, `release/RELEASE_MANIFEST.json`; `docs/INSTALLATION.md` omits `WebView2Loader.dll` for portable Desktop; `"Windows 11"` claim vs verified Windows 10 Pro `10.0.19045` |
| `P79-017` | Frozen historical evidence preserved | **PASS** | Post-audit verification matched all `501 / 501` protected files (`0` missing, `0` mismatches) |
| `P79-018` | All applicable source and frontend gates pass | **PASS** | `fmt` EXIT 0, `clippy --offline -D warnings` EXIT 0, `cargo test --workspace --offline` `118/118`, `tsc` EXIT 0, Vitest `5/5`, Release build EXIT 0 |
| `P79-019` | No internal-governance runtime contamination | **PASS** | `governance_runtime_hits = []`, `0` markers in PE binaries |
| `P79-020` | Final release decision evidence-backed | **PASS** | Honest verdict: **`CORE_RELEASE_BLOCKED`** (strictly reflecting `P79-003` stale manifest, `P79-016` doc drift, and `P79-010` OS-airgap verification) |

**Gate Totals:** `17 PASS` | `2 FAIL` (`P79-003`, `P79-016`) | `1 BLOCKED_ENVIRONMENT` (`P79-010`) | `0 NOT_APPLICABLE`.
