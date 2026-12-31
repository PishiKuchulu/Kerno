# Kerno v0.1.0 — Core Edition Portable Release Notes (Windows x86_64)

## Distribution & Platform Scope
- **Distribution Form:** Staged **portable** Release build (no `.msi`, NSIS, `.deb`, or `.dmg` installer is currently provided).
- **Edition:** `KERNO_CORE` — standalone offline bilingual Core Edition (no bundled GGUF model, no `llama.cpp`, no cloud AI fallback).
- **Verified Platform:** **Windows 10 Pro `10.0.19045` (`x86_64`)** with Microsoft Edge WebView2 Runtime `158.0.4370.33`.
- **Supported (Not Independently Verified Locally):** Windows 11 (`x86_64`).
- **Planned / Pending Native CI Verification:** Linux (`x86_64`) and macOS (`arm64` / `x86_64`).

## Product Identity
- Official product name: **Kerno** (Persian: **کرنو**). Historical names `COMMAND` and `FARMAN` are retained only in internal Cargo crate identifiers (`command-*`) and legacy SQLite migration support.
- Safe, backward-compatible SQLite migration preserves legacy `FARMAN` / `COMMAND` desktop history, preferences, and consumed replay nonces without deleting legacy files or overwriting newer Kerno data.

## Included Portable Binaries (`SHA256SUMS.txt` & `RELEASE_MANIFEST.json`)
- **Kerno Desktop (`windows/kerno-desktop.exe`):** `10,220,032` bytes (`9.75 MiB`), `x86_64` `WINDOWS_GUI`. Must be kept alongside **`windows/WebView2Loader.dll`** (`160,880` bytes / `0.15 MiB`).
- **Kerno CLI (`cli/windows-x86_64/kerno.exe`):** `6,412,288` bytes (`6.12 MiB`), `x86_64` `WINDOWS_CUI`. Shared `CommandApplication` core with `doctor`, `capabilities`, `interpret`, `plan`, `preview`, `execute` (exit codes `0`/`1`/`2`/`3`/`4`), `history`, `model status`/`inspect`, and `config check`.
- **WebView2 Runtime Notice:** `WebView2Loader.dll` is the application-side loader library only; Microsoft Edge WebView2 Runtime must be installed separately on the target Windows host.

## Verified Security & Core Capabilities (Windows 10 Pro `10.0.19045` x86_64)
- `#![forbid(unsafe_code)]`, 19-action `TrustedActionRegistry`, default-deny security policy, single-use SQLite replay nonces, shell-free `SafeProcessRunner`, reversible Windows Recycle Bin deletion.
- Real Windows file and directory symbolic link enforcement verified (`10/10` unmodified audit + `16/16` extended audit + Rust regression tests).
- Sensitive credential requests (e.g., saved Wi-Fi/network passwords) explicitly refused with `0` executable steps; ambiguous Persian compound-verb targets and unsupported sort criteria fail safely.
- Kerno's Rust Core binaries import zero networking DLLs and initiate zero outbound connections under tested conditions. *(Core Offline `Level 1` does not depend on cloud inference or external AI services. However, the separately installed Microsoft Edge WebView2 Runtime `158.0.4370.33` may perform a first-run external connection from its child `msedgewebview2.exe` process: testing observed `config.edge.skype.com:443` at `150.171.22.17:443`, and an earlier Phase 7.9 Audit first-run session observed `login.live.com` at `150.171.22.17:443`. A tested subsequent relaunch of the same profile produced zero external connections. Because encrypted TLS payloads were not inspected, Kerno makes no claim regarding the payload contents or harmlessness of that third-party runtime connection.)*

## Release Authorization & Remaining Boundaries
1. **Approved Level 1 Scope Exception (`WAIVER-P79-010-CORE-L1-v0.1.0`):** Qualified as `CORE_PORTABLE_RELEASE_READY` solely for staged portable Kerno `0.1.0` `KERNO_CORE` on Windows 10 Pro `10.0.19045` `x86_64`. Does **not** qualify Strict Offline or establish complete process-tree airgap compliance.
2. **Strict Offline (`Level 2`) Excluded:** `NOT_IMPLEMENTED` and `NOT_QUALIFIED`; gate `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline (`WAIVED_WITH_APPROVED_SCOPE_EXCEPTION` for Core Offline Level 1 release scope only). OS-level airgap testing has not been executed on this host.
3. **Linux, macOS & Windows 11 Verification:** Not independently verified in this release; native `ubuntu-latest` and `macos-latest` CI runs and Windows 11 testing remain pending.
4. **Conventional Signed Installers:** MSI/NSIS/DEB/DMG packaging and code-signing toolchains are not included.
5. **Optional Local AI (Phase 8):** Not bundled and not started; requires separate authorization plus locally configured `llama-cli` and verified `.gguf` weights.
