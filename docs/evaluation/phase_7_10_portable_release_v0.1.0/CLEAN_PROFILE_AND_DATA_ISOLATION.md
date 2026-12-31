# Clean Profile & Data Isolation Report — Phase 7.10

**Result:** **`PASS`** (`P710-013`, `P710-014`)

---

## 1. Actual Storage Locations Verified in Source (`v0.1.0` — Unchanged)

No storage paths were modified in Phase 7.10, and no portable-data mode exists in `v0.1.0`:

| Component | Actual Storage Location | Source Evidence |
|---|---|---|
| **Desktop SQLite DB** (`history`, `audit_events`, `consumed_nonces`, `ui_preferences`) | **`%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`** (Roaming AppData; safely migrates legacy `local.farman.desktop` / `local.command.desktop` without overwriting Kerno DB or deleting legacy files) | `apps/command-desktop/src-tauri/src/lib.rs:530-558` |
| **Desktop WebView2 Browser Profile** | **`%LOCALAPPDATA%\local.kerno.desktop\EBWebView`** (overrideable via `WEBVIEW2_USER_DATA_FOLDER`) | Default Tauri/WebView2 behavior on Windows |
| **CLI SQLite Audit Store** | **`./kerno_audit.sqlite`** (relative to current working directory via `StorageConfig::audit_db_path`; overrideable via `--config <file.toml>`; bypassed via `kerno execute --ephemeral`) | `crates/command-config/src/lib.rs:219-227` |
| **Beside-Executable Portable Data Mode** | **Not implemented** in `v0.1.0` | Verified across `command-config` & `command-desktop` |

---

## 2. Clean-Profile & Developer Data Preservation Proof

| Profile / Database | Before Test (`size:mtime`) | After Test (`size:mtime`) | Integrity / Isolation Result |
|---|---|---|---|
| **Developer Desktop DB** (`%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`) | `49152:639338170571702218` | `49152:639338170571702218` | **`UNTOUCHED` (`true`)** |
| **Repo Root CLI DB** (`kerno_audit.sqlite`) | `ABSENT` | `ABSENT` | **`UNTOUCHED` (`true`)** |
| **Isolated CLI Profile DB** (`%TEMP%\KernoPhase710ProfileCLI\kerno_audit.sqlite`) | Absent | Created (`6` records) | **`PRAGMA integrity_check = "ok"`** |
| **Isolated Desktop Profile DB** (`%TEMP%\KernoPhase710ProfileDesktop\AppData\Roaming\local.kerno.desktop\kerno_desktop.sqlite`) | Absent | Created | **`PRAGMA integrity_check = "ok"`** |
| **Packaged ZIP Hygiene** | — | — | **`0` `.sqlite`, `.db`, personal data, or developer config entries** |
| **Temporary Directories Cleanup** | — | — | **`%TEMP%\KernoP710ReproCheck`, `KernoPhase710Extracted`, `KernoPhase710ProfileCLI`, `KernoPhase710ProfileDesktop` all removed (`true`)** |
