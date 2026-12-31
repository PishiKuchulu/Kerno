# Phase 7.9 — Reproducibility Record

## Host & Toolchain
- **OS:** Windows 10 Pro `10.0.19045` (`x86_64`, NTFS)
- **WebView2 Runtime:** `158.0.4370.33` (`HKLM:\...\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`)
- **Rust / Cargo:** `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- **Node.js:** `v26.13.1`
- **GNU Toolchain:** `C:\Users\Farzad\tools\mingw64\bin\objdump.exe` / MinGW-w64 GCC `16.2.0`
- **Developer Mode:** `AllowDevelopmentWithoutDevLicense = 1` (pre-existing; unchanged)
- **Admin Elevation:** `False`
- **Git Provenance:** Non-Git workspace (`is_git_repo = false`); traceability via SHA-256 baseline (`RAW_LOGS/p79_preservation_before.json`).

## Executed Commands & Exit Codes

| Command | Working Dir | Exit Code | Result / Log |
|---|---|---:|---|
| `python .../run_p79_static_and_binary_audit.py` | Repo root | `0` | `501` files hashed, PE/manifest/supply-chain audit (`RAW_LOGS/p79_static_and_binary_audit.json`) |
| `python .../run_p79_cli_profile_offline.py` | Repo root | `0` | Portable CLI exit codes `0/1/2/3/4`, isolation `4 vs 0`, 240 offline cmds (`RAW_LOGS/p79_cli_profile_offline.json`) |
| `powershell -File .../run_p79_desktop_audit.ps1` | Repo root | `0` | Portable Desktop UIA, EN↔FA RTL, WebView2, relaunch, telemetry (`RAW_LOGS/p79_desktop_audit.json`) |
| `cargo fmt --all -- --check` | Repo root | `0` | Clean |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | Repo root (`CARGO_TARGET_DIR=%TEMP%\KernoPhase79VerifyTarget`) | `0` | Clean (`RAW_LOGS/p79_clippy.txt`) |
| `cargo test --workspace --offline` | Repo root (`CARGO_TARGET_DIR=%TEMP%\KernoPhase79VerifyTarget`) | `0` | `41` suites, `118/118` passed (`RAW_LOGS/p79_cargo_test.txt`) |
| `cargo build --release --offline -p command-cli -p command-desktop` | Repo root (`CARGO_TARGET_DIR=%TEMP%\KernoPhase79VerifyTarget`) | `0` | 1 known MinGW `.rsrc` warning (`RAW_LOGS/p79_release_build.txt`), 5-byte COFF header diff (`RAW_LOGS/p79_repro_diff.json`) |
| `npm.cmd run typecheck` & `npm.cmd test` | `apps/command-desktop` | `0` / `0` | `tsc` clean, Vitest `5/5` |
| `python docs/evaluation/phase7_6_final_core_verification_v0.3.2/run_windows_symlink_audit.py` | Repo root | `0` | **`10/10 PASS`** (`RAW_LOGS/p79_symlink_orig.txt`) |
| `python docs/evaluation/phase_7_8_closeout_v0.1.0/run_extended_symlink_audit.py` | Repo root | `0` | **`16/16 PASS`**, `all_intact = true` (`RAW_LOGS/p79_symlink_ext.txt`) |
