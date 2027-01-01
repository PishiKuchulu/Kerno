# Kerno Installation & Setup Guide

**Version:** `0.1.0`  
**Edition:** `KERNO_CORE` (Standalone Portable Release Build)  
**Product:** Kerno — Universal Natural Language Command Intelligence (*"Talk naturally. Let your system act."*)

> **Release & Packaging Notice (`v0.1.0`):** Kerno is currently distributed as a **staged portable Windows release build** — no conventional `.msi`, NSIS, `.deb`, or `.dmg` installer is currently available. Verified on **Windows 10 Pro `10.0.19045` (`x86_64`)**.

---

## 1. Platform Support Matrix & System Requirements

| Platform | Status | Notes |
|---|---|---|
| **Windows 10 Pro `10.0.19045` (`x86_64`)** | **Verified** | Portable CLI and Desktop GUI runtime-verified offline (with Microsoft Edge WebView2 Runtime `158.0.4370.33`). |
| **Windows 11 (`x86_64`)** | **Supported (Not Independently Verified Locally)** | Same `x86_64` target and WebView2 Runtime; not tested on a Windows 11 host in this audit. |
| **Linux (`x86_64`)** | **Planned / Pending Native CI Verification** | `linux.rs` adapter implemented; requires native runner with WebKit2GTK for Desktop GUI. |
| **macOS (`arm64` / `x86_64`)** | **Planned / Pending Native CI Verification** | `macos.rs` adapter implemented; requires native macOS CI runner. |
| **Cloud AI / Signed Installers** | **Unsupported / Not Included** | No cloud AI fallback; no MSI/NSIS/DEB/DMG installer bundle included. |

