# Kerno — Phase 5 Independent Security, Privacy, Offline & Supply-Chain Audit

**Audit Date:** 2026-12-25  
**Version Audited:** `0.1.0`  
**Product:** Kerno *(historical working names: COMMAND / FARMAN)*  
**Audit Scope:** Complete integrated Rust workspace (14 crates), Tauri 2 Desktop binary (`kerno-desktop.exe`), React/TypeScript frontend (`apps/command-desktop`), CLI binary (`kerno.exe`), `Cargo.lock`, `apps/command-desktop/package-lock.json`, local SQLite v3 + legacy migration layer, offline isolation, and release artifacts.

---

## 1. Trust Boundary & Architecture Audit

| Boundary | Enforcement Mechanism | Verified Evidence |
|---|---|---|
| **User Input -> NLP/Planner** | `UserRequest::raw_text` immutable; literal spans protected during Persian/Arabic normalization | `tests/integration/stage5_e2e_release.rs`, `command-nlp` unit tests |
| **LLM -> Planner** | `llm-proposal.schema.json` + 8-stage validator; closed 19-variant `TypedAction` enum; `command-llm` cannot depend on `command-executor` or `command-platform` | `tests/security/security_invariants.rs`, `tests/integration/intelligence_evaluation.rs` (10/10 rejected), `stage5_e2e_release.rs` (Scenario F) |
| **Planner -> Security Policy** | Static `TrustedActionRegistry` (default-deny); `effective_risk_for` overrides caller risk downgrades; `verify_intent_compatibility` blocks intent smuggling | `tests/security/execution_security.rs` |
| **Policy -> Execution** | Private-field `VerifiedExecutionPermit`; SHA-256 `binding_digest` over plan + targets + policy v1 + single-use nonce + session; durable SQLite `consumed_nonces`; backend-owned `PendingProposalStore` | `tests/security/execution_security.rs`, `apps/command-desktop/src-tauri/src/lib.rs`, `stage5_e2e_release.rs` |
| **Executor -> OS Platform** | Deadlock-free `ResourceLockTable`, formal `ExecutionStateMachine`, pre-step `verify_runtime_target_within_boundary`, shell-free `SafeProcessRunner`, reversible `trash::delete` only | `tests/security/execution_security.rs`, `command-platform` unit tests |
| **CLI vs Desktop IPC Parity** | Both `command-cli` (`kerno.exe`) and `command-desktop` (`kerno-desktop.exe`) delegate all business logic exclusively to `command-app::CommandApplication` | `command-desktop::tests::scenario_i_desktop_ipc_and_cli_share_identical_policy_risk_and_contracts` |
| **Legacy Migration -> Kerno Storage** | `migrate_legacy_database` verifies `PRAGMA integrity_check = ok`, stages atomically via `.migrating.tmp` + `rename`, never overwrites existing Kerno DB, never deletes legacy source | `command-storage::migration::tests`, live Windows 11 `%APPDATA%` migration test |

---

## 2. Static Code & Hygiene Audit Results

- **`#![forbid(unsafe_code)]`:** Enforced workspace-wide; **`0`** `unsafe {` blocks across `crates/` and `apps/`.
- **Generic Shell Execution Check:** **`0`** occurrences of `Command::new("cmd"|"sh"|"bash"|"powershell"|"pwsh")`.
- **OS Isolation (`target_os`):** Strictly inside `crates/command-platform/`; **`0`** occurrences outside `command-platform`.
- **TODO / FIXME / HACK / Stub Audit:** **`0`** unresolved markers in `crates/` and `apps/`.
- **Internal Governance Leakage Audit:** **`0`** internal governance generator scripts or internal governance identifiers in runtime code or release artifacts.

---

## 3. Tauri 2 Desktop Security Audit (`apps/command-desktop/src-tauri`)

- **Identity:** `productName: "Kerno"`, `identifier: "local.kerno.desktop"`, `withGlobalTauri: false`.
- **Content Security Policy:** `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`.
- **Least-Privilege Capabilities (`capabilities/default.json`):** `["core:default", "dialog:allow-open"]` ONLY — zero shell, zero unrestricted filesystem, zero HTTP plugins.
- **Live Runtime Verification (Windows 11):** `kerno-desktop.exe` (`16.61 MB` `--release`) launched cleanly in `2.33 s`, rendered native window `"Kerno"` with Edge WebView2 (`23.53 MB` native working set), migrated `%APPDATA%\local.farman.desktop\farman_desktop.sqlite` safely, and exited gracefully (`exit 0`).

---

## 4. Dependency, License & SBOM Supply-Chain Audit

- **SBOM Generated:** [release/SBOM/kerno-0.1.0-sbom.cdx.json](../release/SBOM/kerno-0.1.0-sbom.cdx.json) (CycloneDX 1.5 JSON covering all Rust workspace + Tauri 2 crates and npm frontend packages).
- **License Inventory:** [release/LICENSES/THIRD_PARTY_LICENSES.md](../release/LICENSES/THIRD_PARTY_LICENSES.md) — **0** GPL/AGPL copyleft dependencies, **0** unknown licenses.
- **RustSec (`cargo-audit` / `cargo-deny`):** Not installed locally on this Windows host; configured in `.github/workflows/ci.yml` (`rustsec/audit-check@v2`) and required in CI prior to public release.

---

## 5. Offline-First & Privacy Audit

- **Zero Mandatory Cloud Dependencies:** Core NLP, Semantic Engine, Action Planner, Security Policy, Execution Coordinator, Desktop UI, CLI, and SQLite v3 persistence operate 100% offline.
- **Zero Hidden Telemetry / Silent Downloads:** No analytics, no remote accounts, no silent GGUF model downloads.
- **Credential Redaction:** `redact_sensitive_text` strips `Bearer`, `sk-`, `ghp_`, `api_key=`, `token=`, `password=`, `secret=` before SQLite persistence.
- **Residual Risks (Disclosed Honestly):** Portable `std::fs` TOCTOU windows, privileged local-admin SQLite tampering, detached child installer subtrees, and unexecuted local RustSec CVE scan (`cargo-audit`).
