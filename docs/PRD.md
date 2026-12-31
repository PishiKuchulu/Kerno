# Product Requirements Document (PRD) — COMMAND

**Document Role:** Product Requirements Specification  
**Project:** COMMAND — Universal Natural Language Command Engine  
**Stage:** Stage 1 (Project Foundation, Architecture & Governance)  
**Contract Schema Version:** `1.0.0`

---

## 1. Product Vision

COMMAND enables everyday users, developers, and power users on Windows, Linux, and macOS to perform operating-system tasks using natural Persian, English, or mixed Persian-English language — completely offline, with transparent previews, explainable risk assessments, and strict security authorization before any system state changes.

Unlike raw natural-language-to-shell translators that execute unverified shell strings, COMMAND is a **typed action execution engine**. Every user intent is converted into an auditable, schema-validated `ActionPlan` containing strictly typed operations evaluated by a fail-closed security policy.

## 2. Problem Statement

1. **Command-line friction & OS fragmentation:** Performing file, application, process, and system-inspection tasks across Windows, Linux, and macOS requires memorizing incompatible shell syntaxes and flags.
2. **Bilingual gap:** Existing natural-language desktop assistants primarily target English, mishandling Persian scripts, Arabic keyboard variants (`ي`/`ك`), Persian/Arabic numerals (`۰-۹`/`٠-٩`), Zero-Width Non-Joiner (`ZWNJ`), mixed Persian-English file paths, and RTL presentation.
3. **Cloud privacy & latency lock-in:** Sending local file paths, process names, and system requests to remote cloud LLMs exposes private desktop context and breaks offline operation.
4. **Unsafe AI execution:** Letting an LLM generate and run arbitrary shell strings creates severe command-injection, prompt-injection, and accidental data-destruction risks.

## 3. Target Users & Personas

| Persona | Profile | Primary Goals | Key Constraints |
|---|---|---|---|
| **P1 — Bilingual Knowledge Worker** | Persian/English speaker using Windows or macOS desktop GUI | Organize files, open apps, check system status in Persian or mixed Persian-English without memorizing terminal commands | Needs RTL-native UI, clear Persian previews, zero accidental file deletion |
| **P2 — Cross-Platform Developer** | Works across Linux, macOS, and Windows via CLI and desktop | Fast (< 50 ms) deterministic CLI actions, inspectable JSON plans, reproducible dry-runs, scriptable offline workflows | Refuses heavyweight cloud auth or telemetry; expects explicit exit codes and JSON contracts |
| **P3 — Security-Conscious Power User** | Privacy-sensitive user operating in air-gapped or local-only environments | Full offline execution, auditable SQLite command history, cryptographic confirmation binding for destructive actions, replaceable local GGUF models | Zero mandatory network calls; no hidden privilege escalation |

## 4. User Stories

| Story ID | Persona | User Story | Priority | Target Stage |
|---|---|---|---|---|
| `US-001` | P1, P2 | As a user, I can submit requests in Persian, English, or mixed Persian-English and have my original input preserved verbatim while normalized accurately for intent matching. | Must Have | Stage 1–2 |
| `US-002` | P2 | As a CLI user, I can preview the structured `ActionPlan`, risk classification, and authorization requirement before anything executes. | Must Have | Stage 1, 4 |
| `US-003` | P1 | As a desktop user, I see RTL-aware Persian previews and explicit confirmation dialogs showing exact target paths and reversibility before any mutating or destructive action runs. | Must Have | Stage 4 |
| `US-004` | P2, P3 | As a user, simple deterministic requests resolve locally via Fast NLP without invoking the LLM runtime. | Must Have | Stage 2 |
| `US-005` | P1, P3 | As a user, complex or paraphrased requests escalate offline to the Semantic Engine and then to a verified local GGUF model via `llama.cpp`. | Must Have | Stage 2 |
| `US-006` | P3 | As a security-conscious user, any attempt at shell injection, path traversal, protected system path modification, or privilege escalation is blocked and logged. | Must Have | Stage 1, 3 |
| `US-007` | P1, P3 | As a user, ambiguous destructive requests (e.g., "همه چیز رو پاک کن" / "delete everything") ask for clarification rather than guessing. | Must Have | Stage 1–3 |
| `US-008` | P3 | As a user, I can inspect local audit history in SQLite with sensitive token patterns automatically redacted. | Must Have | Stage 1, 4 |
| `US-009` | P2, P3 | As a user, I can inspect, verify (SHA-256), and replace the local GGUF model through a manifest without rebuilding COMMAND. | Must Have | Stage 1–2, 4 |

