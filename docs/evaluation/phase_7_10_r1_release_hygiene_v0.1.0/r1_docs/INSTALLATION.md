# Kerno v0.1.0 (`KERNO_CORE`, Windows x64 — R1) — Installation & Setup Guide

**Distribution Form:** Portable Windows ZIP (**NOT** an installer)  
**Qualified Platform:** **Windows 10 Pro `10.0.19045` (`x86_64`) ONLY**  
**Approved Exception:** `WAIVER-P79-010-CORE-L1-v0.1.0` (Level 1 Core Offline only)

---

## 1. System Requirements & Scope

| Item | Requirement / Status |
|---|---|
| **Qualified Operating System** | **Windows 10 Pro `10.0.19045` (`x86_64`)** (verified with Microsoft Edge WebView2 Runtime `158.0.4370.33`) |
| **Other Operating Systems** | Windows 11, Linux, and macOS are **NOT** qualified in this release. |
| **Installers** | None — portable ZIP only (no MSI, NSIS, DEB, or DMG installer). |
| **Desktop WebView2 Runtime** | Required separately on Windows to render the Desktop GUI. `windows\WebView2Loader.dll` (`1.0.3800.47`, included here) is **only** the loader library and does **not** replace the WebView2 Runtime. |
| **Cloud / AI Services** | Not required and not used by Kerno Core Offline. No local LLM / GGUF runtime is included or required in this release. |
| **Strict Offline (`Level 2`)** | **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`** (`P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline). |

---

## 2. Extract & Verify Package Integrity

1. Extract the entire `Kerno-0.1.0-KERNO_CORE-Windows-x64-R1.zip` archive into a user-owned folder (e.g., `C:\Users\<You>\Apps\Kerno\`).
2. Keep the folder structure intact — **do not move `kerno-desktop.exe` away from `WebView2Loader.dll`**.
3. Open PowerShell inside the extracted `Kerno-0.1.0-KERNO_CORE-Windows-x64-R1\` directory and verify every packaged file against `R1_PACKAGE_SHA256SUMS.txt`:

```powershell
Get-Content .\R1_PACKAGE_SHA256SUMS.txt | ForEach-Object {
    $expected, $relPath = $_ -split '\s+', 2
    $actual = (Get-FileHash -Path $relPath -Algorithm SHA256).Hash.ToLower()
    if ($actual -eq $expected) { "OK        $relPath" } else { "MISMATCH  $relPath" }
}
```

---

## 3. Running Kerno Desktop

```powershell
.\windows\kerno-desktop.exe
```

- `windows\WebView2Loader.dll` must remain in the same `windows\` folder as `kerno-desktop.exe`.
- Requires Microsoft Edge WebView2 Runtime to be installed on the host.
- Interface supports English (`LTR`) and Persian (`RTL`), switchable from the top bar.

### First-Run WebView2 Network Disclosure

- Kerno Core does **not** depend on cloud inference or external AI services.
- Under tested conditions, `kerno.exe` and `kerno-desktop.exe` import zero Windows networking DLLs and initiated zero external requests.
- On a fresh WebView2 profile, the separately installed **Microsoft Edge WebView2 Runtime (`158.0.4370.33`)** may initiate an external connection from its child `msedgewebview2.exe` process. Testing observed **`config.edge.skype.com:443`** (`150.171.22.17:443`; an earlier first-run session also observed `login.live.com` at `150.171.22.17:443`). Because encrypted TLS payloads were not inspected, Kerno makes no claim about what data that third-party runtime transmitted or that the connection is harmless.
- A tested subsequent relaunch of the same profile produced zero external connections.

---

## 4. Running Kerno CLI

```powershell
.\cli\windows-x86_64\kerno.exe --help
.\cli\windows-x86_64\kerno.exe --version
.\cli\windows-x86_64\kerno.exe doctor
.\cli\windows-x86_64\kerno.exe capabilities
.\cli\windows-x86_64\kerno.exe interpret "Show system information"
.\cli\windows-x86_64\kerno.exe preview "Delete test.txt"
.\cli\windows-x86_64\kerno.exe execute --ephemeral "Show system information"
```

Optionally add the extracted `cli\windows-x86_64\` directory to your user `PATH`.

Documented CLI exit codes:
- `0` — Success (diagnostic, preview, or authorized read-only action succeeded)
- `1` — General, input, configuration, storage, or runtime error
- `2` — Security policy violation or replay/digest rejection
- `3` — Explicit interactive user approval required (refused safely in non-interactive mode)
- `4` — Clarification required (ambiguous or incomplete request)

---

## 5. Data Storage Locations (Actual Behavior)

This build does **not** store Desktop data beside the executable:

| Component | Actual Location |
|---|---|
| Desktop SQLite history, preferences & nonces | `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite` |
| Desktop WebView2 browser profile | `%LOCALAPPDATA%\local.kerno.desktop\EBWebView` (overrideable via `WEBVIEW2_USER_DATA_FOLDER`) |
| CLI SQLite audit database | `.\kerno_audit.sqlite` in the current working directory (overrideable via `--config <file.toml>`, or bypassed via `execute --ephemeral`) |

When Kerno Desktop starts on a host with legacy `FARMAN` or `COMMAND` databases (`%APPDATA%\local.farman.desktop\farman_desktop.sqlite` or `%APPDATA%\local.command.desktop\command_desktop.sqlite`), it migrates them non-destructively without deleting legacy files or overwriting an existing Kerno database.

---

## 6. Removal / Uninstallation

1. Delete the extracted `Kerno-0.1.0-KERNO_CORE-Windows-x64-R1\` directory (and remove `cli\windows-x86_64\` from `PATH` if added).
2. Optionally delete `%APPDATA%\local.kerno.desktop\`, `%LOCALAPPDATA%\local.kerno.desktop\`, and any local `kerno_audit.sqlite` files created by the CLI.
3. Kerno installs no background Windows services, kernel drivers, or scheduled tasks.

---

## 7. Included Compliance & Supply-Chain Metadata

- `LICENSES/THIRD_PARTY_LICENSES.md` — runtime vs build/dev dependency license inventory.
- `LICENSES/texts/` — full verbatim license texts (including Microsoft's `LICENSE-WEBVIEW2-LOADER-MICROSOFT.txt` and `NOTICES-AND-COPYRIGHTS.txt`).
- `SBOM/kerno-0.1.0-r1-windows-x64.cdx.json` — target-specific CycloneDX 1.5 SBOM with full dependency graph, validated against the official CycloneDX 1.5 JSON Schema.

---

## 8. Troubleshooting

- **`WebView2Loader.dll was not found`:** Confirm `WebView2Loader.dll` is in the exact same `windows\` folder as `kerno-desktop.exe`.
- **Desktop window fails to render:** Confirm Microsoft Edge WebView2 Runtime is installed on Windows.
- **Exit code `3` on `kerno execute`:** Normal fail-closed behavior — non-interactive CLI refuses confirmation-required or destructive actions instead of silently executing them.
- **ElevationRequired error:** Kerno never invokes automatic elevation (`runas`/UAC).
