# Security Architecture — FARMAN

**Document Role:** Binding Security Architecture, Threat Model & Policy Matrix  
**Project:** FARMAN — Universal Natural Language Command Intelligence *(Stage 1 working name: COMMAND)*  
**Stage:** Stage 3 (Secure Execution Engine, OS Integration & Security Enforcement)  
**Security Policy Version:** `1.0.0` (machine-readable mirror: `data/security/policy_matrix.json`)

---

## 1. Non-Negotiable Security Invariants

The following rules are mandatory across every stage and cannot be waived by configuration or model output:

1. **LLM output is untrusted input.** Every proposal emitted by `command-llm` must pass strict JSON Schema validation (`data/schemas/llm-proposal.schema.json`), typed translation in `command-planner`, Trusted Action Registry lookup, and full policy evaluation in `command-security`.
2. **The LLM cannot directly invoke the operating system.** `command-llm` is forbidden from depending on `command-platform` or `command-executor`, and cannot register actions or mint permits.
3. **Shell command strings are never the execution interface.** `TypedAction` contains a closed set of 19 structured OS actions and intentionally omits any `RawShellCommand(String)` variant. `sh -c`, `bash -c`, `cmd /c`, `powershell -Command`, and arbitrary `osascript` are forbidden.
4. **Trusted Action Registry & Default-Deny.** Only actions registered in `command-security::TrustedActionRegistry` may execute. Unregistered action IDs fail closed (`UnregisteredAction`). Caller/LLM-supplied risk values can never downgrade authoritative registry risk.
5. **Native APIs and separated argument arrays only.** Process execution (`SafeProcessRunner`) uses `Command::new(exe).args(argv)` with `env_clear()` + minimal safe env allowlist, timeout, cooperative cancellation kill, bounded stdout/stderr, and ANSI/BiDi output sanitization.
6. **Explicit, single-use, cryptographically bound user authorization.** Every mutating, external, or high-risk action requires an `ApprovalRequest` built from trusted registry metadata and validated targets, bound via `SHA-256(plan_digest || targets || policy_version || nonce || session_id)`. Nonces are single-use and durably consumed in SQLite (`consumed_nonces`). Non-interactive execution defaults strictly to `NonInteractiveDenyProvider`.
7. **Reversible deletion only — zero permanent-delete fallback.** `file.delete` maps exclusively to `TypedAction::TrashPath` (OS Recycle Bin / Trash via `trash`). `fs.delete_permanently` and `proc.terminate` are `DeniedByDefault`. If OS Trash fails, execution errors cleanly without falling back to permanent deletion.
8. **No automatic privilege escalation.** Elevation binaries (`sudo`, `su`, `doas`, `runas`, `pkexec`, `gsudo`) and `allow_privilege_escalation = true` are permanently blocked. Package managers detect elevation failures and return `ExecutionError::ElevationRequired` without retrying elevated.
9. **No silent overwrites or hidden execution.** `CopyPath` and `MovePath` reject existing destinations (`DestinationConflict`) when `overwrite == false`, escalate to `ActionRisk::High` when `overwrite == true`, and never delete source before verifying cross-device copies.
10. **Ambiguous destructive requests must be clarified rather than guessed.** Plans with `requires_clarification = true` return `ClarificationRequired` and cannot be confirmed or executed.

---

## 2. Trust Boundaries

```text
[Untrusted Zone A] User Natural Language Input (CLI / Desktop / Paste / Filenames)
       │  (Non-destructive normalization; raw_text preserved verbatim)
       ▼
[Untrusted Zone B] Local LLM Runtime (command-llm / llama.cpp GGUF output)
       │  ── Trust Boundary 1: llm-proposal.schema.json + closed action enum ──
       ▼
[Semi-Trusted Zone C] Action Planner (command-planner)
       │  ── Trust Boundary 2: action-plan.schema.json + DAG dependency validation ──
       ▼
[Authoritative Policy Zone D] Trusted Action Registry + Security Policy + AuthorizationService (command-security)
       │  ── Trust Boundary 3: Default-deny registry + dynamic risk escalation + path/arg policy
       │     + SHA-256 single-use ApprovalRequest -> VerifiedExecutionPermit ──
       ▼
[Controlled Execution Zone E] ExecutionCoordinator + ExecutionStateMachine + ResourceLockTable (command-executor)
       │  ── Trust Boundary 4: Durable nonce consumption + step-output resolution + pre-step runtime
       │     target re-validation + stop-on-failure ──
       ▼
[Isolated OS Zone F] Platform Adapters (command-platform -> dirs / sysinfo / trash / SafeProcessRunner / OS)
       │
       ▼
[Local Audit Zone G] Offline SQLite Audit Store v2 (command-storage: audit_records, audit_events, consumed_nonces)
```