## 5. Functional Requirements

| Req ID | Requirement | Security-Sensitive | Target Stage |
|---|---|---|---|
| `FR-001` | Accept natural-language requests via shared `CommandApplication` API from both CLI (`command-cli`) and Desktop GUI (`command-desktop`). | No | Stage 1, 4 |
| `FR-002` | Detect language (`en`, `fa`, `mixed`, `unknown`), script profile, and visual text direction (`ltr`, `rtl`, `auto`). | No | Stage 1–2 |
| `FR-003` | Perform non-destructive Persian/Arabic Unicode normalization (NFC, `ي`/`ى`->`ی`, `ك`->`ک`, Persian/Arabic-Indic numerals -> ASCII on normalized copy, ZWNJ preservation) without mutating `UserRequest.raw_text`. | No | Stage 1–2 |
| `FR-004` | Implement hybrid 3-tier offline intelligence routing: Fast NLP -> Semantic Engine -> Local LLM fallback based on explicit confidence thresholds. | Yes | Stage 1–2 |
| `FR-005` | Synthesize strictly typed, schema-validated `ActionPlan` contracts (`data/schemas/action-plan.schema.json`) with bilingual (`en`, `fa`) previews and risk scores. | Yes | Stage 1–2 |
| `FR-006` | Treat all Local LLM outputs as untrusted JSON (`data/schemas/llm-proposal.schema.json`); reject raw shell commands or unallowlisted action types. | Yes | Stage 1–2 |
| `FR-007` | Classify every action step and plan using `ActionRisk` (`read_only`, `low`, `medium`, `high`, `critical`, `forbidden`) and enforce explicit confirmation bound to SHA-256 `PlanDigest` for mutating/destructive actions. | Yes | Stage 1, 3 |
| `FR-008` | Validate all paths, arguments, URL schemes, application allowlists, and reject path traversal, protected system paths, shell metacharacters, null bytes, and privilege escalation. | Yes | Stage 1, 3 |
| `FR-009` | Require clarification (never guess) when destructive intent is ambiguous or confidence is below threshold. | Yes | Stage 1–3 |
| `FR-010` | Execute verified plans exclusively through OS-isolated `PlatformCapabilities` adapters (Windows, Linux, macOS) using native APIs and separated argv arrays. | Yes | Stage 1, 3 |
| `FR-011` | Persist immutable, sensitive-token-redacted `AuditRecord` entries in local SQLite (`command-storage`). | Yes | Stage 1, 3 |
| `FR-012` | Load and validate TOML configuration (`command-config`) enforcing non-waivable security invariants (offline mode, SHA-256 verification, no privilege escalation). | Yes | Stage 1 |
| `FR-013` | Manage local GGUF model manifests, contract compatibility, GGUF magic header checks, and SHA-256 verification (`command-llm`) without bundling model weights into binaries. | Yes | Stage 1–2 |
| `FR-014` | Provide dry-run execution previews across CLI and Desktop before real execution. | No | Stage 1, 4 |

## 6. Non-Functional Requirements

