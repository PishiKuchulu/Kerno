# Architecture & Module Contracts — COMMAND

**Document Role:** Normative Technical Architecture & Crate Contract Specification  
**Project:** FARMAN — Universal Natural Language Command Intelligence *(Stage 1 working name: COMMAND)*  
**Stage:** Stage 3 (Secure Execution Engine, OS Integration & Security Enforcement)  
**Contract Schema Version:** `1.0.0`

---

## 1. High-Level Architecture

```mermaid
flowchart TD
    CLI["apps/command-cli (Clap CLI)"] --> APP["crates/command-app (Shared Application API)"]
    GUI["apps/command-desktop (Tauri 2 IPC + React/TS)"] --> APP

    APP --> CFG["crates/command-config (TOML)"]
    APP --> I18N["crates/command-i18n (FA/EN + Unicode)"]
    APP --> NLP["crates/command-nlp (Tier-1 Fast NLP)"]
    APP --> SEM["crates/command-semantic (Tier-2 Semantic)"]
    APP --> LLM["crates/command-llm (Tier-3 GGUF / llama.cpp)"]
    APP --> PLN["crates/command-planner (Router + ActionPlan)"]
    APP --> SEC["crates/command-security (Policy + Permit)"]
    APP --> EXE["crates/command-executor (Safe Executor)"]
    APP --> PLT["crates/command-platform (Win/Linux/macOS)"]
    APP --> STG["crates/command-storage (SQLite Audit)"]

    NLP --> I18N
    LLM --> CFG
    EXE --> SEC
    EXE --> STG

    CFG --> CORE["crates/command-core (Pure Domain Types + Ports)"]
    I18N --> CORE
    NLP --> CORE
    SEM --> CORE
    LLM --> CORE
    PLN --> CORE
    SEC --> CORE
    EXE --> CORE
    PLT --> CORE
    STG --> CORE
    APP --> CORE
```

### Architectural Refinement Over Conceptual Baseline

To prevent circular dependencies between shared domain types and application orchestration, the workspace separates:
- **`command-core`** (Layer 0): Pure domain kernel owning all canonical shared types, versioned envelopes, and hexagonal port traits with **zero workspace dependencies**.
- **`command-app`** (Layer 3): Thin composition root wiring the 10 specialist crates into one shared Application API consumed identically by `apps/command-cli` and `apps/command-desktop` (see [ADR-001](ADR/ADR-001-rust-workspace-and-domain-kernel.md) and [ADR-003](ADR/ADR-003-shared-core-cli-and-gui.md)).

---

## 2. Strict Dependency Direction (Acyclic Layers)

| Layer | Crates | Allowed Workspace Dependencies | Forbidden Workspace Dependencies |
|---|---|---|---|
| **Layer 0 — Pure Domain** | `command-core` | None | All sibling crates, OS APIs, SQLite, Clap, Tauri, llama.cpp |
| **Layer 1 — Foundation Adapters** | `command-config`, `command-i18n`, `command-platform`, `command-storage`, `command-semantic`, `command-planner`, `command-security` | `command-core` | Layer 2, Layer 3, Layer 4, sibling Layer 1 crates |
| **Layer 2 — Composed Engines** | `command-nlp` (`-> command-i18n`), `command-llm` (`-> command-config`), `command-executor` (`-> command-config, command-security, command-storage`) | `command-core` + listed Layer 1 deps | Layer 3, Layer 4, other Layer 2 crates |
| **Layer 3 — Application API** | `command-app` | `command-core` + Layers 1 & 2 | Layer 4 (`command-cli`, `command-desktop`) |
| **Layer 4 — Presentation Surfaces** | `command-cli`, `command-desktop` | `command-app`, `command-config`, `command-core` | Direct dependency on `command-platform`, `command-executor`, `command-security`, `command-llm`, `command-storage`, `command-nlp`, `command-semantic`, `command-planner` |

**Invariant:** Dependency edges strictly point downward (`Layer 4 -> Layer 3 -> Layer 2 -> Layer 1 -> Layer 0`). Circular dependencies are impossible by Cargo graph construction.

---

## 3. Shared Domain Type Ownership

