# Desktop First-Run & Relaunch Report (Extracted ZIP)

**Executable Tested:** `%TEMP%\KernoPhase710Extracted\Kerno-0.1.0-KERNO_CORE-Windows-x64\windows\kerno-desktop.exe` *(launched with `windows\WebView2Loader.dll` beside it)*  
**Isolated Profile:** `%TEMP%\KernoPhase710ProfileDesktop\` (`USERPROFILE`/`HOME`/`APPDATA`/`LOCALAPPDATA`/`TEMP`/`TMP`/`WEBVIEW2_USER_DATA_FOLDER` redirected)  
**OS Network / Proxy / Firewall Modified?** **`false` (none modified)**  
**Raw Evidence:** [RAW_LOGS/p710_desktop_first_run.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_portable_release_v0.1.0/RAW_LOGS/p710_desktop_first_run.json)  
**Result:** **`PASS`** (`P710-012`)

---

## Live UI Automation & Lifecycle Results

| Check | Result |
|---|---|
| First-run launch from extracted ZIP (`PID 12000`) | **`PASS`** (`window_found = true`, `window_title = "Kerno"`) |
| WebView2 initialized using OS-installed Runtime (`158.0.4370.33`) | **`PASS`** (`webview2_rendered = true`) |
| Core Ready & Optional AI badges visible | **`PASS`** (`core_ready_visible = true`, `optional_ai_not_installed_visible = true`) |
| Switch English (LTR) → Persian (RTL) | **`PASS`** (`persian_switch_ok = true`) |
| Restore Persian (RTL) → English (LTR) | **`PASS`** (`english_restore_ok = true`) |
| Graceful first-run shutdown (`CloseMainWindow`) | **`PASS`** (`first_run_clean_close_ok = true`) |
| Clean-profile SQLite DB created & healthy | **`PASS`** (`profile_db_exists = true`, `PRAGMA integrity_check = "ok"`) |
| Relaunch from extracted ZIP under same isolated profile (`PID 8096`) | **`PASS`** (`relaunch_ok = true`) |
| Graceful relaunch shutdown | **`PASS`** (`relaunch_clean_close_ok = true`) |
| No dependency on original source or `release/` directory | **`PASS`** (ran strictly from `%TEMP%\KernoPhase710Extracted\`) |
| Developer profile DB untouched | **`PASS`** (`49152:639338170571702218` before & after) |
| All temporary directories cleaned up | **`PASS`** (`temp_dirs_cleaned = true`) |

## Honest Network Telemetry Observed (No OS/Proxy Changes)

| Session | Root `kerno-desktop.exe` Remote TCP | Child `msedgewebview2.exe` Remote TCP | New Host DNS Entries |
|---|---:|---|---|
| **First Run (`PID 12000`)** | **`0` (`[]`)** | **`7064:150.171.22.17:443:Established`** (`msedgewebview2.exe`) | **`["config.edge.skype.com"]`** |
| **Relaunch (`PID 8096`)** | **`0` (`[]`)** | **`0` (`[]`)** | **`[]`** |

*Matches the documented, owner-accepted Level 1 first-run WebView2 Runtime behavior under `WAIVER-P79-010-CORE-L1-v0.1.0`.*
