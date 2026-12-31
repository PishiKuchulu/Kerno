# Workstream D — Core Edition Installation & First-Run Qualification

## Distribution Classification
**Kerno `v0.1.0` is a STAGED PORTABLE RELEASE BUILD — NOT a conventional installer-ready release.**
- No `.msi`, `.exe` NSIS setup, `.deb`, `.rpm`, or `.dmg` installer exists in this repository.
- No third-party packaging tools were downloaded or installed during Phase 7.9.
- Minimal supported packaging path when authorized later: Tauri 2 bundler (`wix` / `nsis` on Windows, `deb`/`appimage` on Linux, `dmg` on macOS).

---

## 1. Portable CLI Qualification (`%TEMP%\KernoPhase79Portable\cli\kerno.exe`)
Executed with minimal `PATH=C:\Windows\System32`, isolated `USERPROFILE`/`APPDATA`/`LOCALAPPDATA`, and zero source-tree access:
- `--help`: exit `0`
- `--version`: exit `0` (`kerno 0.1.0`)
- `--json doctor`: exit `0` (`operating_configuration = "kerno_core"`, `core_ready = true`, `model_state = "not_installed"`, `offline_only = true`)
- `--json capabilities`: exit `0`
- `model status`: exit `0`
- `config check`: exit `0`
- Unicode English, Persian, and mixed-language `interpret` & `preview`: ALL exit `0`, `llm_invoked = false`
- Exit code contract: `0` (read-only execute), `1` (corrupt TOML, corrupt SQLite, blocked DB dir), `2` (protected path violation), `3` (destructive refusal), `4` (ambiguous clarification)
- Persistence & graceful exit: Profile A SQLite DB created cleanly (`PRAGMA integrity_check = "ok"`), Profile B isolated (`0` records vs `4`), developer profile untouched.

---

## 2. Portable Desktop Qualification (`%TEMP%\KernoPhase79Portable\desktop\`)
Executed with ONLY `kerno-desktop.exe` + `WebView2Loader.dll` staged outside the source tree under isolated Profile A:
- Clean first launch: `launched = true`, `window_found = true`, `window_title = "Kerno"`
- UI rendered inside WebView2: `core_ready_visible = true`, `optional_ai_not_installed_visible = true`
- Bilingual toggle (EN LTR ↔ FA RTL): `persian_switch_ok = true`, `english_restore_ok = true` (`task-2584`)
- Persistence & SQLite DB: `profile_db_exists = true`, `profile_db_integrity = "ok"`, `dev_profile_untouched = true`
- Graceful shutdown & clean relaunch: `clean_close_ok = true`, `relaunch_ok = true`, `relaunch_clean_close_ok = true`
- Prior Phase 7.6 full interactive UIA (`WINDOWS_UI_AUTOMATION_REPORT.md`): `50/50 PASS` (note: minor cosmetic polish items documented there remain non-blocking).

---

## 3. WebView2 Three-Fact Distinction

| Fact | Observed Status | Evidence |
|---|---|---|
| **1. `WebView2Loader.dll` bundled alongside `kerno-desktop.exe`** | **YES (`160,880` B)** | `release/windows/WebView2Loader.dll`, SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` |
| **2. Host Microsoft Edge WebView2 Runtime installed** | **YES (`158.0.4370.33`)** | Registry `HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` |
| **3. Live WebView2 initialization & React rendering succeeded** | **YES** | `webview2_rendered = true`, `core_ready_visible = true`, EN↔FA RTL toggle verified |

*Missing-runtime behavior note:* Because this host already has WebView2 Runtime `158.0.4370.33` installed (and OS components must not be uninstalled/altered), missing-runtime UX was not destructively tested here. `docs/INSTALLATION.md` must also explicitly instruct portable users to keep `WebView2Loader.dll` next to `kerno-desktop.exe`.