Every canonical domain concept has **exactly one owner** (`command-core`). Duplicate domain definitions in downstream crates are forbidden.

| Domain Type | Owner Module | Purpose |
|---|---|---|
| `UserRequest`, `RequestId`, `RequestSource` | `command-core::types` | Immutable raw user request preserving `raw_text` verbatim |
| `DetectedLanguage`, `LanguageDetectionResult`, `LanguageCode`, `ScriptProfile`, `TextDirection` | `command-core::types` | Calibrated bilingual language, dominant grammar, script, and RTL/LTR direction metadata |
| `NormalizedRequest`, `ProtectedLiteral`, `Token`, `TokenKind`, `NormalizationStep`, `LocalizedText`, `TextSpan` | `command-core::types` | Non-destructive literal-preserving normalized copy, atomic tokens & transformation audit trail |
| `Intent`, `IntentId`, `IntentFamily`, `IntentDefinition`, `IntentMatch`, `IntentCategory`, `IntelligenceLayer`, `IntelligenceRoute` | `command-core::intent` | 12-family intent taxonomy, data-driven definitions, candidate matches & router outcome |
| `ExtractedEntity` (`Entity`), `EntityKind`, `EntityValue`, `EntitySource` | `command-core::intent` | Typed extracted entity with literal provenance and value union |
| `IntentConfidence`, `ConfidenceScore`, `ConfidenceBand`, `AmbiguityReport`, `IntentAssessment` | `command-core::intent` | Transparent separated intent/entity/language confidence & ambiguity evaluation |
| `IntelligenceResult`, `InferenceMetrics`, `RoutingDiagnostics`, `IntelligenceError` | `command-core::intent`, `error` | Complete Stage-2 intelligence output, per-stage microsecond timers, and bilingual errors |
| `ActionPlan`, `ActionStep`, `TypedAction`, `ActionParameter`, `ActionConstraint`, `PlanStatus`, `ActionPlanValidation`, `PlanId`, `StepId`, `PlanDigest` | `command-core::action` | Closed typed multi-step action plan (with `depends_on` DAG, zero shell strings) + SHA-256 digest |
| `ActionRisk`, `ActionAuthorization`, `AuthorizationDecision`, `AuthorizationActor`, `ApprovalRequest`, `ApprovalOutcome`, `ApprovalDecisionRecord`, `ApprovalProvider`, `NonInteractiveDenyProvider` | `command-core::action`, `authorization` | Ordered risk taxonomy, cryptographic single-use approval contracts & fail-closed non-interactive provider |
| `ActionDefinition`, `AuthorizationLevel`, `CapabilityRequirement`, `PlatformCapabilityEntry`, `PlatformSupportStatus` | `command-core::registry` | Trusted Action Registry definitions and honest per-OS capability matrix rows |
| `ExecutionResult`, `ExecutionStatus`, `ExecutionState`, `ExecutionStateMachine`, `StepExecutionResult`, `DryRunPreviewReport`, `DryRunStepPreview` | `command-core::action` | Formal execution lifecycle state machine, zero-mutation dry-run previews, and step-by-step outcomes |
| `FileSearchEntry`, `FileMetadataReport`, `ProcessEntry`, `SystemInfoReport`, `SystemDiskInfo`, `PackageManagerInfo` | `command-core::action` | Bounded read-only filesystem, process, system-info, and package-manager inspection DTOs |
| `ExecutionError`, `DomainError`, `PolicyViolationKind` | `command-core::error` | Canonical domain, policy, authorization-replay, elevation, conflict, timeout, and execution error types |
| `AuditRecord`, `AuditEvent`, `AuditEventKind`, `TargetPlatform` | `command-core::action`, `types` | Immutable redacted summary audit records and fine-grained execution lifecycle audit events |
| `ModelDescriptor`, `ModelManifest`, `GgufMetadataSummary`, `ModelRuntimeStatus`, `ModelRuntimeState`, `LlmStructuredProposal` | `command-core::model` | Local GGUF binary metadata, lifecycle state, and untrusted LLM proposal contract |
| `ContractEnvelope<T>`, `ContractKind`, `CONTRACT_SCHEMA_VERSION` | `command-core::contract` | Versioned (`1.0.0`) inter-module serialization envelope |