| Req ID | Category | Measurable Target (Acceptance Goal) | Validation Stage |
|---|---|---|---|
| `NFR-001` | Offline Operation | 100% of core request processing, planning, security checks, execution, and audit logging operate with zero network connectivity and zero cloud API keys. | Stages 1–5 |
| `NFR-002` | Latency (Fast NLP) | Fast NLP Tier-1 p95 latency < 50 ms on target desktop CPU hardware (measured against defined corpus; not claimed in Stage 1). | Stage 2, 5 |
| `NFR-003` | Intent Accuracy | >= 95% intent recognition accuracy across the bilingual Persian/English evaluation corpus. | Stage 2, 5 |
| `NFR-004` | Entity Accuracy | >= 95% entity extraction accuracy across the bilingual evaluation corpus. | Stage 2, 5 |
| `NFR-005` | Security Enforcement | 0 unauthorized action executions; 100% rejection of invalid, tampered, expired, or unauthorized plans in the security test corpus. | Stages 1, 3, 5 |
| `NFR-006` | Cross-Platform Support | First-class compilation, test execution, and CI verification on Windows, Linux, and macOS. | Stages 1–5 |
| `NFR-007` | Bilingual & RTL UX | Full Unicode UTF-8 correctness, RTL/LTR layout switching, and WCAG 2.2 AA accessibility in Desktop UI. | Stage 4–5 |
| `NFR-008` | Reproducibility | Pinned Rust stable toolchain (`rust-toolchain.toml`), committed `Cargo.lock`, deterministic schema validation, reproducible CI builds. | Stages 1–5 |
| `NFR-009` | Maintainability | Zero circular crate dependencies, `#![forbid(unsafe_code)]`, Clippy clean (`-D warnings`), strict TypeScript mode. | Stages 1–5 |

## 7. Supported Platforms & Languages

- **Operating Systems:** Windows (x86_64), Linux (x86_64), macOS (Apple Silicon & x86_64).
- **Interfaces:** CLI (`command-cli`, Clap) and Desktop GUI (`command-desktop`, Tauri 2 + React + TypeScript).
- **Human Languages:** Persian (`fa`, RTL), English (`en`, LTR), and mixed Persian-English inputs (e.g., Persian sentences referencing Latin paths or application identifiers).

## 8. Offline-First Requirements

- Zero mandatory cloud inference, remote telemetry, online authentication, or external SaaS dependencies.
- Local SQLite database (`rusqlite` with bundled SQLite) stores audit records and command history.
- Local GGUF models are distributed as separately installable, SHA-256-verified artifacts referenced via `models/manifest/models.manifest.json`.
- If no local model is installed yet, COMMAND continues functioning safely in deterministic Tier-1/Tier-2 offline mode and reports `ModelRuntimeState::NotInstalled`.

## 9. Explicit Exclusions (Out of Scope)

- **No raw shell execution interface** driven by LLM prose.
- **No automatic privilege escalation** (`sudo`, `su`, UAC elevation, `runas`, `pkexec`).
- **No bundled multi-gigabyte model weights** inside application binaries or Git history.
- **No mandatory cloud backend, Kubernetes, Redis, or vendor-locked AI runtime** (no mandatory Google AX, Gemini runtime, or external agent framework runtime dependency).
- **No background hidden command execution** without preview/audit trace.
- **Mobile OS support (iOS/Android)** is excluded from initial release scope.

## 10. Stage-Level Acceptance Criteria

- **Stage 1 (Current):** All 20 Stage 1 Foundation gates (`FND-001` through `FND-020`) satisfied with verified build, formatting, lint, test, and typecheck evidence.
- **Stage 2:** Bilingual Fast NLP (< 50 ms p95), offline Semantic Engine, `llama.cpp` GGUF runtime, and empirical evaluation report on `data/evaluation/` meeting `NFR-002`–`NFR-004`.
- **Stage 3:** Full Windows/Linux/macOS platform adapters, hardened path canonicalization/symlink checks, and 100% pass rate on expanded adversarial security corpus (`NFR-005`).
- **Stage 4:** Complete CLI interactive confirmation workflow and Tauri 2 React/TypeScript Desktop GUI with RTL/LTR preview, confirmation dialogs, history view, and model manager.
- **Stage 5:** Cross-platform end-to-end integration audit, security compliance sign-off, reproducible release artifacts, and production readiness gate review.
