# Kerno v0.1.0 — Core Edition Staged Portable Release (Windows x86_64)

**Distribution Form:** **Staged portable Release build** *(not a conventional installer — no `.msi`, `.exe` NSIS setup, `.deb`, or `.dmg` installer is included).*  
**Verified Platform:** **Windows 10 Pro `10.0.19045` (`x86_64`)**  
**Supported (Not Independently Verified Locally):** Windows 11 (`x86_64`)  
**Planned / Pending Native CI Verification:** Linux (`x86_64`), macOS (`arm64` / `x86_64`)  
**Unsupported / Not Included:** Cloud AI services, automatic updaters, bundled GGUF weights, and signed installers.  
**Release Readiness Status:** `CORE_PORTABLE_RELEASE_READY` *(qualified ONLY for staged portable Kerno `0.1.0` `KERNO_CORE` release on Windows 10 Pro `10.0.19045` `x86_64` under approved waiver `WAIVER-P79-010-CORE-L1-v0.1.0`; does **not** qualify Strict Offline or establish complete process-tree airgap compliance. See `docs/evaluation/core_release_authorization_v0.1.0/`.)*

## Core Offline Scope & WebView2 Network Disclosure

1. **No cloud AI dependency:** Kerno Core Offline (`Level 1`) does not depend on cloud inference or external AI services.
2. **Kerno-owned code:** Under tested conditions, `kerno.exe` and `kerno-desktop.exe` import zero Windows networking DLLs and initiated zero external network requests.
3. **WebView2 first-run behavior:** The separately installed **Microsoft Edge WebView2 Runtime (`158.0.4370.33`)** may initiate a first-run external connection from its child `msedgewebview2.exe` process.
4. **Observed destination:** `config.edge.skype.com:443` (`150.171.22.17:443`; an earlier Phase 7.9 Audit first-run session also observed `login.live.com` at `150.171.22.17:443`). Because encrypted TLS payloads were not decrypted or inspected, Kerno makes no claim about what data the third-party runtime transmitted or that the connection is harmless.
5. **Subsequent relaunch:** The tested relaunch of the same WebView2 profile produced zero external connections.
6. **Strict Offline not included:** **Level 2 (`Strict Offline`) is `NOT_IMPLEMENTED` and `NOT_QUALIFIED`** in this release. Gate `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline (`WAIVED_WITH_APPROVED_SCOPE_EXCEPTION` for Level 1 Core Offline portable release only).
7. **Qualified scope only:** Windows 10 Pro `10.0.19045` `x86_64` staged portable release only. Windows 11, Linux, macOS, installers, Strict Offline, and Phase 8 (`Optional Local AI`) are excluded.

## Portable File Layout & Included Artifacts

Keep `kerno-desktop.exe` and `WebView2Loader.dll` together in the same folder when launching the Desktop GUI:

```text
windows/
  kerno-desktop.exe        # 10,220,032 bytes (9.75 MiB) — Tauri 2 + React Desktop GUI
  WebView2Loader.dll       #    160,880 bytes (0.15 MiB) — application-side WebView2 loader DLL
cli/windows-x86_64/
  kerno.exe                #  6,412,288 bytes (6.12 MiB) — standalone Core CLI
SBOM/
  kerno-0.1.0-sbom.cdx.json
LICENSES/
  THIRD_PARTY_LICENSES.md
model-installation/
  MODEL_SETUP_GUIDE.md
RELEASE_NOTES.md
RELEASE_MANIFEST.json
SHA256SUMS.txt
```

## WebView2 Requirement (Two Separate Components)

1. **`WebView2Loader.dll` (bundled here):** Application-side loader library required next to `kerno-desktop.exe`.
2. **Microsoft Edge WebView2 Runtime (installed separately on Windows):** System runtime component required to render the Desktop UI (verified against version `158.0.4370.33`). `WebView2Loader.dll` does **not** replace the WebView2 Runtime.

## Quick Verification

```powershell
Get-FileHash .\windows\kerno-desktop.exe -Algorithm SHA256
Get-FileHash .\windows\WebView2Loader.dll -Algorithm SHA256
Get-FileHash .\cli\windows-x86_64\kerno.exe -Algorithm SHA256
.\cli\windows-x86_64\kerno.exe doctor
```