---

## 4. Versioned Serialization Contract

All structured payloads crossing intelligence, planner, security, executor, and Desktop IPC boundaries use `ContractEnvelope<T>` (`schema_version = "1.0.0"`, `contract_kind`, `correlation_id`, `producer`, `timestamp`, `payload`).

Normative JSON Schemas live under `data/schemas/` and are validated offline using `jsonschema` (`default-features = false`):
- `data/schemas/action-plan.schema.json` — Validates every `ActionPlan` emitted by `command-planner`.
- `data/schemas/llm-proposal.schema.json` — Validates untrusted JSON proposals parsed by `command-llm` (closed `action_type` allowlist; rejects any `run_shell` or unknown action).
- `data/schemas/model-manifest.schema.json` — Validates `models/manifest/models.manifest.json`.

Major-version mismatches fail closed via `ContractEnvelope::validate_version()`.

---

## 5. Complete Module Contracts

### 5.1 `crates/command-core`
- **Responsibility:** Pure domain types, `ContractEnvelope<T>`, `compute_plan_digest`, error types, and port traits (`LanguageDetector`, `TextNormalizer`, `NlpEngine`, `SemanticEngine`, `LocalLlmRuntime`, `ActionPlanner`, `SecurityPolicyEngine`, `ActionExecutor`, `PlatformCapabilities`, `AuditStore`, `Localizer`).
- **Public API Boundaries:** Re-exported types at crate root + `ports` module.
- **Allowed Dependencies:** `serde`, `serde_json`, `thiserror`, `uuid`, `chrono`, `sha2`, `hex`.
- **Forbidden Dependencies:** Any sibling crate, filesystem/process/OS crates, SQLite, HTTP clients, GUI/CLI frameworks.
- **Error Handling:** `DomainError`, `ExecutionError` via `thiserror`. No panics/unwraps.
- **Testing Responsibilities:** Value-type invariant validation, digest determinism, schema version compatibility.
- **Integration Requirements:** Single source of truth imported by all downstream crates.

### 5.2 `crates/command-config`
- **Responsibility:** Parse and validate offline TOML configuration (`CommandConfig`).
- **Public API Boundaries:** `CommandConfig`, section structs, `ConfigError`, `from_toml_str`, `load_from_file`, `validate`.
- **Allowed Dependencies:** `command-core`, `serde`, `toml`, `thiserror`.
- **Forbidden Dependencies:** Network, OS execution, SQLite, LLM, UI crates.
- **Input / Output:** TOML string or file path -> validated `CommandConfig`.
- **Error Handling:** `ConfigError::{Io, Parse, Validation}`; rejects attempts to disable SHA-256 verification or enable privilege escalation.
- **Testing Responsibilities:** Default offline validity, security invariant rejection tests, Persian locale config parsing.
- **Integration Requirements:** Consumed by `command-llm`, `command-app`, and `command-cli`.

### 5.3 `crates/command-i18n`
- **Responsibility:** Bilingual (`en`/`fa`) localization catalog, deterministic script/language detection, and non-destructive Unicode/Persian normalization.
- **Public API Boundaries:** `normalize_bilingual_text`, `ScriptLanguageDetector`, `BilingualCatalog`.
- **Allowed Dependencies:** `command-core`, `unicode-normalization`, `serde`, `serde_json`.
- **Forbidden Dependencies:** OS execution, storage, LLM, network, UI crates.
- **Input / Output:** `&str` / locale JSON -> `NormalizedTextResult`, `DetectedLanguage`, localized strings.
- **Error Handling:** Total/non-panicking detection and normalization; JSON parsing returns `serde_json::Error`.
- **Testing Responsibilities:** Arabic `ي`/`ك` -> Persian `ی`/`ک`, Persian/Arabic-Indic numerals, ZWNJ preservation, RTL/LTR/Mixed detection, immutability of source strings.
- **Integration Requirements:** Consumed by `command-nlp` and `command-app`.

