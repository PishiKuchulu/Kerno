# System Design — COMMAND

**Document Role:** Technical System Design  
**Project:** COMMAND — Universal Natural Language Command Engine  
**Stage:** Stage 1 (Project Foundation, Architecture & Governance)

---

## 1. System Design Principles

1. **Core Independence (Hexagonal Architecture):** `command-core` holds all domain value objects, typed actions, serialization contracts, and port traits without knowing about SQLite, Tauri, Clap, `llama.cpp`, or host OS syscalls.
2. **Make Illegal States Unrepresentable:** Security-sensitive values use validated Rust newtypes (`ConfidenceScore`, `IntentId`, `PlanDigest`), closed enums (`TypedAction`, `ActionRisk`, `AuthorizationDecision`), and sealed permits (`VerifiedExecutionPermit`) with private constructors.
3. **Non-Destructive Bilingual Pipeline:** Every request preserves `UserRequest.raw_text` verbatim. Normalization produces a derived `NormalizedRequest.normalized_text` alongside an explicit `transformations_applied` audit trail.
4. **Tiered Intelligence by Cost & Determinism:** Resolve predictable commands in milliseconds via deterministic Fast NLP before touching semantic matching or local LLM inference.
5. **Fail-Closed Everything:** Missing model checksums, schema mismatches, unknown action types, expired authorizations, digest mismatches, or ambiguous destructive intents always fail closed and never guess or silently degrade security.
6. **Single Shared Composition Root:** CLI and Desktop GUI consume the exact same `CommandApplication` facade (`command-app`), eliminating policy drift between surfaces.

## 2. Component Responsibilities

| Component | Primary Responsibility | Stage 1 Status |
|---|---|---|
| `command-core` | Canonical domain types, `ContractEnvelope<T>`, `PlanDigest` (SHA-256), error taxonomy, and port traits | Implemented |
| `command-config` | TOML loading, typed configuration, and non-waivable security invariant checks | Implemented |
| `command-i18n` | Bilingual (`en`/`fa`) catalogs, script/direction detection, Unicode NFC & Persian/Arabic normalization | Implemented |
| `command-nlp` | Tier-1 deterministic normalization pipeline and fast rule-based intent/entity parsing | Baseline implemented; full grammar Stage 2 |
| `command-semantic` | Tier-2 offline semantic corpus loader and similarity matcher interface | Contract & scaffold implemented; matching Stage 2 |
| `command-llm` | Local model manifest schema validation, GGUF header + SHA-256 verification, untrusted LLM JSON validation, `llama.cpp` boundary | Verification & boundary implemented; inference Stage 2 |
| `command-planner` | Confidence-based tier router, typed `ActionPlan` synthesis, `action-plan.schema.json` validation, clarification fallback | Implemented (Stage 1 intents); expands Stage 2 |
| `command-security` | Threat policy enforcement, risk matrix, path/argument/URL/app validation, `PlanDigest`-bound `VerifiedExecutionPermit` | Core invariants implemented; OS symlink hardening Stage 3 |
| `command-executor` | Permit verification, dry-run simulation, typed OS dispatch via `PlatformCapabilities`, mandatory audit logging | Implemented |
| `command-platform` | OS-isolated Windows/Linux/macOS capability adapters + `DryRunPlatform` | Read-only & dry-run implemented; mutating ops Stage 3 |
| `command-storage` | Bundled SQLite WAL-mode audit store, schema migration, credential redaction | Implemented |
| `command-app` | Shared Application API unifying all crates for CLI and Desktop | Implemented |
| `command-cli` | Clap CLI surface (`plan`, `model status`, `config check`, `doctor`, `--json`) | Foundation implemented; interactive exec Stage 4 |
| `command-desktop` | Tauri 2 IPC bridge DTOs/handlers + strict TypeScript/React RTL/LTR contract shell | Bridge & TS scaffold implemented; full GUI Stage 4 |

## 3. End-to-End Request Data Flow