- **Offline Core Operation:** Deterministic NLP, semantic intent matching, security policy enforcement, execution coordination, desktop UI, and SQLite audit history operate without cloud services or local AI models.
- **Core Offline Scope & WebView2 Network Disclosure (`Level 1` — `WAIVER-P79-010-CORE-L1-v0.1.0`):**
  - Core Offline does **not** depend on cloud inference or external AI services.
  - Under tested conditions, Kerno-owned core code (`kerno.exe`, `kerno-desktop.exe`) imports zero Windows networking DLLs and initiated zero external network requests.
  - Microsoft Edge WebView2 Runtime (`158.0.4370.33`) may perform a first-run external connection from its child `msedgewebview2.exe` process. Testing observed `config.edge.skype.com:443` (`150.171.22.17:443`; an earlier Phase 7.9 Audit first-run session also observed `login.live.com` at `150.171.22.17:443`). Because encrypted TLS payloads were not inspected, Kerno makes no claim about what data that third-party runtime transmitted or that the connection is harmless.
  - The tested subsequent relaunch of the same WebView2 profile produced zero external connections.
  - **Strict Offline (`Level 2`) is NOT part of this release** (`NOT_IMPLEMENTED` / `NOT_QUALIFIED`; `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline).
  - This release is qualified **only** for staged portable Kerno `0.1.0` `KERNO_CORE` on **Windows 10 Pro `10.0.19045` (`x86_64`)**.
- **WebView2 Desktop Requirement:**
  - **Microsoft Edge WebView2 Runtime**: Separately installed Windows system runtime component required to render the Desktop UI.
  - No separate `WebView2Loader.dll` is needed or bundled: in the portable MSVC build the WebView2 loader is statically linked into `kerno-desktop.exe` (verified — the published binary has no `WebView2Loader.dll` import). Only some source builds (e.g. GNU toolchain) produce a standalone `WebView2Loader.dll`; if your build produces one, keep it in the same folder as `kerno-desktop.exe`.
- **Optional Local AI (Not Bundled):** A user-provided `llama.cpp` CPU binary (`llama-cli` / `llama-completion`) and verified `.gguf` model weights (~1–2 GB RAM minimum for 0.5B–1.5B `Q4_K_M` models). Not required for `KERNO_CORE`.
- **Source Build Toolchain (optional):** Stable Rust (`>= 1.85`), Cargo, and Node.js `>= 22`.

---

## 2. Windows Portable Installation (`release/`)

### Option A — From Staged Portable Bundle (`release/`)

1. Verify artifact integrity against `release/SHA256SUMS.txt` and `release/RELEASE_MANIFEST.json`:
   ```powershell
   Get-FileHash .\release\windows\kerno-desktop.exe -Algorithm SHA256
   Get-FileHash .\release\cli\windows-x86_64\kerno.exe -Algorithm SHA256
   ```
   Confirm both digests match `release/SHA256SUMS.txt` and `release/RELEASE_MANIFEST.json`.
2. Copy the files into a user-owned directory:
   ```text
   %LOCALAPPDATA%\Kerno\
     kerno-desktop.exe
     kerno.exe
   ```
   Optionally add `%LOCALAPPDATA%\Kerno\` to your user `PATH` for CLI access.
3. Ensure **Microsoft Edge WebView2 Runtime** is installed on the host (if launching the Desktop GUI).
4. Launch Desktop GUI or verify CLI offline:
   ```powershell
   .\kerno-desktop.exe
   .\kerno.exe doctor
   .\kerno.exe capabilities
   ```

### Option B — Building From Source

```powershell
cd apps/command-desktop
npm install
npm run build
cd ../..
cargo build --workspace --release --locked
.\target\release\kerno-desktop.exe
.\target\release\kerno.exe doctor
```

*(Note: The MSVC build statically links the WebView2 loader, so no `WebView2Loader.dll` is produced or needed. If your toolchain does produce `target\release\WebView2Loader.dll`, keep it alongside `kerno-desktop.exe` when copying the built Desktop binary elsewhere.)*

---

## 3. Legacy Data Migration (FARMAN / COMMAND -> Kerno)

When launching **Kerno Desktop** on a system with existing legacy history or preferences:
- Kerno automatically checks `%APPDATA%\local.farman.desktop\farman_desktop.sqlite` (and `local.command.desktop\command_desktop.sqlite`) before creating `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`.
- The legacy database is validated via `PRAGMA integrity_check`, staged atomically via a temporary `.migrating.tmp` file, and upgraded cleanly — **never overwriting an existing Kerno database and never deleting legacy files**.
- Migration status is visible in **Diagnostics -> Legacy Data Migration Status**.

---

## 4. Linux & macOS Installation (From Source — Pending Native CI Verification)

```bash
cd apps/command-desktop && npm ci && npm run build && cd ../..
cargo test --workspace --locked
cargo build --workspace --release --locked
./target/release/kerno doctor
```

---

## 5. Local Model Setup (Optional Offline GGUF)

Kerno **never** downloads model weights silently or sends user prompts to external cloud APIs. See [docs/MODEL_GUIDE.md](MODEL_GUIDE.md) and `release/model-installation/MODEL_SETUP_GUIDE.md` for explicit offline model import, SHA-256 verification, and `llama.cpp` configuration.

---

## 6. Updating & Uninstallation

- **Updating:** Replace `kerno-desktop.exe` and `kerno.exe` (or rebuild from source) after verifying the new `SHA256SUMS.txt` and `RELEASE_MANIFEST.json`. Existing SQLite databases (`kerno_desktop.sqlite` / `kerno_audit.sqlite`) migrate safely forward without overwriting history.
- **Uninstallation:**
  1. Remove `kerno-desktop.exe` and `kerno.exe` from their installation folder (and remove from `PATH` if added).
  2. Optionally remove `%APPDATA%\local.kerno.desktop\`, local `.toml` configs, and locally imported weights under `models/weights/`.
  3. Kerno installs no background services, no kernel drivers, and no scheduled elevation hooks.

---

## 7. Troubleshooting

- **`WebView2Loader.dll was not found`:** The portable MSVC build does not need this DLL (the loader is statically linked). This error can only occur with a source build that produced a standalone `WebView2Loader.dll` — in that case copy it into the exact same directory as `kerno-desktop.exe`. If the Desktop window does not open, first verify the Microsoft Edge WebView2 Runtime is installed.
- **`Model State: NotInstalled`:** Expected on a clean install until a verified `.gguf` model and manifest entry are configured. Deterministic Persian/English NLP, semantic routing, previews, and read-only OS inspection remain functional offline.
- **Exit code `3` on `kerno execute`:** Normal fail-closed security behavior — non-interactive CLI refuses confirmation-required or destructive actions instead of silently executing them.
- **Package manager returns `ElevationRequired`:** Kerno never invokes `sudo`, `pkexec`, `runas`, or UAC elevation automatically. Run the native package manager explicitly yourself if administrative privileges are required.