### 5.4 `crates/command-nlp`
- **Responsibility:** Tier-1 deterministic normalization pipeline (`BilingualNormalizer`) and low-latency rule-based intent/entity extraction (`FastNlpParser`).
- **Public API Boundaries:** `BilingualNormalizer` (implements `TextNormalizer`), `FastNlpParser` (implements `NlpEngine`).
- **Allowed Dependencies:** `command-core`, `command-i18n`.
- **Forbidden Dependencies:** `command-llm`, `command-executor`, `command-platform`, `command-storage`, network/UI crates.
- **Input / Output:** `&UserRequest` -> `NormalizedRequest`; `&NormalizedRequest` -> `Option<IntentAssessment>`.
- **Error Handling:** Non-panicking optional match (`None` escalates to Tier 2).
- **Testing Responsibilities:** Bilingual deterministic rules, preservation of `original_text`, latency budget verification in Stage 2 (< 50 ms p95).
- **Integration Requirements:** Wired into `command-app` and invoked first by `command-planner::route_intelligence`.

### 5.5 `crates/command-semantic`
- **Responsibility:** Tier-2 offline semantic intent matching and bilingual intent corpus loading.
- **Public API Boundaries:** `IntentCorpus`, `IntentExample`, `OfflineSemanticEngine` (implements `SemanticEngine`), `SemanticCorpusError`.
- **Allowed Dependencies:** `command-core`, `serde`, `serde_json`, `thiserror`.
- **Forbidden Dependencies:** Network/cloud embedding APIs, `command-executor`, `command-platform`, UI crates.
- **Input / Output:** Corpus JSON -> `IntentCorpus`; `&NormalizedRequest` -> `Option<IntentAssessment>`.
- **Error Handling:** `SemanticCorpusError` on malformed corpus; unmatched requests return `None` to allow Tier-3 fallback.
- **Testing Responsibilities:** Corpus contract loading (Stage 1); offline similarity precision/recall against `data/evaluation/` (Stage 2).
- **Integration Requirements:** Wired into `command-app` as Tier-2 matcher.

### 5.6 `crates/command-llm`
- **Responsibility:** Local GGUF model manifest schema validation, contract version compatibility, GGUF magic header & SHA-256 verification, untrusted LLM proposal JSON Schema validation, and `llama.cpp` runtime boundary.
- **Public API Boundaries:** `parse_and_validate_manifest`, `parse_untrusted_llm_proposal`, `verify_gguf_artifact`, `ModelLifecycleManager`, `LocalLlmBoundary` (implements `LocalLlmRuntime`), `ModelError`.
- **Allowed Dependencies:** `command-core`, `command-config`, `jsonschema` (offline), `serde_json`, `sha2`, `hex`, `chrono`, `thiserror` (plus `llama.cpp` FFI crate in Stage 2 only).
- **Forbidden Dependencies:** `command-executor`, `command-platform`, `command-security` bypasses, cloud LLM HTTP SDKs.
- **Input / Output:** Manifest/GGUF files -> `ModelRuntimeStatus`; `&NormalizedRequest` -> `Result<LlmStructuredProposal, String>`.
- **Error Handling:** Typed `ModelError`; fails closed on missing hash, bad magic header, checksum mismatch, or schema violation.
- **Testing Responsibilities:** Manifest validation, GGUF header/SHA-256 tamper rejection, malicious shell proposal rejection; Stage 2 CPU latency/RAM/bilingual quality benchmarks.
- **Integration Requirements:** Wired into `command-app` as Tier-3 untrusted proposer; never invokes OS directly.

### 5.7 `crates/command-planner`
- **Responsibility:** Hybrid intelligence routing (`route_intelligence`), deterministic typed `ActionPlan` synthesis (`DefaultActionPlanner`), and `action-plan.schema.json` validation.
- **Public API Boundaries:** `RoutingThresholds`, `route_intelligence`, `validate_action_plan_schema`, `DefaultActionPlanner` (implements `ActionPlanner`).
- **Allowed Dependencies:** `command-core`, `chrono`, `serde_json`, `jsonschema` (offline).
- **Forbidden Dependencies:** `command-executor`, `command-platform`, `command-storage`, UI crates.
- **Input / Output:** `&NormalizedRequest` + `IntentAssessment` -> `Result<ActionPlan, ExecutionError>`.
- **Error Handling:** `ExecutionError::InvalidActionArguments` on schema failure; emits clarification plan when ambiguous.
- **Testing Responsibilities:** Tier escalation order, schema conformance of all generated plans, clarification behavior on low confidence.
- **Integration Requirements:** Consumed by `command-app`; output always passes into `command-security` before execution.

