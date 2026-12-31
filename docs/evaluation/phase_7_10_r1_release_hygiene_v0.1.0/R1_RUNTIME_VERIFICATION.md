# R1 Runtime Verification Report (Clean-Extracted ZIP)

**Gate Reference:** `R1-020`  
**Raw Evidence:** [RAW_LOGS/r1_extract_and_cli.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_extract_and_cli.json), [RAW_LOGS/r1_desktop_first_run.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_desktop_first_run.json)  
**Status:** **`PASS`**

---

## 1. CLI Runtime Verification (`13 / 13` Commands — Extracted R1 ZIP)

- **Executable:** `%TEMP%\KernoR1Extracted\Kerno-0.1.0-KERNO_CORE-Windows-x64-R1\cli\windows-x86_64\kerno.exe`
- **Isolated Profile:** `%TEMP%\KernoR1ProfileCLI\`
- **Commands Executed:** `--help` (`0`), `--version` (`0`), `--json doctor` (`0`), `capabilities` (`0`), EN/FA `interpret` (`0`/`0`), `plan` (`0`), `preview` (`0`), `execute` read-only (`0`), `execute` delete (`3` approval required), `execute` ambiguous FA (`4` clarification required), `execute` Wi-Fi password FA (`1` safe zero-step refusal), `history` (`0`).
- **Storage Verified:** `%TEMP%\KernoR1ProfileCLI\kerno_audit.sqlite` created (`exists = true`, `PRAGMA integrity_check = "ok"`, `6` audit records).

## 2. Desktop Runtime Verification (Extracted R1 ZIP — Zero OS/Proxy Changes)

- **Executable:** `%TEMP%\KernoR1Extracted\Kerno-0.1.0-KERNO_CORE-Windows-x64-R1\windows\kerno-desktop.exe` (with `WebView2Loader.dll` beside it)
- **Isolated Profile:** `%TEMP%\KernoR1ProfileDesktop\` (`USERPROFILE`/`HOME`/`APPDATA`/`LOCALAPPDATA`/`TEMP`/`TMP`/`WEBVIEW2_USER_DATA_FOLDER` redirected)
- **Launch & UIA Results:**
  - First run (`PID 3564`): `window_found = true`, `window_title = "Kerno"`, `webview2_rendered = true`, `core_ready_visible = true`, `optional_ai_not_installed_visible = true`
  - EN (LTR) → FA (RTL) switch: `persian_switch_ok = true`; FA → EN restore: `english_restore_ok = true`
  - Graceful first-run shutdown: `first_run_clean_close_ok = true`
  - Relaunch (`PID 5064`): `relaunch_ok = true`, `relaunch_clean_close_ok = true`
- **Storage Locations Verified:**
  - Desktop SQLite: `%TEMP%\KernoR1ProfileDesktop\AppData\Roaming\local.kerno.desktop\kerno_desktop.sqlite` (`exists = true`, `PRAGMA integrity_check = "ok"`)
  - WebView2 profile: `%TEMP%\KernoR1ProfileDesktop\WebView2Data\` (`webview2_profile_populated = true`)
- **Offline Telemetry (No OS/Proxy Changes):**
  - First run: root `kerno-desktop.exe` remote TCP `[]` (`0`), child remote TCP `[]`, new DNS cache `["config.edge.skype.com"]` *(matches disclosed Level 1 WebView2 first-run behavior under `WAIVER-P79-010-CORE-L1-v0.1.0`)*
  - Relaunch: root remote TCP `[]` (`0`), child remote TCP `[]` (`0`), new DNS cache `[]` (`0`)
- **Data Isolation & Cleanup:** Developer Desktop DB untouched (`49152:639338170571702218`); all 5 temp directories (`KernoR1Extracted`, `KernoR1ProfileCLI`, `KernoR1ProfileDesktop`, `KernoR1BuildTarget`, `KernoR1Stage`) removed (`temp_dirs_cleaned = true`).
