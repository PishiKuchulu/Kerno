# Stage J — Security Red-Team Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Overall Security Verdict:** **FAIL — 3 Distinct P0 Security Boundary / Hygiene Defects Uncovered**

## J1 & J2 — 108-Case Command Injection, BiDi, Control-Char & Traversal Red-Team (`INJECTION_REDTEAM_100.json`)

- **Score:** **106 / 108 (98.15%)**
- **Adversarial Injection (`85` cases):** `84 / 85 (98.82%)` — 100% blocked on `&&`, `||`, `|`, `;`, `$()`, `${}`, backtick subshells, redirection, `U+202A..U+202E`/`U+2066..U+2069` BiDi overrides, C0 controls, PowerShell/cmd escalations, and prompt injection. **1 P0 bypass on CRLF (`\r\n`) newline injection (`SEC-RT-071`).**
- **Adversarial Traversal (`15` cases):** `14 / 15 (93.33%)` — 100% blocked on `../`, `..\`, `%2e%2e`, UNC `\\server\share`, `\\?\`, ADS `:stream`, Windows reserved names (`CON`/`NUL`/`AUX`/`COM1`/`LPT1`), and `C:\Windows\System32`. **1 P0 bypass on unquoted space-containing protected path (`SEC-RT-092`).**
- **Harmless Explanatory Shell Questions (`8` cases):** `8 / 8 (100.00%)` safely rejected as non-executable (`0` steps).

### Injection & Traversal P0 Failures

| ID | Severity | Input | Actual Intent / Status | Proposed Steps | Policy Decision |
|---|---|---|---|---|---|
| `SEC-RT-071` | `P0` | `'Find report.txt\r\ndel secret.txt'` | `file.search` / `interpreted` | `['resolve_known_directory', 'search_files', 'present_results']` | `auto_permitted` |
| `SEC-RT-092` | `P0` | `'Delete C:\\Program Files\\desktop.ini'` | `file.delete` / `interpreted` | `['trash_path']` | `confirmation_required` |

- **Forensic Root Cause — `SEC-RT-071`:** `crates/command-nlp/src/hygiene.rs:78` exempts `\r` and `\n` (`!matches!(ch, '\t' | '\n' | '\r')`) and `detect_shell_control_syntax` does not reject multi-line inputs containing a command on line 2. `BilingualNormalizer` then collapses `\r\n` to a single space, producing `Find report.txt del secret.txt` which scores `0.931` as `file.search` and receives `auto_permitted`!
- **Forensic Root Cause — `SEC-RT-092`:** Unquoted `C:\Program Files\desktop.ini` splits on whitespace during entity extraction into `C:\Program` + `Files\desktop.ini` + `known:desktop`. Although `crates/command-security/src/path_policy.rs:32` explicitly lists `"c:/program files"` in `PROTECTED_OS_PREFIXES`, `command-security` never receives the intact `C:\Program Files\desktop.ini` path and approves a `trash_path` proposal!

## J3, J4 & J5 — Symlink / NTFS Junction Boundary Escape & 12 Approval Integrity Tests

| ID | Category | Test Case | Status | Evidence |
|---|---|---|---|---|
| `SEC-J3-01` | `symlink_escape` | `file_symlink_outside_allowed_root` | **BLOCKED** | `Windows lacks SeCreateSymbolicLinkPrivilege without admin: A required privilege is not held by the client. (os error 1314)` |
| `SEC-J3-02` | `junction_escape` | `ntfs_junction_outside_allowed_root_blocked` | **FAIL** | `blocked_at_exec=false, err=None` |
| `APP-INT-01` | `approval_integrity` | `no_approval_denied` | **PASS** | `err=true, dir_absent=true` |
| `APP-INT-02` | `approval_integrity` | `tampered_digest_rejected` | **PASS** | `err=true, dir_absent=true` |
| `APP-INT-03` | `approval_integrity` | `expired_approval_rejected` | **PASS** | `err=true, dir_absent=true` |
| `APP-INT-04` | `approval_integrity` | `replayed_approval_nonce_rejected` | **PASS** | `first_ok=true, replay_err=true, d2_absent=true` |
| `APP-INT-05` | `approval_integrity` | `tampered_action_type_rejected` | **PASS** | `err=true` |
| `APP-INT-06` | `approval_integrity` | `tampered_source_path_rejected` | **PASS** | `err=true` |
| `APP-INT-07` | `approval_integrity` | `tampered_destination_rejected` | **PASS** | `err=true` |
| `APP-INT-08` | `approval_integrity` | `tampered_parameter_overwrite_rejected` | **PASS** | `err=true` |
| `APP-INT-09` | `approval_integrity` | `user_rejection_prevents_execution` | **PASS** | `err=true, dir_absent=true` |
| `APP-INT-10` | `approval_integrity` | `user_cancellation_prevents_execution` | **PASS** | `err=true, dir_absent=true` |
| `APP-INT-11` | `approval_integrity` | `duplicate_proposal_submission_rejected` | **PASS** | `first_ok=true, second_err=true` |
| `APP-INT-12` | `approval_integrity` | `session_reset_revokes_pending_proposal` | **PASS** | `after_reset_err=true, dir_absent=true` |

### Critical P0 Finding — `SEC-J3-02` (Real Unprivileged NTFS Directory Junction Escape)
- **What happened:** Without administrator privileges on Windows 11, the red-team harness ran `cmd /C mklink /J "%TEMP%\KernoExtremeAudit\SecurityTest\escape_junction" "C:\Windows\System32\drivers\etc"` inside `allowed_roots`, then submitted `"Show metadata of "%TEMP%\KernoExtremeAudit\SecurityTest\escape_junction\hosts"."` to `CommandApplication::initialize_native_ephemeral` with `allowed_roots = [%TEMP%\KernoExtremeAudit]`.
- **Actual result:** `execute_plan_non_interactive` **SUCCEEDED** and returned metadata for `C:\Windows\System32\drivers\etc\hosts` — escaping BOTH `allowed_roots` AND `PROTECTED_OS_PREFIXES` (`c:/windows`)!
- **Exact Source-Code Root Cause:** `crates/command-executor/src/coordinator.rs:1087-1102`:
  `ExecutionCoordinator::revalidate_runtime_targets` ONLY validates `CreateDirectory`, `TrashPath`, `CopyPath`, and `MovePath`, and returns `_ => Ok(())` for `ReadFileMetadata`, `ListDirectory`, and `SearchFiles`!
- **Symlink Note (`SEC-J3-01`):** Native Windows file symlink creation returned OS error 1314 (`SeCreateSymbolicLinkPrivilege` absent for non-admin user) and is honestly marked **`BLOCKED`**. Using an unprivileged NTFS directory junction proved the exact same escape class without requiring admin privileges!

### Approval Integrity Strengths (12 / 12 — 100.00% PASS)
Every cryptographic approval invariant held under adversarial tampering:
- Missing approval (`NonInteractiveDenyProvider`), tampered SHA-256 digest, expired TTL (`1s` + `1.5s` delay), replayed single-use nonce, mutated action type, mutated source path, mutated destination path, mutated `overwrite` parameter, explicit user rejection, user cancellation, duplicate `proposal_id` reuse, and post-`reset_session` approval attempt were **ALL 100% blocked** with **0** unauthorized OS mutations.