### 5.8 `crates/command-security`
- **Responsibility:** Authoritative fail-closed security policy engine, input/path/argument/URL/app validation, risk decision matrix, and cryptographic `PlanDigest`-bound `VerifiedExecutionPermit` issuance.
- **Public API Boundaries:** `PolicySettings`, `VerifiedExecutionPermit` (private fields), `DefaultSecurityPolicy` (implements `SecurityPolicyEngine`, `issue_auto_permit`, `confirm_and_issue_permit`).
- **Allowed Dependencies:** `command-core`, `chrono`, `uuid`.
- **Forbidden Dependencies:** `command-llm`, `command-platform`, `command-executor`, network/UI crates.
- **Input / Output:** `&ActionPlan` -> `Result<ActionAuthorization, ExecutionError>` / `Result<VerifiedExecutionPermit, ExecutionError>`.
- **Error Handling:** `ExecutionError::{PolicyViolation, UnauthorizedPlan, DigestMismatch, AuthorizationExpired, Cancelled}`.
- **Testing Responsibilities:** 100% rejection of traversal, protected OS paths, injection, privilege escalation, disallowed URL schemes, forged permits, tampered plans, expired confirmations, and ambiguous destructive requests.
- **Integration Requirements:** Mandatory gate between `command-planner` and `command-executor`.

### 5.9 `crates/command-platform`
- **Responsibility:** Sole owner of OS-specific `#[cfg(target_os = ...)]` code isolating Windows, Linux, and macOS capabilities behind `PlatformCapabilities`, plus `DryRunPlatform`.
- **Public API Boundaries:** `native_platform()`, `DryRunPlatform`.
- **Allowed Dependencies:** `command-core` (+ minimal OS-native crates scoped per target in Stage 3).
- **Forbidden Dependencies:** `command-llm`, `command-nlp`, `command-semantic`, `command-planner`, UI frameworks, raw shell execution helpers.
- **Input / Output:** Typed operation parameters -> typed results or `ExecutionError`.
- **Error Handling:** `ExecutionError::{PlatformUnsupported, PlatformOperationFailed}`.
- **Testing Responsibilities:** Host OS detection, read-only capability verification, Stage 1 gating of unimplemented mutations, multi-OS CI compilation & Stage 3 native tests.
- **Integration Requirements:** Consumed strictly by `command-executor` (and composed by `command-app`).

### 5.10 `crates/command-storage`
- **Responsibility:** Offline SQLite audit log and execution history persistence with schema migrations and sensitive-token redaction.
- **Public API Boundaries:** `SqliteAuditStore` (implements `AuditStore`), `StorageError`, `redact_sensitive_text`.
- **Allowed Dependencies:** `command-core`, `rusqlite` (`bundled`), `serde_json`, `thiserror`.
- **Forbidden Dependencies:** Remote database clients, cloud sync SDKs, `command-platform`, `command-llm`, UI crates.
- **Input / Output:** `&AuditRecord` -> persisted row; `limit` -> `Vec<AuditRecord>`.
- **Error Handling:** `StorageError` mapped cleanly to `ExecutionError::AuditPersistenceFailed` at trait boundary.
- **Testing Responsibilities:** In-memory and file-backed SQLite persistence, parameterized query safety, credential redaction.
- **Integration Requirements:** Consumed by `command-executor` and `command-app`.

