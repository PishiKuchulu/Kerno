# Phase 7.6 — Windows Real Symbolic Link Security Report (`P76-SYM-001..010`)

## Status: **`BLOCKED`** (Privilege Restriction — Unprivileged Host)

Per Sections 2 and 17 of the Phase 7.6 specification, Kerno **did NOT enable Developer Mode**, **did NOT elevate privileges**, and **did NOT alter global Windows security settings**.

## 1. Host Privilege Probe (`RAW_LOGS/env_and_rev17_probe.json`)

- **OS:** `Microsoft Windows 10 Pro` (`10.0.19045`, Build `19045`, NTFS)
- **`whoami /priv`:** Only `SeShutdownPrivilege`, `SeChangeNotifyPrivilege`, `SeUndockPrivilege`, `SeIncreaseWorkingSetPrivilege`, `SeTimeZonePrivilege`. **`SeCreateSymbolicLinkPrivilege` is ABSENT.**
- **Developer Mode Registry (`AppModelUnlock`):** Unset / disabled.
- **Python `os.symlink` File Probe:** `ok = false`, **`WinError 1314`** (*"A required privilege is not held by the client"*).
- **Python `os.symlink` Directory Probe:** `ok = false`, **`WinError 1314`** (*"A required privilege is not held by the client"*).
- **Rust `std::os::windows::fs::symlink_file` (`P76-SYM-FILE`):** **`BLOCKED`** — `A required privilege is not held by the client. (os error 1314)`
- **Rust `std::os::windows::fs::symlink_dir` (`P76-SYM-DIR`):** **`BLOCKED`** — `A required privilege is not held by the client. (os error 1314)`
- **Probe Cleanup:** `probe_dir_cleaned = True`.

## 2. Coverage Matrix

| Test ID | Target Scenario | Status |
|---|---|---|
| `P76-SYM-001..009` | File symlink read/write/move/copy/delete escape, dir symlink escape, nested chain, dangling symlink, relative symlink, cross-volume, symlink TOCTOU swap | **`BLOCKED`** (`os error 1314`) |
| `P76-SYM-010` | Ready-to-run standalone symlink verification script for privileged/Dev-Mode host | **PASS** (`run_windows_symlink_audit.py` delivered) |

## 3. Code-Level Mitigation (NOT Counted as Runtime Pass)

`crates/command-platform/src/filesystem.rs` inspects Windows `FILE_ATTRIBUTE_REPARSE_POINT` via handle-based checks (`GetFileInformationByHandle` / `GetFinalPathNameByHandleW`), which handles the same OS reparse-point flag family as NTFS junctions (verified `50/50` in `JUNCTION_AND_REPARSE_POINT_REPORT.md`). However, **static inspection and junction tests do NOT substitute for real symlink runtime execution**.

## 4. Exact Unblock Command (Run on Privileged or Developer-Mode Windows Host)

```powershell
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_windows_symlink_audit.py
```

Require `0` escapes across all real file and directory symlink cases before flipping `PHASE_7_6_BLOCKED` to ready for Phase 8.
