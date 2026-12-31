# Workstream H — Final Core Edition Security & Supply Chain Review

## 1. Supply Chain Review (`Cargo.lock` & Workspace Config)
- **Total locked Cargo packages:** `484`
- **Workspace build scripts:** `apps/command-desktop/src-tauri/build.rs` only (`tauri_build::build()`)
- **Direct HTTP client crates in Kerno crates:** **None** (`reqwest 0.13.5` and `hyper 1.13.1` are transitive dependencies of `tauri 2.13.1`)
- **Updater / auto-downloader crates:** **None** (`has_updater_crate = false`)
- **Key native / system crates:** `libsqlite3-sys 0.30.1`, `rusqlite 0.32.1`, `sysinfo 0.36.1`, `trash 5.4.2`, `tauri 2.13.1`, `tauri-plugin-dialog 2.9.0`, `tauri-plugin-fs 2.8.0`, `webview2-com 0.39.1`, `webview2-com-sys 0.39.1`, `embed-resource 3.0.12`, `tauri-winres 0.3.7`
- **Vulnerability scanner note:** `cargo-audit` is **not** installed locally; per audit rules no scanner or network download was installed.

## 2. Desktop Tauri 2 Least-Privilege Configuration
- `withGlobalTauri`: **`false`**
- `capabilities/default.json` permissions: **`["core:default", "dialog:allow-open"]` only** — NO shell plugin, NO unrestricted filesystem plugin, NO HTTP plugin.
- Strict CSP (`tauri.conf.json`): `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`
- Zero internal-governance runtime contamination (`governance_hits = []`), zero `.gguf`/model files (`gguf_or_model_files = []`), zero hardcoded API keys/tokens in binaries.

## 3. Re-Executed Security Regressions (Phase 7.9)

| Security Test / Audit | Observed Result | Raw Log |
|---|---|---|
| **Unmodified Windows Symbolic Link Audit (`run_windows_symlink_audit.py`)** | **`10 / 10 PASS`** (`SYM_ORIG_EXIT=0`) | [p79_symlink_orig.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_symlink_orig.txt) |
| **Extended Windows Symbolic Link Audit (`run_extended_symlink_audit.py`)** | **`16 / 16 PASS`**, `outside_integrity.all_intact = true` (`SYM_EXT_EXIT=0`) | [p79_symlink_ext.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_symlink_ext.txt) |
| **Full Offline Rust Workspace Suite (`cargo test --workspace --offline`)** | **`41` suites, `118 passed; 0 failed; 0 ignored`** (incl. `execution_security`, `security_invariants`, `phase7_5_security_hardening`, `phase7_6_residual_verification`, `phase7_7_intelligence_remediation`, `phase7_8_residual_closeout`) | [p79_cargo_test.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_cargo_test.txt) |
| **Binary PE Hardening (ASLR + DEP/NX)** | Enabled on `kerno.exe`, `kerno-desktop.exe`, and `WebView2Loader.dll` | [p79_static_and_binary_audit.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_static_and_binary_audit.json) |
| **Unexpected Shell Execution** | `0` unexpected shell children across CLI & Desktop audits; `0` networking DLLs imported | [p79_cli_profile_offline.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_cli_profile_offline.json), [p79_desktop_audit.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_desktop_audit.json) |
| **LLM Execution in Core Mode** | `llm_invoked = false` across all observed CLI & Desktop runs | Same |

## Minor Future Hardening Recommendations (Non-Blocking)
1. Add `#[serde(deny_unknown_fields)]` to `StorageConfig` (and sibling TOML sections) so typos like `database_path` fail loudly rather than falling back to defaults.
2. Run `cargo audit` / `cargo deny` on a CI runner with advisory DB access.
3. Map `"current working directory"` (`CHL-EN-037`) to `system.info(CurrentDirectory)`.
