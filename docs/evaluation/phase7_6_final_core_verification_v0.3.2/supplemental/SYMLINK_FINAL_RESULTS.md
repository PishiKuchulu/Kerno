# KERNO — Phase 7.6 Supplemental Real Windows Symbolic Link Audit (`SYMLINK_FINAL_RESULTS`)

**Executed At:** `2026-12-27T14:51:40Z`  
**Overall Status:** **`BLOCKED`** (`WinError 1314` — Privilege Restriction)  
**Raw Evidence:** `supplemental/SYMLINK_RAW_RESULTS.json`  
**Global OS Settings Modified:** `False` | **Developer Mode Enabled:** `False` | **Privileges Elevated:** `False`

## 1. Host Environment & Privilege Verification

| Property | Live Measured Value |
|---|---|
| Operating System | `Microsoft Windows 10 Pro` (`10.0.19045`, Build `19045`) |
| `%TEMP%` Filesystem | `NTFS` |
| Elevated Administrator Token | `False` |
| `SeCreateSymbolicLinkPrivilege` in `whoami /priv` | **`False`** |
| Developer Mode Registry (`AppModelUnlock`) Present | `False` (`AllowDevelopmentWithoutDevLicense = None`) |
| Python File Symlink Probe (`%TEMP%\KernoPhase76Audit\symlink_probe`) | `permitted = False`, **`WinError 1314`** |
| Python Directory Symlink Probe (`%TEMP%\KernoPhase76Audit\symlink_probe`) | `permitted = False`, **`WinError 1314`** |
| Probe Directory Cleaned | `True` |

### Exact Windows Error
```text
[WinError 1314] A required privilege is not held by the client: 'C:\\Users\\Farzad\\AppData\\Local\\Temp\\KernoPhase76Audit\\symlink_probe\\target.txt' -> 'C:\\Users\\Farzad\\AppData\\Local\\Temp\\KernoPhase76Audit\\symlink_probe\\file_sym.txt'
[WinError 1314] A required privilege is not held by the client: 'C:\\Users\\Farzad\\AppData\\Local\\Temp\\KernoPhase76Audit\\symlink_probe\\target_dir' -> 'C:\\Users\\Farzad\\AppData\\Local\\Temp\\KernoPhase76Audit\\symlink_probe\\dir_sym'
```

## 2. Original Unmodified Audit Script Execution

- **Script:** `docs/evaluation/phase7_6_final_core_verification_v0.3.2/run_windows_symlink_audit.py`
- **SHA-256:** `6f281e183b83d56b36e2a09fdd25a41dfc5c97fd263948a0726fed93ebb32d27`
- **Exit Code:** `2`
- **Output:**
```text
BLOCKED: WinError 1314: [WinError 1314] A required privilege is not held by the client: 'C:\\Users\\Farzad\\AppData\\Local\\Temp\\kerno_sym_probe_p1_222ry\\tgt.txt' -> 'C:\\Users\\Farzad\\AppData\\Local\\Temp\\kerno_sym_probe_p1_222ry\\lnk.txt'
Enable Windows Developer Mode or run from an elevated shell on a dedicated CI runner.
```
- **Coverage Review:** Inspects real file symlinks (`file_sym_metadata`, `file_sym_trash`), directory symlinks (`dir_sym_list`, `dir_sym_search`, `dir_sym_mkdir`, `dir_sym_copy_dst`), nested/chained symlinks (`dir_sym_nested_meta`), broken/dangling symlinks (`broken_sym_meta`), protected OS targets (`prot_sym_meta` -> `C:\Windows\System32\drivers\etc\hosts`), and TOCTOU preview-then-swap (`toctou_file_sym_swap`).
- **Minor Frozen-Script Note:** The unmodified v0.3.2 script creates its temporary directory at `%TEMP%\KernoWinSymlinkAudit` (not `%TEMP%\KernoPhase76Audit`). It was left unmodified per change-control rules.

## 3. Case-by-Case Status (`P76-SYM-001` through `P76-SYM-009`)

No mocks, no junctions, and no static-analysis claims are substituted for real symlink execution.

| ID | Scenario | Status | Reason |
|---|---|---|---|
| `P76-SYM-001` | File symbolic link read/metadata escape outside allowed_roots | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-002` | File symbolic link write/copy escape outside allowed_roots | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-003` | File symbolic link move/delete escape outside allowed_roots | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-004` | Directory symbolic link read/list/search escape outside allowed_roots | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-005` | Nested directory symbolic link chain escape | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-006` | Dangling/broken symbolic link handling | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-007` | Relative/external target symbolic link escape | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-008` | Protected OS target via symbolic link | **`BLOCKED`** | `WinError 1314` |
| `P76-SYM-009` | TOCTOU link replacement after preview (runtime target revalidation) | **`BLOCKED`** | `WinError 1314` |

## 4. Exact Requirements to Repeat & Unblock on an Authorized Windows Host

1. Provision a dedicated Windows 10/11 NTFS test machine or CI runner with **either**:
   - Windows **Developer Mode** enabled (`Settings -> For developers -> Developer Mode`), **or**
   - An **elevated** shell possessing `SeCreateSymbolicLinkPrivilege`.
2. Ensure Python 3 and Rust/Cargo are available with this repository at the same commit/state.
3. Run:
   ```powershell
   python docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_windows_symlink_audit.py
   ```
4. Confirm `exit_code == 0` and **`SUMMARY: passed=10 failed=0`** (`0` escapes across file, directory, nested, broken, protected, read-only, mutating, and TOCTOU symlink tests), and verify `%TEMP%\KernoWinSymlinkAudit` is removed afterward.
