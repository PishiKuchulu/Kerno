# PFP Governance Authority Matrix & Traceability — COMMAND

**Document Role:** Project-Specific Governance Authority Mapping & Requirement Traceability Matrix  
**Project:** FARMAN — Universal Natural Language Command Intelligence *(Stage 1 working name: COMMAND)*  
**Stage:** Stage 5 (Final Integration, Audit & Release Governance Matrix)

---

## 1. Governance Provenance & Scope Boundary

During Stage 1 repository discovery, the pre-existing archive `PFP_GENERATOR_V5_8_0.zip` (PFP v5.8.0) was detected in the workspace root (`c:\Users\Farzad\Desktop\Kerno\PFP_GENERATOR_V5_8_0.zip`) and inspected read-only without modifying or deleting it.

Per PFP v5.8.0 (`PFP_AUTHORITY_MATRIX.md`, `PFP_PRODUCTION_COMPLIANCE.md`, `PFP_GATE_REGISTRY.json`, `00_GENERATOR_PACK/13_PRODUCTION_COMPLIANCE.md`, `00_GENERATOR_PACK/16_SECURE_PROJECT_HANDOFF.md`, `00_GENERATOR_PACK/PFP_HARDENING_CONTRACT.md`, `00_GENERATOR_PACK/17_CAPABILITY_CONTINUITY.md`) and project governance requirements:

1. **Governance Only, Never Runtime:** PFP guides engineering governance, traceability, and acceptance gates. It is **NOT** a runtime, build, or Cargo dependency of COMMAND.
2. **Source Cleanliness (`SOURCE_CLEAN` / `PFP_GENERATOR_PRIVATE`):** Zero PFP generator scripts, schemas, templates, or internal terminology are embedded into COMMAND's application source code (`crates/`, `apps/`, `tests/`, `Cargo.toml`). `PFP_GENERATOR_V5_8_0.zip` is preserved untouched on disk and excluded from Git commits via `.gitignore`.
3. **No Vendor Lock-In:** No mandatory Google AX, Kubernetes, Redis, Gemini runtime, or external agent framework runtime dependency is introduced. Jev-related decisions remain untouched and undecided.
4. **Honest Verification Levels:** Every verification claim distinguishes:
   - `STATIC_VERIFIED` — file presence, formatting, lints, schema/type checks
   - `BUILD_VERIFIED` — workspace compilation (`cargo build`, `cargo check`)
   - `RUNTIME_VERIFIED` — executed test suites and observed binary behavior (`cargo test`, CLI smoke execution)

---

## 2. Project Authority Matrix

When documents or artifacts disagree, resolve conflicts using the authoritative owner in the table below. No derived summary or prose description may override its normative owner.

| Concern | Authoritative Project Artifact | Supporting / Derived Artifacts | Verification Level Required |
|---|---|---|---|
| **Governance Authority & Gate Rules** | `docs/PFP_AUTHORITY_MATRIX.md` (aligned to PFP v5.8.0 core principles & mandatory gates) | `docs/AGENTS.md`, Stage Audit Reports | `STATIC_VERIFIED` |
| **Product Requirements & Scope** | `docs/PRD.md` (`FR-*`, `NFR-*`, exclusions) | `README.md`, `docs/ROADMAP.md` | `STATIC_VERIFIED` + Traceability |
| **Technical Architecture & Crate Contracts** | `docs/ARCHITECTURE.md` + `crates/command-core` + `Cargo.toml` | `docs/DESIGN.md`, `docs/ADR/` | `BUILD_VERIFIED` + `RUNTIME_VERIFIED` |
| **Major Architectural Decisions** | `docs/ADR/ADR-001` through `ADR-010` | `docs/ARCHITECTURE.md` | `STATIC_VERIFIED` |
| **Security Controls & Risk Policy** | `docs/SECURITY.md` + `crates/command-security` + `data/security/policy_matrix.json` | `tests/security/security_invariants.rs`, `tests/security/execution_security.rs` | `RUNTIME_VERIFIED` (mandatory) |
| **Serialized Data Contracts** | `data/schemas/*.schema.json` + `crates/command-core/src/contract.rs` | `apps/command-desktop/src/contracts.ts` | `RUNTIME_VERIFIED` (jsonschema tests) |
| **Local Model Governance** | `models/manifest/models.manifest.json` + `crates/command-llm` | `models/README.md`, `docs/EVALUATION.md` | `RUNTIME_VERIFIED` (checksum/header tests) |
| **UX, Bilingual & RTL Behavior** | `docs/UX_BIBLE.md` + `crates/command-i18n` | `apps/command-desktop/src/`, `apps/command-cli/` | `RUNTIME_VERIFIED` (Stage 1 i18n; Stage 4 UI) |
| **Implementation Rules & Code Style** | `docs/CODING_RULES.md` + `docs/AGENTS.md` + `[workspace.lints]` | `.github/workflows/ci.yml`, `scripts/verify.*` | `STATIC_VERIFIED` (`fmt`, `clippy`, `tsc`) |
| **Evaluation & Quality Benchmarks** | `docs/EVALUATION.md` + `data/evaluation/` | Future Stage 2–5 benchmark reports | `RUNTIME_VERIFIED` (empirical runs only) |
| **Evidence & Audit Records** | Executed command outputs, CI logs, `docs/SECURITY_AUDIT_STAGE5.md`, `release/RELEASE_MANIFEST.json`, `release/SHA256SUMS.txt` | Stage 1–5 Acceptance Gate tables | Observed execution output only (never inferred) |

