# Post-Cleanup Build & Test Validation (`cleanup_v0.1.0`)

All Rust validations executed **strictly offline** (`--offline`) using the existing `Cargo.lock` inside an isolated temporary `CARGO_TARGET_DIR` (`%TEMP%\KernoCleanupVerifyTarget`), which was deleted afterward (`VERIFY_TARGET_EXISTS=False`).

| Command | Exit Code | Result |
|---|---:|---|
| `cargo metadata --locked --offline --format-version 1` | `0` | **PASS** — lockfile & dependency graph intact offline |
| `cargo fmt --all -- --check` | `0` | **PASS** — zero formatting diffs |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | `0` | **PASS** — zero warnings/errors |
| `cargo test --workspace --offline` | `0` | **PASS** — **`41` suites, `118 passed; 0 failed; 0 ignored`** ([cargo_test_post_cleanup.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/cleanup_v0.1.0/cargo_test_post_cleanup.txt)) |
| `cargo build --release --offline -p command-cli -p command-desktop` | `0` | **PASS** — clean-slate offline release rebuild succeeded |
| `npm.cmd run typecheck` (`apps/command-desktop`) | `0` | **PASS** — `tsc --noEmit` clean |
| `npm.cmd test` (`apps/command-desktop`) | `0` | **PASS** — Vitest `1/1` file, **`5/5` tests passed** |
| `release/cli/windows-x86_64/kerno.exe --json doctor` | `0` | **PASS** — `Kerno`, `kerno_core`, `core_ready=true`, `model_state=not_installed` |
| `release/cli/windows-x86_64/kerno.exe --json interpret "Show system information."` | `0` | **PASS** — `fast_nlp`, `interpreted`, `system.info`, `llm_invoked=false` |

## Limitations / Notes
- Pre-existing MinGW-w64 `ld.exe` warning `.rsrc merge failure: multiple non-default manifests` on `command-desktop` remains non-blocking.
- Clean-slate `cargo build --release --offline` was run after a server restart; both binaries built with identical byte sizes (`6,412,288` B and `10,220,032` B) without modifying staged `release/` binaries.
