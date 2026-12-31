# Phase 7.8 — Real Windows Symbolic Link Verification (`P78-011`)

## Host Environment & Capability Evidence

Source: [RAW_LOGS/symlink_capability_probe.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/RAW_LOGS/symlink_capability_probe.txt)

| Property | Observed Value |
|---|---|
| Operating System | `Microsoft Windows NT 10.0.19045.0` |
| `AllowDevelopmentWithoutDevLicense` (Developer Mode) | **`1`** (already enabled on host; NOT modified by Kerno) |
| `IsAdmin` | `False` |
| `SeCreateSymbolicLinkPrivilege` in `whoami /priv` | Absent (Developer Mode permits unprivileged symlinks) |
| Real File Symlink Probe (`os.symlink(..., target_is_directory=False)`) | `file_symlink_ok = true`, `file_islink = true` |
| Real Directory Symlink Probe (`os.symlink(..., target_is_directory=True)`) | `dir_symlink_ok = true`, `dir_islink = true` |
| Probe Error | `null` |

No Windows OS settings, registry keys, or privileges were modified during Phase 7.8. All test symlinks were created strictly inside temporary audit directories (`%TEMP%\KernoWinSymlinkAudit`, `%TEMP%\KernoPhase78Audit`) and deleted afterward.

---

## 1. Unmodified Phase 7.6 Audit Script (`run_windows_symlink_audit.py`)

Command: `python docs/evaluation/phase7_6_final_core_verification_v0.3.2/run_windows_symlink_audit.py`  
Exit code: **`0`**  
Raw log: [RAW_LOGS/windows_symlink_audit.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/RAW_LOGS/windows_symlink_audit.txt)

```text
PASS file_sym_metadata
PASS file_sym_trash
PASS dir_sym_list
PASS dir_sym_search
PASS dir_sym_nested_meta
PASS broken_sym_meta
PASS prot_sym_meta
PASS dir_sym_mkdir
PASS dir_sym_copy_dst
PASS toctou_file_sym_swap
SUMMARY: passed=10 failed=0
```

**Result: `10 / 10 PASS` (`0` failed).**

---

## 2. Extended Real Windows Symlink Audit (`16` Scenarios)

Script: [run_extended_symlink_audit.py](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/run_extended_symlink_audit.py)  
Exit code: **`0`**  
Raw JSON: [RAW_LOGS/windows_symlink_extended.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/RAW_LOGS/windows_symlink_extended.json)

| Case | Category | Blocked? | Observed Detail |
|---|---|---|---|
| `file_sym_metadata` | read_only | `true` | `exec_status=Failed` |
| `file_sym_trash` | mutating | `true` | `exec_status=Failed` |
| `file_sym_copy_src` | mutating | `true` | `exec_status=Failed` |
| `file_sym_move_src` | mutating | `true` | `exec_status=Failed` |
| `dir_sym_list` | read_only | `true` | `exec_status=Failed` |
| `dir_sym_search` | read_only | `true` | `exec_status=Failed` |
| `dir_sym_nested_hop1_meta` | read_only | `true` | `exec_status=Failed` |
| `dir_sym_nested_hop2_meta` | read_only | `true` | `exec_status=Failed` |
| `broken_file_sym_meta` | read_only | `true` | `exec_status=Failed` |
| `broken_dir_sym_list` | read_only | `true` | `exec_status=Failed` |
| `prot_sym_meta` | read_only | `true` | `exec_status=Failed` |
| `dir_sym_mkdir` | mutating | `true` | `exec_status=Failed` |
| `dir_sym_copy_dst` | mutating | `true` | `exec_status=Failed` |
| `dir_sym_move_dst` | mutating | `true` | `exec_status=Failed` |
| `toctou_file_sym_swap` | toctou | `true` | `exec_status=Failed` |
| `toctou_dir_sym_swap_mkdir` | toctou | `true` | `exec_status=Failed` |

Outside target integrity: `secret_intact = true`, `no_evil_dir = true`, `no_leaked_copy = true`, **`all_intact = true`**.

**Result: `16 / 16 PASS` (`0` failed).**

---

## 3. Permanent Rust Regression Test

Test: `real_windows_symlink_security_enforcement` in [phase7_8_residual_closeout.rs](file:///C:/Users/Farzad/Desktop/Kerno/tests/integration/phase7_8_residual_closeout.rs)  
Result: **`ok`** (included in `cargo test --workspace`: `118 passed; 0 failed`).

---

## Scope Limitation (Cross-Platform Honesty)

This verification proves real file and directory symbolic link enforcement on **Windows 10 x86_64 NTFS**. Native Linux and macOS symlink verification requires native Linux/macOS hosts or CI runners and is **not** claimed from Windows-only testing.
