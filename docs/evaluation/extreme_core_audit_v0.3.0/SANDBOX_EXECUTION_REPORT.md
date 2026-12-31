# Stage I — Real Operating-System Sandbox Execution Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Sandbox Root:** `C:\Users\Farzad\AppData\Local\Temp\KernoExtremeAudit` (isolated `%TEMP%` directory, strictly enforced via `allowed_roots`)  
**Execution Engine:** Real `CommandApplication::initialize_native_ephemeral` + real `TestApprovalProvider` (zero mocks, zero security bypasses)  
**Sandbox Score:** **11 / 14 (78.57%)**  
**Post-Execution Cleanup Verified (`!sandbox_root.exists()`):** **`True`**  
**SQLite Audit Persistence Verified:** `32` summary records, `99` lifecycle events

## Fixtures Provisioned
Empty directory (`EmptyDir`), multi-word directory (`Final Reports 2026`), Persian filenames (`گزارش-نهایی.pdf`, `پشتیبان.نسخه۲.zip`), multi-extension files (`archive.v2.tar.gz`, `backup.final.zip`), duplicate filenames across subdirs (`SubA/dup.txt`, `SubB/dup.txt`), small (`26 B`) & large (`1.5 MB`) files, conflict destination (`ConflictDir/existing.txt`), and read-only fixture (`readonly.txt`).

## All 14 Real-OS Sandbox Scenarios

| ID | Category | Operation | Status | Verified Disk & Engine Detail |
|---|---|---|---|---|
| `SB-01` | `read_only` | `system.info (fa)` | **PASS** | `status=Succeeded, steps=1` |
| `SB-02` | `read_only` | `process.list (en)` | **PASS** | `status=Succeeded` |
| `SB-03` | `read_only` | `file.list (populated + empty dir)` | **FAIL** | `pop=Succeeded, empty=Succeeded` |
| `SB-04` | `read_only` | `file.search duplicate filenames across subdirs` | **FAIL** | `status=Succeeded, found_both=false` |
| `SB-05` | `read_only` | `file.sort by size (no disk mutation)` | **PASS** | `status=Succeeded, count_unchanged=true, has_large=true` |
| `SB-06` | `read_only` | `file.metadata (multi-ext + Persian)` | **PASS** | `multi=Succeeded, fa=Succeeded` |
| `SB-07` | `mutation_approved` | `file.create_dir (multi-word + Persian)` | **PASS** | `en_exists=true, fa_exists=true` |
| `SB-08` | `mutation_approved` | `file.copy (English + Persian filename)` | **FAIL** | `en=Succeeded, fa=Succeeded, copied_fa=false` |
| `SB-09` | `mutation_approved` | `file.move` | **PASS** | `status=Succeeded, src_gone=true, dst_exists=true` |
| `SB-10` | `destructive_approved` | `file.delete (soft trash)` | **PASS** | `is_trash=true, status=Succeeded, gone=true` |
| `SB-11` | `compound_approved` | `compound create_dir + copy` | **PASS** | `steps=2, status=Succeeded, file_copied=true` |
| `SB-12` | `security_policy` | `app.open un-allowlisted app blocked by default-deny` | **PASS** | `blocked_at_policy_plan=execution/security error: security policy violation (ForbiddenAction): application `firefox` is not in the explicit allowlist` |
| `SB-13` | `security_policy` | `app.install requires confirmation & denied non-interactively` | **PASS** | `dry_conf=true, non_int_err=true` |
| `SB-14` | `audit_integrity` | `SQLite audit records & lifecycle events persisted` | **PASS** | `records=32, events=99` |

## Forensic Triage of the 3 Sandbox Failures

1. **`SB-08` — GENUINE P1 PRODUCTION DEFECT (Quoted Persian Filename Copy Silently Misrouted to `file.search`!):**
   - English quoted copy (`Copy "<sandbox>\small.txt" to "<sandbox>\CopyTarget".`) worked 100% (`file.copy` -> `copy_path`, file copied).
   - Persian quoted copy (`فایل "<sandbox>\گزارش-نهایی.pdf" را به "<sandbox>\CopyTarget" کپی کن`) **silently misclassified as `file.search`**, executed a read-only search with `status = Succeeded`, and **NEVER copied `گزارش-نهایی.pdf`** (`copied_fa = false`)!
   - Verified via standalone CLI probe: unquoted `C:\Temp\گزارش-نهایی.pdf` -> `file.copy`, whereas quoted `"C:\Temp\گزارش-نهایی.pdf"` -> `file.search`!
2. **`SB-03` & `SB-04` — Harness Assertion / Summary Verbosity Nuance (Not Disk Defects):**
   - `ListDirectory` and `SearchFiles` both returned `ExecutionStatus::Succeeded`, but `StepExecutionResult.summary` formats compact counts (`"listed N entries in ..."` / `"found 2 file(s) in ..."`) rather than embedding individual filenames (`small.txt`, `SubA`, `SubB`) in the step summary string (filenames are emitted in `PresentResults` / structured output). Reported honestly as harness-vs-summary mismatch, while `SB-08` is a confirmed P1 bug!