### 5.11 `crates/command-executor`
- **Responsibility:** Execute ONLY security-verified `ActionPlan`s via `PlatformCapabilities`, support dry-run preview mode, and persist mandatory `AuditRecord`s.
- **Public API Boundaries:** `SafeActionExecutor<P, S, A>` (`execute_permitted` + `ActionExecutor` impl).
- **Allowed Dependencies:** `command-core`, `command-security`, `command-storage`, `chrono`, `uuid` (interacts with OS adapters strictly through `command-core::ports::PlatformCapabilities`).
- **Forbidden Dependencies:** `command-llm`, `command-nlp`, `command-semantic`, `command-planner`, CLI/GUI crates.
- **Input / Output:** `&VerifiedExecutionPermit` (or `&ActionPlan` + `&ActionAuthorization`) + `dry_run` -> `Result<ExecutionResult, ExecutionError>`.
- **Error Handling:** Re-verifies authorization before step 0; halts on first step failure and records audit outcome.
- **Testing Responsibilities:** Rejection of forged/expired/tampered authorizations, dry-run non-mutation, mandatory audit persistence.
- **Integration Requirements:** Invoked exclusively by `command-app`.

### 5.12 `crates/command-app`
- **Responsibility:** Shared Application API & composition root uniting all domain crates into a single facade for CLI and Desktop GUI.
- **Public API Boundaries:** `CommandApplication`, `PlanPreviewResponse`, `DoctorReport`, `AppError`.
- **Allowed Dependencies:** All Layer 0–2 workspace crates, `chrono`, `serde`, `thiserror`, `uuid`.
- **Forbidden Dependencies:** `clap`, `tauri`, GUI/WebView dependencies.
- **Input / Output:** `UserRequest` -> `PlanPreviewResponse`; confirmation -> `ExecutionResult`; diagnostics -> `DoctorReport`.
- **Error Handling:** Unified `AppError`.
- **Testing Responsibilities:** End-to-end integration tests (`tests/integration/`), security invariant suite (`tests/security/`), cross-platform suite (`tests/cross-platform/`).
- **Integration Requirements:** Single application entry point for both `apps/command-cli` and `apps/command-desktop`.

### 5.13 `apps/command-cli`
- **Responsibility:** Cross-platform Clap CLI surface (`command`) for planning, inspection, model status, config verification, and diagnostics.
- **Public API Boundaries:** CLI binary `command` (`plan`, `model status`, `config check`, `doctor`, `--lang`, `--json`, `--config`).
- **Allowed Dependencies:** `command-app`, `command-config`, `command-core`, `clap`, `serde_json`.
- **Forbidden Dependencies:** Direct use of `command-executor`, `command-platform`, `command-security`, `command-llm`, `command-storage`.
- **Testing Responsibilities:** CLI argument parsing, exit code behavior, JSON output schema verification (Stage 1 & Stage 4).

### 5.14 `apps/command-desktop` (`src-tauri` + React/TypeScript UI)
- **Responsibility:** Tauri 2 Desktop IPC bridge (`DesktopIpcBridge`) and RTL/LTR-aware React + TypeScript frontend scaffold.
- **Public API Boundaries:** Typed IPC handlers (`plan_command`, `execute_planned_command`, `get_model_status`, `get_doctor_report`, `list_audit_history`) + `src/contracts.ts`.
- **Allowed Dependencies:** Rust backend: `command-app`, `command-config`, `command-core`, `serde` (plus `tauri = "2"` activated in Stage 4). Frontend: `react`, `react-dom`, `typescript` (strict mode).
- **Forbidden Dependencies:** Direct OS execution or shell plugin in WebView capabilities (`capabilities/default.json` grants `core:default` only); direct use of `command-executor` or `command-platform`.
- **Testing Responsibilities:** Rust IPC bridge tests (`cargo test`), strict TypeScript checking (`npm run typecheck`), Stage 4 end-to-end UI & accessibility checks.

---

## 6. Local Model Architecture Boundary

- **Distribution:** GGUF model artifacts are never bundled in the binary or committed to Git. `models/manifest/models.manifest.json` catalogs candidates and verified releases.
- **Verification Gate:** `command-llm::verify_gguf_artifact()` requires `SelectionStatus::VerifiedRelease`, matching major `schema_compatibility`, valid `GGUF` magic header bytes, and exact streaming SHA-256 digest match before any `llama.cpp` load can proceed.
- **Inference Engine (Stage 2):** CPU-first `llama.cpp` integration behind `LocalLlmRuntime` trait so models and inference bindings remain replaceable without modifying `command-core`, `command-planner`, `command-security`, or `command-executor`.
- **Untrusted Output Quarantine:** Every model response must deserialize and validate against `data/schemas/llm-proposal.schema.json`. Any raw shell proposal, unknown action type, or schema error fails closed.

