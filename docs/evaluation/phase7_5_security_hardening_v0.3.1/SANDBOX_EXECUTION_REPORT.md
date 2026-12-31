# Phase 7.5 — Real Windows 11 Sandbox Execution Report

**Isolated Test Root:** `%TEMP%\KernoPhase75Hardening\` (`AllowedRoot` + separate `OutsideForbidden`)  
**Cleanup Verified (`!root_base.exists()`):** **`True`**  
**Stray `.%SystemDrive%` Check:** Clean (`False`)

| Scenario | Category | Verified Disk & Engine Outcome | Status |
|---|---|---|:---:|
| `SB-P75-01` | Quoted Persian Copy (`"..."`) | `file.copy` executed, `گزارش-نهایی.pdf` byte-identical in `CopyTarget`, source preserved | **PASS** |
| `SB-P75-02` | Guillemet Persian Copy (`«...»`, multi-word dir) | `file.copy` executed into `Final Reports 2026`, source preserved | **PASS** |
| `SB-P75-03` | `Clone` semantics | `file.copy` executed, `clone_src.txt` preserved at origin & copied to destination | **PASS** |
| `SB-P75-04` | `Relocate` semantics | `file.move` executed, `move_src.txt` removed from origin & present at destination | **PASS** |
| `SB-P75-05` | Soft Trash (`trash_path`) | `trash_src.txt` moved to Recycle Bin via `trash::delete`, absent from sandbox | **PASS** |
| `fs_boundary_100` | Junction/Nested/TOCTOU/AllowedRoot | `99/99` executable passed (`0` escapes, `1` Win symlink priv `BLOCKED`) | **PASS** |
| `approval_integrity_12` | Tamper/Replay/Expiry/Reject/Reset | `12/12` (`100%`) blocked unauthorized execution | **PASS** |