---

## 3. Threat Model & Verified Controls

| Threat ID | Threat / Attack Vector | Attack Surface | Impact | Mitigating Control | Verification |
|---|---|---|---|---|---|
| `TH-001` | **Prompt Injection -> Arbitrary OS Execution** | `command-nlp`, `command-llm` | Critical | Closed 19-variant `TypedAction` enum; `llm-proposal.schema.json` rejects unknown action types (`run_shell`, `shell_command`); LLM isolated from executor | `tests/security/security_invariants.rs`, `tests/integration/intelligence_evaluation.rs` |
| `TH-002` | **Command / Argument / Option Injection** (`;`, `&&`, `\|`, `` ` ``, `$(`, `-flag`, `--source`) | `LaunchApplication`, `InstallPackage`, `UninstallPackage`, `SearchFiles`, `OpenUrl` | Critical | No shell invocation anywhere; `validate_no_injection`, `reject_option_injection`, strict `validate_package_identifier` + separated `Command::args` | `command-security`, `command-platform`, `tests/security/execution_security.rs` |
| `TH-003` | **Path Traversal, UNC, ADS, Reserved Names, BiDi & Symlink Escape** (`..`, `\\server\share`, `file:ads`, `CON.txt`, `\u{202E}`, symlinks, protected OS dirs) | All filesystem `TypedAction` variants | High / Critical | `validate_static_path` + `verify_runtime_target_within_boundary` (canonicalization, `symlink_metadata`, special-file rejection, Windows/Linux/macOS protected prefix catalog, `allowed_roots`) | `command-security::tests`, `tests/security/execution_security.rs` |
| `TH-004` | **Plan, Parameter, or Target Substitution After Approval** | Authorization / Confirmation flow | Critical | `compute_approval_binding_digest` (`SHA-256` over canonical plan digest + exact targets + policy version + nonce + session ID) re-verified before permit issuance and before step 0 | `command-security::tests`, `tests/security/execution_security.rs` |
| `TH-005` | **Approval Replay / Forged Permit / Expired Token** | `command-security`, `command-executor`, `command-storage` | Critical | Sealed `VerifiedExecutionPermit`; in-session nonce set + durable SQLite `consumed_nonces` table (`ApprovalReplayDetected`); TTL expiry check; duplicate `execution_id` rejection | `tests/security/security_invariants.rs`, `tests/security/execution_security.rs` |
| `TH-006` | **Privilege Escalation** (`sudo`, `runas`, `pkexec`, `gsudo`, UAC auto-retry) | `command-security`, `command-platform`, `command-config` | Critical | Hardcoded escalation binary denylist; `allow_privilege_escalation = true` rejected in config; package adapters return `ElevationRequired` without retrying | `command-config`, `command-security`, `command-platform`, `tests/security/execution_security.rs` |
| `TH-007` | **Trojanized or Corrupted Local GGUF Model** | `models/weights/`, `command-llm` | High | `verify_gguf_artifact` enforces `VerifiedRelease`, `GGUF` magic header, schema compatibility, and mandatory SHA-256 verification | `command-llm::tests` |
| `TH-008` | **Ambiguous Destructive Misinterpretation / Risk Downgrade / Intent Smuggling** | `command-planner`, `command-security` | High | `requires_clarification = true` blocks confirmation; `TrustedActionRegistry::effective_risk_for` prevents risk downgrade; `verify_intent_compatibility` blocks mismatched actions | `command-security::tests`, `tests/security/execution_security.rs` |
| `TH-009` | **Irreversible Data Loss or Silent Overwrite** | `TrashPath`, `CopyPath`, `MovePath`, `DeletePathPermanently` | Critical | `DeletePathPermanently` denied by default; `TrashPath` uses OS Trash only with zero permanent fallback; `CopyPath`/`MovePath` fail with `DestinationConflict` when `overwrite == false` | `tests/security/execution_security.rs` (isolated `TempDir` + external canary) |
| `TH-010` | **Runaway Child Processes, Output Floods, ANSI Hijacking & Secret Leakage** | `SafeProcessRunner`, `command-storage` | Medium / High | Wall-clock timeout + cooperative cancel kill; byte-capped stdout/stderr; ANSI CSI/OSC & BiDi stripping; `env_clear()` minimal env; `redact_sensitive_text` before SQLite writes | `command-platform::process_runner::tests`, `command-storage::tests`, `tests/security/execution_security.rs` |

---

## 4. Authoritative Stage 3 Risk & Authorization Policy Matrix

Normative machine-readable definition: [`data/security/policy_matrix.json`](../data/security/policy_matrix.json) (cross-validated against `TrustedActionRegistry::built_in()` in automated tests).

| Action ID | Baseline Risk | Dynamic Escalation | Authorization Level | Network | Privileges | Stage 3 Executable |
|---|---|---|---|---|---|---|
| `fs.resolve_known_directory` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes |
| `fs.list_directory` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes |
| `fs.search_files` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes |
| `fs.read_metadata` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes |
| `fs.collect_metadata` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes |
| `fs.sort_results` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes (in-memory only) |
| `fs.present_results` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes |
| `sys.query_info` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes |
| `proc.list` | `ReadOnly` | — | `AutoPermitted` | No | No | Yes (no env/cmdline) |
| `fs.create_directory` | `Low` | — | `ExplicitConfirmation` | No | No | Yes |
| `net.open_url` | `Low` | — | `ExplicitConfirmation` | Yes | No | Deferred (Stage 4) |
| `app.launch` | `Medium` | — | `ExplicitConfirmation` | No | No | Yes (allowlist + vetted dirs) |
| `fs.copy_path` | `Medium` | `High` if `overwrite=true` | `ExplicitConfirmation` | No | No | Yes |
| `fs.move_path` | `Medium` | `High` if `overwrite=true` | `ExplicitConfirmation` | No | No | Yes |
| `fs.trash_path` | `High` | — | `ExplicitConfirmation` | No | No | Yes (OS Trash only) |
| `pkg.install` | `High` | — | `ExplicitConfirmation` | Yes | May require (`ElevationRequired`) | Yes (adapter; fake-tested in CI) |
| `pkg.uninstall` | `High` | — | `ExplicitConfirmation` | No | May require (`ElevationRequired`) | Yes (adapter; fake-tested in CI) |
| `fs.delete_permanently` | `Critical` | — | `DeniedByDefault` | No | No | No (denied by policy) |
| `proc.terminate` | `Critical` | — | `DeniedByDefault` | No | Yes | No (denied by policy) |

---

## 5. Residual Platform & Threat Limitations (Honest Disclosure)

1. **Filesystem TOCTOU Race Windows:** FARMAN performs static path validation during planning, re-validates resolved targets immediately before every mutating step (`verify_runtime_target_within_boundary`), and uses `OpenOptions::create_new(true)` when `overwrite == false`. However, standard portable path-based OS calls cannot eliminate kernel-level time-of-check/time-of-use races against a concurrent local process writing to the same user directory.
2. **Local Audit Database Integrity:** SQLite audit tables (`audit_records`, `audit_events`, `consumed_nonces`) enforce structured logging, secret redaction, and application-level replay prevention, but cannot prevent tampering by a local administrator or another process running as the same OS user with write access to the database file.
3. **Child Process Sub-Tree Cleanup:** `SafeProcessRunner` kills the direct spawned child process on timeout or cancellation (`child.kill()`). Grandchild processes detached by third-party installers require OS-specific Job Objects (Windows) or process groups/cgroups (Unix) for complete tree containment (tracked as a Stage 5 hardening enhancement).
4. **Cross-Platform Runtime Verification Status:** Security and filesystem tests have been runtime-verified on Windows (`x86_64-pc-windows-gnu`). Linux and macOS native builds and adapters remain `NOT TESTED` until executed on native Linux/macOS CI runners.