---

## 7. Platform Abstraction Architecture & Stage 3 Capability Matrix

- All `#[cfg(target_os = "...")]` blocks are confined exclusively inside `crates/command-platform/src/`.
- `PlatformCapabilities` exposes typed domain operations (`resolve_known_directory`, `list_directory`, `search_files`, `read_file_metadata_report`, `create_directory`, `copy_path`, `move_path`, `trash_path`, `launch_application`, `list_process_entries`, `query_system_info_report`, `discover_package_managers`, `install_package`, `uninstall_package`).
- Process launches and package manager operations strictly use `SafeProcessRunner` (`std::process::Command` with separated argv arrays, `env_clear()`, timeout, cooperative cancel kill, bounded sanitized output) — never shell string interpolation.
- `command-platform::platform_capability_matrix()` exposes honest per-OS status (`Implemented`, `Partial`, `Unsupported`, `NotTested`, `Blocked`). Linux and macOS adapters are implemented behind `#[cfg(target_os = "linux")]` / `#[cfg(target_os = "macos")]` and honestly marked `NotTested` until executed on native Linux/macOS CI runners.
- `fs.delete_permanently` and `proc.terminate` are `Unsupported` / `DeniedByDefault` across all platforms; `fs.trash_path` uses native OS Trash exclusively with zero permanent-delete fallback.

---

## 8. Architectural Constraints

1. `#![forbid(unsafe_code)]` is enforced workspace-wide (`Cargo.toml`). Any unavoidable FFI in Stage 2 (`llama.cpp`) or Stage 3 (OS APIs) must use safe, audited wrapper crates or require an explicit ADR before narrowing unsafe scope to an isolated adapter crate.
2. Zero mandatory cloud services, remote telemetry, or vendor lock-in.
3. Zero governance tooling or methodology generator code inside application crates (`crates/`, `apps/`).
4. All domain changes that affect IPC/JSON contracts must update `data/schemas/` and bump `CONTRACT_SCHEMA_VERSION` according to SemVer.

---

## Phase 7 — Core Intelligence Safety, Clause & Session Architecture

Phase 7 strengthened the standalone offline `KERNO_CORE` intelligence pipeline without introducing GGUF, `llama.cpp`, cloud AI, or new crates:

```text
User Request (CLI / Desktop IPC with optional session_id)
    |
    v
SessionContextStore (bounded in-memory TTL slots & correction revocation)
    |
    v
BilingualNormalizer (literal-preserving Persian/English + safe backtick paths)
    |
    v
Step 0A: Input Hygiene Gate (`command-nlp::hygiene`)
  - Unicode BiDi overrides (`U+202A..=U+202E`, `U+2066..=U+2069`) & C0 controls
  - Prompt injection & unquoted shell chaining (`&&`, `||`, `|`, `$(...)`, `; <cmd>`)
  - Harmless explanatory shell questions -> non-executable `UnsupportedIntent`
    |
    v
Step 0B: Clause Segmentation, Negation Scope & Explanatory Filter (`command-nlp::clauses`)
  - Separates explanatory/how-to questions from OS execution & state queries
  - Evaluates clause-local polarity (English, Persian, Mixed, `instead` carry-over)
  - Rejects purely negated or contradictory instructions (0 executable steps)
  - Records `excluded_negated_targets` for post-planning verification
    |
    v
Step 0C / Tier-1 Fast NLP & Tier-2 Offline Semantic Engine
  - Literal-masked keyword scoring (multi-dot filenames cannot trigger verbs)
  - 118 bilingual exemplars including 14 explicit negative (`unknown.unsupported`) exemplars
  - Safe multi-clause compound planning (`CreateDirectory + Copy/Move`, `SearchFiles + Copy/Move`)
    |
    v
Authoritative Security Policy (`command-security`) & Execution Coordinator (`command-executor`)
  - Percent-encoded traversal (`%2e%2e`) blocking, `$step:<id>` Copy/Move resolution,
    19 registered actions, SHA-256 bound single-use approvals, SQLite audit persistence
```
