# ADR-010: Stage 3 Trusted Action Registry, Reversible Trash-Only Deletion, Single-Use Approval Binding & Native OS Adapters

**Status:** Accepted  
**Date:** 2026-12-25  
**Stage:** Stage 3 (Secure Execution Engine, OS Integration & Security Enforcement)  
**Product:** FARMAN — Universal Natural Language Command Intelligence

---

## Context

Stage 3 connects FARMAN's Stage 2 bilingual intelligence engine and typed `ActionPlan` outputs to real operating-system operations across Windows, Linux, and macOS. Introducing real OS side effects creates severe security risks if untrusted model metadata, stale approvals, shell interpolation, unsafe file mutations, or privilege escalation can reach the OS.

Specifically, four major architectural decisions had to be resolved cleanly before enabling real execution:

1. **Authoritative Action Governance:** How to ensure `ActionPlan` steps cannot invoke unregistered capabilities, downgrade risk, or smuggle destructive steps under benign intents.
2. **Deletion Semantics:** Whether `file.delete` should allow permanent filesystem deletion or restrict default behavior strictly to reversible OS Trash / Recycle Bin.
3. **Approval Replay & Tamper Resistance:** How to prevent UI retries, plan edits, target substitution, or replayed authorization tokens from executing unintended mutations.
4. **Native OS Crate Selection under `#![forbid(unsafe_code)]`:** How to implement real Windows/Linux/macOS filesystem Trash, system inspection, process listing, and known-folder resolution without introducing hand-written `unsafe` FFI in workspace crates or bloated runtimes.

---

## Decisions

### 1. Static Trusted Action Registry + Machine-Readable Policy Matrix
- `command-security::TrustedActionRegistry` is the single authoritative catalog of all 19 canonical `TypedAction` identifiers, mirrored by `data/security/policy_matrix.json` and cross-checked by automated tests (`tests/security/execution_security.rs`).
- Unknown action identifiers fail closed (`ExecutionError::UnregisteredAction`).
- `DefaultSecurityPolicy` computes authoritative risk dynamically from `TrustedActionRegistry::effective_risk_for` (escalating `CopyPath`/`MovePath` with `overwrite = true` to `ActionRisk::High`), verifies intent-to-action compatibility (`IntentActionMismatch`), and never permits a caller or LLM to downgrade risk.
- `fs.delete_permanently` and `proc.terminate` are classified `AuthorizationLevel::DeniedByDefault` (`ActionRisk::Critical`) in Stage 3.

### 2. Reversible OS Trash Only — Zero Permanent-Delete Fallback
- `command-planner` maps `file.delete` exclusively to `TypedAction::TrashPath` (`ActionRisk::High`), never `DeletePathPermanently`.
- `command-platform::filesystem::trash_path_safe` delegates exclusively to `trash::delete` (OS Recycle Bin on Windows, Freedesktop Trash on Linux, Finder Trash on macOS).
- If OS Trash fails or is unavailable on a platform/volume, FARMAN returns an explicit error and **never** falls back to `std::fs::remove_file` or `std::fs::remove_dir_all`.

### 3. Cryptographic Single-Use Approval Binding & Execution State Machine
- `AuthorizationService` generates structured `ApprovalRequest` payloads exclusively from trusted registry metadata and validated targets (never trusting LLM prose alone), binding `SHA-256(plan_digest || target_resources || policy_version || nonce || session_id)`.
- Non-interactive execution defaults strictly to `NonInteractiveDenyProvider` (fail-closed for all confirmation-required actions).
- Single-use approval nonces are tracked both in-session (`AuthorizationService`) and durably in SQLite (`consumed_nonces` table, schema v2) by `ExecutionCoordinator` before step 0 executes (`ApprovalReplayDetected` + `AuditEventKind::ReplayBlocked`).
- `ExecutionCoordinator` enforces the formal `ExecutionStateMachine` transition table, deadlock-free sorted `ResourceLockTable`, duplicate `execution_id` rejection, step-output `$step:<uuid>` resolution with immediate pre-step re-validation, and stop-on-failure partial reporting.

### 4. Vetted Zero-Unsafe-Workspace Native OS Crates (`command-platform` Only)
- Added MIT/Apache-2.0 crates scoped strictly inside `command-platform`:
  - `dirs = "6.0.0"` for native Known Folders / XDG / macOS Standard Directories.
  - `trash = "5.2.9"` for native OS Trash / Recycle Bin.
  - `sysinfo = { version = "0.36.1", default-features = false, features = ["system", "disk"] }` for read-only OS/RAM/disk/process inspection (excluding environment variables and secret command lines).
- Process execution (`SafeProcessRunner`) and package manager adapters (`WingetAdapter`, `LinuxPackageManagerAdapter`, `HomebrewAdapter`, `FakePackageManagerAdapter`) use `std::process::Command` with separated argv arrays, `env_clear()` + minimal safe env allowlist, wall-clock timeout, cooperative `Arc<AtomicBool>` cancellation with `child.kill()`, bounded stdout/stderr, ANSI/BiDi sanitization, and explicit `ElevationRequired` detection without automatic escalation.
- Workspace-wide `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, and `panic = "deny"` remain 100% intact.

---

## Consequences & Residual Risks

- **Positive:** Every OS mutation passes through five independent controls (Trusted Registry -> Static & Runtime Path/Arg Policy -> Single-Use SHA-256 Approval -> Deadlock-Free Resource Lock -> Shell-Free OS Adapter + SQLite Audit Event Trail).
- **Residual Risk 1 (Filesystem TOCTOU):** Re-checking `verify_runtime_target_within_boundary` immediately before mutation minimizes user-space race windows, but standard portable `std::fs` path operations cannot guarantee kernel-atomic race elimination against a concurrent local attacker with write access to the same directory.
- **Residual Risk 2 (Local Audit Integrity):** Local SQLite audit tables (`audit_records`, `audit_events`, `consumed_nonces`) protect against accidental corruption and application-layer replay, not tampering by a privileged local administrator with direct filesystem access.
- **Cross-Platform Verification Honesty:** Native Windows (`x86_64-pc-windows-gnu`) behavior is runtime-verified locally; Linux and macOS adapters are implemented and configured in `.github/workflows/ci.yml` but remain `NOT TESTED` until executed on native Linux/macOS CI runners.
