# Kerno v0.1.0 — Core Edition Portable Release (Windows x64 — R1)

**Product:** Kerno (کرنو) — Offline-First Bilingual Natural-Language Command Assistant  
**Version:** `0.1.0` | **Edition:** `KERNO_CORE` | **Release Revision:** `R1` (hygiene & documentation remediation)  
**Distribution Form:** Portable Windows ZIP (**NOT** a conventional `.msi`, NSIS, `.deb`, or `.dmg` installer)  
**Qualified Platform:** **Windows 10 Pro `10.0.19045` (`x86_64`) ONLY**  
**Offline Policy Level:** Level 1 — Core Offline (`WAIVER-P79-010-CORE-L1-v0.1.0`; Strict Offline is `NOT_IMPLEMENTED` / `NOT_QUALIFIED`)

---

## Package Structure

Keep `windows/WebView2Loader.dll` beside `windows/kerno-desktop.exe`. Every file referenced by this documentation is included in this archive:

```text
Kerno-0.1.0-KERNO_CORE-Windows-x64-R1/
  windows/
    kerno-desktop.exe                     # Native Desktop GUI (Tauri 2 + React)
    WebView2Loader.dll                    # Microsoft WebView2 loader DLL (1.0.3800.47, BSD-3-Clause)
  cli/windows-x86_64/
    kerno.exe                             # Standalone Core CLI
  README.md                               # This overview
  INSTALLATION.md                         # Setup, storage, verification, and troubleshooting
  RELEASE_NOTES.md                        # R1 changes, hashes, and release boundaries
  FIRST_RUN_EN_FA.md                      # Concise English & Persian first-run guide
  R1_PACKAGE_SHA256SUMS.txt               # SHA-256 checksums for every file in this archive
  LICENSES/
    THIRD_PARTY_LICENSES.md               # Complete runtime vs build/dev license inventory
    texts/                                # Full verbatim license texts & Microsoft/upstream notices
  SBOM/
    kerno-0.1.0-r1-windows-x64.cdx.json   # Target-specific CycloneDX 1.5 SBOM with dependency graph
```

---

## Quick Start

1. Extract the entire ZIP archive to a user-owned folder (for example, `C:\Users\<You>\Apps\Kerno\`).
2. Verify extracted files offline against `R1_PACKAGE_SHA256SUMS.txt` (see `INSTALLATION.md`).
3. Launch Desktop GUI: `.\windows\kerno-desktop.exe` (requires Microsoft Edge WebView2 Runtime installed separately on Windows).
4. Run CLI: `.\cli\windows-x86_64\kerno.exe --help` or `.\cli\windows-x86_64\kerno.exe doctor`.

---

## Platform Scope & Excluded Capabilities

- **Qualified & Verified:** **Windows 10 Pro `10.0.19045` (`x86_64`)** (with Microsoft Edge WebView2 Runtime `158.0.4370.33`).
- **Not Qualified / Excluded:** Windows 11, Linux, macOS, signed installers, cloud AI services, automatic updaters, and any local LLM / GGUF runtime integration (not part of this release).
- **Strict Offline (`Level 2`):** **`NOT_IMPLEMENTED`** and **`NOT_QUALIFIED`**. Gate `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline (`WAIVED_WITH_APPROVED_SCOPE_EXCEPTION` for Level 1 Core Offline portable release on Windows 10 Pro `10.0.19045` `x86_64` only).

---

## Core Offline Scope & WebView2 Network Disclosure

1. **No cloud AI dependency:** Kerno Core Offline (`Level 1`) operates without cloud inference, external AI services, accounts, or API keys.
2. **Kerno-owned binaries:** Under tested conditions, `kerno.exe` and `kerno-desktop.exe` import zero Windows networking DLLs and initiated zero external network requests.
3. **WebView2 Runtime (separate OS component):** `windows/WebView2Loader.dll` is only the application-side loader library; it does **not** replace Microsoft Edge WebView2 Runtime. On first run with a fresh profile, the separately installed WebView2 Runtime (`158.0.4370.33`) may initiate an external connection from its child `msedgewebview2.exe` process. Testing observed **`config.edge.skype.com:443`** (`150.171.22.17:443`; an earlier first-run session also observed `login.live.com` at `150.171.22.17:443`). Because encrypted TLS payloads were not inspected, Kerno makes no claim about the payload contents or harmlessness of that third-party runtime connection.
4. **Tested relaunch:** Subsequent tested relaunch of the same WebView2 profile produced zero external connections.
5. **No airgap claim:** Complete process-tree network isolation is **not** claimed in this release.

---

## Actual Data Storage Locations

This release does **not** implement a beside-executable portable-data mode:

- **Desktop SQLite database** (history, preferences, replay nonces): `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`
- **Desktop WebView2 profile:** `%LOCALAPPDATA%\local.kerno.desktop\EBWebView` (overrideable via `WEBVIEW2_USER_DATA_FOLDER`)
- **CLI SQLite audit database:** `.\kerno_audit.sqlite` in the current working directory (overrideable via `--config <file.toml>`, or bypassed via `kerno execute --ephemeral`)