---

## 3. Mapping PFP v5.8.0 Mandatory Production Gates to COMMAND Stages

| PFP Mandatory Gate | COMMAND Enforcement Mechanism | Stage 1 Role | Final Release Requirement (Stage 5) |
|---|---|---|---|
| **Foundation Coherence (`V1–V9` principles)** | Acyclic workspace contracts, consistent PRD/Design/Architecture/Security/UX/ADR docs, traceability matrix | Active (`FND-001`–`FND-020`) | Maintained continuously |
| **Security Compliance Gate** | `command-security` fail-closed policy, `command-storage` secret redaction, no plaintext secrets in repo, `tests/security/` | Baseline verified (`RUNTIME_VERIFIED` on Stage 1 invariants) | Full adversarial corpus + audit (`RUNTIME_VERIFIED`) |
| **Build & Runtime Compliance Gate** | `cargo fmt`, `cargo clippy -D warnings`, `cargo build`, `cargo test`, `npm run typecheck`, CLI smoke checks | Executed locally + CI defined | Verified on Windows, Linux, and macOS (`RUNTIME_VERIFIED`) |
| **Artifact Hygiene Gate** | Strict `.gitignore`, no `.gguf` weights or `PFP_GENERATOR_V5_8_0.zip` in builds/Git, no dead placeholder crates | Enforced (`STATIC_VERIFIED`) | Release artifact manifest audit (`STATIC_VERIFIED`) |
| **No False Compliance Gate** | Explicit `Implemented` / `Scaffolded` / `Planned` / `Verified` / `Blocked` tags; `BenchmarkStatus::NotYetEvaluated`; no fabricated metrics | Enforced across all docs & manifests | Every claimed feature backed by end-to-end runtime evidence |

---

## 4. Initial Requirement Traceability Matrix (`FND-018`)

