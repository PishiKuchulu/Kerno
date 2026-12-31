# Workstream F — Clean User Profile & Data Isolation

**Raw Evidence:** [RAW_LOGS/p79_cli_profile_offline.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_cli_profile_offline.json), [RAW_LOGS/p79_desktop_audit.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_desktop_audit.json)

## CLI Clean Profile & Recovery Tests (Isolated Portable Binary)
- Executed **only** `%TEMP%\KernoPhase79Portable\cli\kerno.exe` with minimal `PATH=C:\Windows\System32` and zero source-tree access.
- **First-run initialization:** DB created cleanly at Profile A `audit_db_path`, `PRAGMA integrity_check` = **`"ok"`**.
- **Cross-profile isolation:** Profile A recorded `4` history entries; Profile B saw **`0`** history entries (`cross_profile_isolated = true`).
- **Developer profile untouched:** `dev_profile_untouched = true`.
- **Error recovery & exit codes:**
  - Valid read-only execute: exit **`0`**
  - Corrupt TOML config: exit **`1`** (fail-closed)
  - Corrupt/truncated SQLite DB: exit **`1`** (fail-closed)
  - Unavailable DB directory (file blocking parent path): exit **`1`** (fail-closed)
  - Protected path policy violation (`C:\Windows\System32\drivers\etc\hosts`): exit **`2`**
  - Non-interactive destructive refusal (`Delete report.pdf`): exit **`3`**
  - Ambiguous clarification (`Clean up my computer.`): exit **`4`**

> **Minor Observation (Config Strictness):** While running the first CLI probe using an incorrect TOML key (`database_path` instead of `audit_db_path`), `command-config` silently ignored the unknown key and fell back to relative `kerno_audit.sqlite`. Adding `#[serde(deny_unknown_fields)]` to `StorageConfig` is recommended as a minor future hardening item.

## Desktop Clean Profile & Persistence Tests (Isolated Portable Binary)
- Executed **only** `%TEMP%\KernoPhase79Portable\desktop\{kerno-desktop.exe,WebView2Loader.dll}` under redirected `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `TEMP`, and `WEBVIEW2_USER_DATA_FOLDER`.
- First launch initialized `local.kerno.desktop\kerno_desktop.sqlite` inside Profile A with `PRAGMA integrity_check` = **`"ok"`**.
- Graceful close (`CloseMainWindow()`) succeeded (`clean_close_ok = true`).
- Relaunch under Profile A reloaded cleanly (`relaunch_ok = true`, `relaunch_clean_close_ok = true`).
- Developer's real `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite` was **untouched** (`dev_profile_untouched = true`).
