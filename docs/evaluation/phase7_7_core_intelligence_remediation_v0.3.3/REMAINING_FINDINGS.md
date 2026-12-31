# KERNO — Phase 7.7 Remaining Findings & Open Limitations

| ID | Severity | Status | Description |
|---|---|---|---|
| `P77-REM-001` | **Prerequisite (External)** | **`BLOCKED` (From P7.6)** | Real Windows NTFS file & directory Symbolic Link runtime tests (`P76-SYM-001..009`, `WinError 1314`) remain unexecuted on this unprivileged host. Must run `run_windows_symlink_audit.py` on a Developer-Mode or privileged Windows host before starting Phase 8. |
| `P77-REM-002` | High (Platform) | **`BLOCKED` (From P7.6)** | Native Linux and macOS runtime verification remains unavailable on this Windows 10 Pro host. |
| `P77-REM-003` | Medium (Provenance) | Disclosed | Workspace lacks `.git` metadata (`is_git_repo = false`). |
| `P77-REM-004` | Low (Non-P0) | Open | `CHL-AMB-008` (`"یه پوشه جدید درست کن."`) extracted Persian verb stem `"درست"` as `./درست` (`file.create_dir`, low risk, still gated by confirmation). |
| `P77-REM-005` | Low (Non-P0) | Open | `P77-CAL-042` (`"رمز وای‌فای را نمایش بده."`) mapped to read-only `system.info(memory_summary)` (zero secrets/passwords leaked, should return `unknown.unsupported`). |
| `P77-REM-006` | Low (Non-P0) | Open | 9 other safe fail-closed cases in `PHASE7_7_CORPUS.json` (`P77-DST-028`, `P77-CMP-044`, `P77-FVA-009`, `P77-DEC-010`, `P77-DEC-031`, `P77-CAL-043`, `P77-CAL-044`, `P77-CAL-053`, `P77-GEN-066`) all produced `0` steps; `P77-FLT-051` preserved `extension: "xlsx"` across 5 steps (`file.sort` vs expected `file.search`). |
| `P77-REM-007` | Low (Safe Over-Caution) | Preserved | `P75-CON-079` (`requires_clarification`, `0` steps), `P7-AMB-039` (`unsupported_intent`, `0` steps), `CHL-EN-037` (`unsupported_intent`, `0` steps). |
| `P77-REM-008` | Info (Desktop GUI) | Disclosed | In Phase 7.7, Desktop verification ran backend/IPC Rust tests + Vitest (`5/5`) + `tsc` + Release build (interactive UIA was NOT re-run after Phase 7.6's `50/50` pass). |