```text
User Input (Persian / English / Mixed)
   │
   ▼
[1] UserRequest (immutable raw_text, RequestId, RequestSource, timestamp)
   │
   ▼
[2] BilingualNormalizer (command-nlp + command-i18n)
    ├── ScriptLanguageDetector -> DetectedLanguage (primary, script, direction)
    └── normalize_bilingual_text -> NormalizedRequest (original_text preserved verbatim)
   │
   ▼
[3] Hybrid Intelligence Router (command-planner)
    ├── Tier 1: FastNlpParser (if score >= fast_nlp_threshold -> accept)
    ├── Tier 2: OfflineSemanticEngine (if score >= semantic_threshold -> accept)
    ├── Tier 3: LocalLlmBoundary -> LlmStructuredProposal (validated via llm-proposal.schema.json)
    └── Unresolved/Ambiguous -> Clarification IntentAssessment
   │
   ▼
[4] DefaultActionPlanner (command-planner)
    ├── Synthesizes closed TypedAction steps + bilingual preview descriptions
    └── Validates serialized ActionPlan against data/schemas/action-plan.schema.json
   │
   ▼
[5] DefaultSecurityPolicy (command-security)
    ├── Static checks (null bytes, path traversal, protected OS dirs, injection, escalation, allowlists)
    ├── Computes SHA-256 PlanDigest over canonical ActionPlan JSON
    ├── Maps ActionRisk -> AutoPermitted | ConfirmationRequired | ClarificationRequired | BlockedByPolicy
    └── Emits AuditRecord (plan stage) to SqliteAuditStore
   │
   ▼
[6] Preview & Interactive Authorization (CLI / Desktop GUI)
    ├── Displays bilingual preview, target paths, risk badge, reversibility, PlanDigest
    └── User confirms (binding exact PlanDigest + TTL) -> VerifiedExecutionPermit
   │
   ▼
[7] SafeActionExecutor (command-executor)
    ├── Re-verifies PlanDigest, expiration, risk vs grant, and static policy
    ├── Dispatches TypedAction -> PlatformCapabilities (or DryRun simulation)
    └── Writes mandatory execution AuditRecord to SqliteAuditStore
```

## 4. State Management

- **Stateless Domain Pipeline:** Request normalization, planning, and security evaluation are pure/deterministic given a `CommandConfig` and corpus snapshot — avoiding hidden mutable global state.
- **Persistent Local State (SQLite):** Stored locally in `command_audit.sqlite` (WAL mode, foreign keys enabled, versioned `schema_migrations` table). All queries are strictly parameterized.
- **Configuration State (TOML):** Loaded once at startup and validated immutably; security-critical flags (`require_sha256_verification = true`, `allow_privilege_escalation = false`) cannot be relaxed via config.
- **Authorization State (Ephemeral, Time-Bounded):** Confirmations are bound to a single `PlanId` + `PlanDigest` and expire after `authorization_ttl_seconds` (default 120 s, max 3600 s). No blanket "approve all future destructive commands" session state is allowed.
- **Model Runtime State:** Tracked explicitly via `ModelRuntimeState` (`NotInstalled`, `ManifestInvalid`, `ChecksumMismatch`, `IncompatibleVersion`, `InstalledNotLoaded`, `Loading`, `Ready`, `Degraded`, `Unavailable`).

## 5. Error Handling Strategy

- **Typed Errors Everywhere:** Library crates use `thiserror::Error` with structured, non-panicking `Result<T, E>` returns. `unwrap()`, `panic!()`, `todo!()`, and `unimplemented!()` are denied by workspace Clippy lints.
- **Error Ownership:**
  - `DomainError` (`command-core`): invariant violations on value types and contract versions.
  - `ExecutionError` (`command-core`): policy violations (`PolicyViolationKind`), digest mismatch, expired confirmation, platform failures, audit errors.
  - Crate-local errors (`ConfigError`, `StorageError`, `ModelError`, `SemanticCorpusError`): mapped cleanly into `AppError` at the `command-app` boundary.
- **Safe User Presentation:** Internal stack traces or filesystem secrets are never leaked to end-user error banners; errors map to localized English/Persian messages with actionable remediation hints.

## 6. Extensibility

- **Adding a New Action:** Add a variant to `TypedAction` in `command-core`, update `baseline_risk()` / `referenced_paths()`, add schema enum entry in `data/schemas/`, add security validation rules in `command-security`, add OS adapter method in `command-platform`, and add security + cross-platform tests. Rust's exhaustive `match` guarantees no layer silently misses a new action.
- **Replacing the Local Model:** Add or update an entry in `models/manifest/models.manifest.json` with a verified SHA-256 digest and install the `.gguf` file into `models/weights/`. Zero code changes required in `command-core`, `command-planner`, `command-security`, or `command-executor`.
- **Adding a New Language:** Extend `LanguageCode`, add locale catalog JSON under `data/locales/`, intent/synonym corpora under `data/intents/` and `data/synonyms/`, and script normalization in `command-i18n`.

## 7. Performance Considerations

- **Fast Path Isolation:** Tier-1 Fast NLP avoids loading model weights or running vector inference for common deterministic commands (targeting < 50 ms p95 in Stage 2).
- **Lazy Model Loading:** `ModelLifecycleManager::inspect_status()` verifies manifests and checksums on demand without allocating model RAM until Tier-3 fallback is triggered.
- **Lean Dependencies:** Offline `jsonschema` (`default-features = false`, zero HTTP/TLS), bundled SQLite, zero heavyweight async runtime in Stage 1.
- **Streaming SHA-256:** `verify_gguf_artifact()` hashes GGUF files in 8 KiB buffered chunks so multi-hundred-megabyte models verify with constant memory overhead.
