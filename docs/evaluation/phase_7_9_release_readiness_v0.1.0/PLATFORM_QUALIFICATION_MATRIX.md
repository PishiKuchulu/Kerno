# Workstream G — Native Platform Qualification Matrix

| Layer | Windows 10 Pro `10.0.19045` x86_64 | Linux x86_64 | macOS (arm64 / x86_64) |
|---|---|---|---|
| **Source-level portability** | Yes (`windows.rs`) | Yes (`linux.rs`) | Yes (`macos.rs`) |
| **Native compilation** | **PASS** (Release + Debug) | `BLOCKED_ENVIRONMENT` (no native runner) | `BLOCKED_ENVIRONMENT` (no native runner) |
| **Unit tests** | **PASS** (`118/118`) | `BLOCKED_ENVIRONMENT` | `BLOCKED_ENVIRONMENT` |
| **Integration tests** | **PASS** (`41` suites) | `BLOCKED_ENVIRONMENT` | `BLOCKED_ENVIRONMENT` |
| **Filesystem / symlink security** | **PASS** (`10/10` + `16/16` + Rust) | `BLOCKED_ENVIRONMENT` | `BLOCKED_ENVIRONMENT` |
| **Native Desktop runtime (GUI)** | **PASS** (WebView2 `158.0.4370.33`) | `BLOCKED_ENVIRONMENT` | `BLOCKED_ENVIRONMENT` |
| **Distributable installer** | Not built (portable staged build only) | `BLOCKED_ENVIRONMENT` | `BLOCKED_ENVIRONMENT` |
| **Actual user-level operation** | **PASS** (portable CLI + Desktop, clean profile) | `BLOCKED_ENVIRONMENT` | `BLOCKED_ENVIRONMENT` |

*WSL check: `wsl -l -q` returned exit code `1` (no Linux distribution installed). No cross-compilation claims are counted as native verification.*

## Handoff Commands for Native Linux / macOS CI Runners
```bash
# On native ubuntu-latest (with webkit2gtk-4.1, libgtk-3-dev, libayatana-appindicator3-dev) or macos-latest:
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cd apps/command-desktop && npm ci && npm run typecheck && npm test && npm run build && cd ../..
cargo build --release --locked -p command-cli -p command-desktop
./target/release/kerno --json doctor
./target/release/kerno --json interpret "Show system information."
# Expected: operating_configuration="kerno_core", core_ready=true, llm_invoked=false, 0 failed tests.
```