| Req ID | Requirement Summary | Owning Crate(s) / Module(s) | Automated Test(s) | Governing ADR / Doc | Stage Gate(s) | Stage 1 Status |
|---|---|---|---|---|---|---|
| `FR-001` | Shared Application API for CLI & Desktop GUI | `command-app`, `command-cli`, `command-desktop` | `command-app::tests`, `command-desktop::tests`, `command-cli::tests` | `ADR-003`, `ARCHITECTURE.md` | `FND-011`, Stage 4 | Implemented (foundation) |
| `FR-002` | Language, script & RTL/LTR direction detection | `command-i18n`, `command-core` | `command-i18n::tests`, `tests/integration/pipeline_contracts.rs` | `UX_BIBLE.md`, `PRD.md` | `FND-009`, Stage 2 | Implemented (baseline) |
| `FR-003` | Non-destructive Persian/Arabic normalization | `command-i18n`, `command-nlp` | `command-i18n::tests`, `command-nlp::tests`, `tests/integration/` | `PRD.md`, `DESIGN.md` | `FND-009`, Stage 2 | Implemented (baseline) |
| `FR-004` | Hybrid 3-tier offline intelligence routing | `command-planner`, `command-nlp`, `command-semantic`, `command-llm` | `command-planner::tests`, `tests/integration/` | `ARCHITECTURE.md`, `ADR-004` | `FND-005`, Stage 2 | Router implemented; Tier 2/3 engines Stage 2 |
| `FR-005` | Typed, schema-validated `ActionPlan` synthesis | `command-core`, `command-planner`, `data/schemas/action-plan.schema.json` | `command-planner::tests`, `tests/integration/` | `ADR-005`, `ARCHITECTURE.md` | `FND-006`, Stage 2 | Implemented (Stage 1 intents) |
| `FR-006` | Untrusted LLM JSON proposal quarantine | `command-llm`, `data/schemas/llm-proposal.schema.json` | `command-llm::tests`, `tests/security/security_invariants.rs` | `ADR-004`, `SECURITY.md` | `FND-007`, `FND-008`, Stage 2 | Implemented (contract & validator) |
| `FR-007` | Risk taxonomy, Trusted Action Registry & single-use SHA-256 approval binding | `command-core`, `command-security`, `command-executor`, `data/security/policy_matrix.json` | `command-security::tests`, `tests/security/security_invariants.rs`, `tests/security/execution_security.rs` | `ADR-005`, `ADR-010`, `SECURITY.md` | `FND-007`, `EXE-004`–`EXE-016` | Verified (Stage 3) |
| `FR-008` | Path, symlink, UNC/ADS/BiDi, argument, option-injection, URL, app & escalation validation | `command-security`, `command-config`, `command-platform` | `command-security::tests`, `command-config::tests`, `tests/security/execution_security.rs` | `SECURITY.md`, `ADR-005`, `ADR-010` | `FND-007`, `EXE-019`–`EXE-030` | Verified (Stage 3) |
| `FR-009` | Clarification required for ambiguous destructive plans | `command-planner`, `command-security` | `tests/security/security_invariants.rs`, `tests/security/execution_security.rs` | `SECURITY.md`, `UX_BIBLE.md` | `FND-007`, `EXE-006` | Verified (Stage 3) |
| `FR-010` | OS-isolated `PlatformCapabilities` (Win/Linux/macOS), reversible Trash-only delete & package adapters | `command-platform`, `command-executor` | `command-platform::tests`, `tests/cross-platform/platform_abstraction.rs`, `tests/security/execution_security.rs` | `ADR-006`, `ADR-010`, `ARCHITECTURE.md` | `FND-010`, `EXE-025`–`EXE-046` | Windows Verified; Linux/macOS CI Blocked Locally |
| `FR-011` | Offline SQLite v2 audit records, lifecycle events, replay nonces & secret redaction | `command-storage`, `command-executor`, `command-app` | `command-storage::tests`, `tests/integration/`, `tests/security/execution_security.rs` | `ADR-007`, `ADR-010`, `SECURITY.md` | `FND-005`, `EXE-012`, `EXE-038`–`EXE-039` | Verified (Stage 3) |
| `FR-012` | Validated TOML configuration with security invariants | `command-config` | `command-config::tests` | `ARCHITECTURE.md`, `SECURITY.md` | `FND-005`, `FND-019` | Implemented |
| `FR-013` | Local GGUF manifest & SHA-256 verification boundary | `command-llm`, `models/manifest/models.manifest.json` | `command-llm::tests`, `tests/integration/` | `ADR-004`, `EVALUATION.md` | `FND-008`, Stage 2 | Implemented (verification); inference Stage 2 |
| `FR-014` | Dry-run execution previews | `command-executor`, `command-platform`, `command-app`, `command-cli`, `command-desktop` | `command-app::tests`, `command-desktop::tests`, `tests/integration/` | `UX_BIBLE.md`, `DESIGN.md` | `FND-011`, Stage 4 | Implemented (foundation) |
| `NFR-001` | Offline-first core operation | All workspace crates | `cargo test --workspace` (offline `jsonschema`, bundled SQLite) | `PRD.md`, `ADR-004`, `ADR-007` | `FND-016`, Stage 5 | Verified (Stage 1) |
| `NFR-002`–`004` | Fast NLP < 50 ms p95; >= 95% intent & entity accuracy | `command-nlp`, `command-semantic`, `command-llm`, `data/evaluation/` | Planned Stage 2 benchmark harness | `EVALUATION.md` | Stage 2, Stage 5 | Planned (not yet evaluated) |
| `NFR-005` | 0 unauthorized executions; 100% security rejection | `command-security`, `command-executor` | `tests/security/security_invariants.rs` | `SECURITY.md` | `FND-019`, Stage 3, 5 | Stage 1 invariants verified |
| `NFR-006` | Cross-platform Windows/Linux/macOS support | `command-platform`, `.github/workflows/ci.yml` | `tests/cross-platform/`, GitHub Actions matrix | `ADR-006`, `ARCHITECTURE.md` | `FND-010`, `FND-015` | Local Windows verified; CI matrix ready |
| `NFR-008`–`009` | Reproducible builds, lints, strict typing, SBOM & verified checksums | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `tsconfig.json`, `release/` | `cargo fmt`, `cargo clippy --all-features`, `cargo test --all-features`, `cargo build --release`, `npm run typecheck`, `SHA256SUMS.txt` | `CODING_RULES.md`, `ADR-001`, `SECURITY_AUDIT_STAGE5.md` | `FND-014`, `REL-027`, `REL-041`–`047` | Verified on Windows (`NOT_READY` for full public release pending Stage 4 GUI, live GGUF, Linux/macOS CI) |
