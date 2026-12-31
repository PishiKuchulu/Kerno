# Five-Stage Engineering Roadmap — COMMAND

**Document Role:** Delivery Roadmap & Stage Gate Plan  
**Project:** COMMAND — Universal Natural Language Command Engine  
**Current Stage:** Stage 4 Complete on Windows 11 (Desktop Tauri 2 + React + CLI Verified; Stage 5 Final Cross-Platform Release Pending Live GGUF Weights, Multi-OS CI & Installers)

---

## Stage Overview

| Stage | Name | Primary Deliverable | Status |
|---|---|---|---|
| **Stage 1** | Project Foundation & Governance | Cargo workspace, canonical domain types, module contracts, JSON schemas, security engine baseline, SQLite audit baseline, CLI/Desktop scaffolds, engineering docs, ADRs, CI & test suites | **Complete (Verified)** |
| **Stage 2** | Core & Intelligence Engine | Bilingual Fast NLP grammar & entity extractors (< 50 ms p95), offline Semantic Intent Engine, Intelligence Router, Multi-step Action Planner, pure-Rust GGUF inspector & `llama.cpp` subprocess runtime boundary, 60-case evaluation corpus & benchmarks | **Complete (29/30 PASS; `INT-017` live GGUF weights external blocker)** |
| **Stage 3** | Execution & Security | Trusted Action Registry & policy matrix, cryptographic single-use authorization, `ExecutionStateMachine` & `ExecutionCoordinator`, deadlock-free resource locking, real Windows/Linux/macOS OS & package adapters, reversible Trash-only deletion, zero-mutation dry-run preview, SQLite v2 audit events & replay nonces, comprehensive Stage 3 security suite | **Complete on Windows Host (`EXE-045` Linux & `EXE-046` macOS CI runners blocked locally)** |
| **Stage 4** | CLI & Desktop GUI | Native Tauri 2 + React 19 + TypeScript Desktop GUI (7 views, Persian RTL & English LTR, Light/Dark themes, backend-bound SHA-256 `ApprovalModal`, SQLite `ui_preferences`, native `.gguf` picker, async `spawn_blocking` IPC) + full CLI (`farman.exe`) | **Complete on Windows 11 with Documented Limitations** (`UI-001`–`UI-044` verified locally on Windows; live GGUF runtime & Linux/macOS native GUI untested locally) |
| **Stage 5** | Integration, Audit & Release | Cross-platform end-to-end integration tests (Scenarios A–J), independent security/privacy/offline audit, CycloneDX SBOM & licenses, `--release` Windows CLI bundle & verified SHA-256 manifest, final installers & release decision | **Pending Re-Run After Stage 4** (requires live GGUF benchmarking, Linux/macOS CI runs, and signed desktop installers) |

---

## Stage 1 — Project Foundation & Governance (Current)

**Objectives:**
- Inspect repository state and preserve existing workspace files.
- Establish acyclic 14-member Cargo workspace with pinned stable Rust toolchain and strict lints.
- Define all canonical shared types (`command-core`), versioned JSON schemas (`data/schemas/`), and explicit module contracts.
- Implement minimal buildable baselines for config, i18n/Persian normalization, security policy enforcement, SQLite audit storage, local model manifest/SHA-256 verification, shared `command-app` facade, CLI, and Desktop IPC bridge + TypeScript contract scaffold.
- Publish normative engineering documents, 7 ADRs, internal governance authority mapping, traceability matrix, tests, and cross-platform GitHub Actions CI.

**Explicit Stage 1 Non-Goals (Deferred to Later Stages):**
- Full bilingual NLP grammar coverage and entity extractors (Stage 2).
- Live `llama.cpp` inference execution and final GGUF model selection (Stage 2).
- Mutating native OS execution adapters (Stage 3).
- Full Tauri 2 WebView runtime window and complete React UI screens (Stage 4).

**Exit Gate:** `FND-001` through `FND-020` verified with command output evidence.

---

## Stage 2 — Core & Intelligence Engine

**Scope:**
- Expand `command-nlp` with full bilingual Persian/English intent grammar, entity extraction (`FilePath`, `DirectoryPath`, `ApplicationName`, `ProcessName`, `ByteSize`, `Count`, `Url`), and sub-50 ms p95 benchmarks.
- Implement offline `command-semantic` lexical/embedding similarity matching over expanded `data/intents/` and `data/synonyms/` corpora.
- Integrate `llama.cpp` CPU inference behind `LocalLlmRuntime` in `command-llm` with grammar-constrained JSON output matching `llm-proposal.schema.json`.
- Execute the empirical model benchmark suite (`docs/EVALUATION.md`) across compact candidates (`Qwen2.5 0.5B`, `Qwen2.5 1.5B`, `SmolLM2 1.7B`, and Persian-capable candidates), then lock `default_model_id` and verified SHA-256 digests in `models/manifest/models.manifest.json`.

**Planned Exit Gates:**
- Fast NLP p95 latency < 50 ms on evaluation corpus.
- >= 95% intent recognition accuracy and >= 95% entity extraction accuracy on bilingual evaluation corpus.
- Verified GGUF model loads offline with SHA-256 verification and emits schema-valid structured proposals only.

---

## Stage 3 — Execution & Security

**Scope:**
- Implement safe native OS adapters in `command-platform` for Windows, Linux, and macOS (native trash APIs, safe directory/file operations, process inspection/termination, allowlisted app launch using separated argv arrays).
- Harden `command-security` with canonicalized path resolution, symlink-escape detection, TOCTOU minimization, and OS-specific protected path catalogs.
- Expand `tests/security/` into a comprehensive adversarial corpus covering prompt injection, command injection, Unicode homoglyphs/bidi overrides, path traversal, symlink attacks, expired/replayed confirmations, and ambiguous destructive intents.

**Planned Exit Gates:**
- 0 unauthorized executions; 100% rejection of invalid/unauthorized action plans in adversarial security corpus.
- Cross-platform integration tests green on Windows, Linux, and macOS CI runners.

---

## Stage 4 — CLI & Desktop GUI

**Scope:**
- Complete `apps/command-cli` interactive workflows: bilingual preview rendering, confirmation prompts bound to `PlanDigest`, dry-run flags, history browsing, and model installation/verification subcommands.
- Activate `tauri = "2"` runtime in `apps/command-desktop/src-tauri` binding `DesktopIpcBridge` methods via `#[tauri::command]`.
- Build complete React + TypeScript Desktop GUI strictly conforming to `docs/UX_BIBLE.md`: RTL/LTR switching, command palette, step-by-step plan preview, high-risk confirmation modal, audit history explorer, model management panel, and WCAG 2.2 AA accessibility.

**Planned Exit Gates:**
- CLI and Desktop GUI achieve feature parity through `command-app` without duplicating domain logic.
- Frontend strict typecheck, component tests, RTL visual verification, and accessibility checks pass.

---

## Stage 5 — Integration, Audit & Release

**Scope:**
- Full end-to-end tests across Windows, Linux, and macOS combining live local model inference, policy enforcement, OS execution in sandboxed temp workspaces, and SQLite audit verification.
- Formal security review, dependency supply-chain audit (`cargo audit` / `cargo deny`), source cleanliness verification, and production compliance evidence bundle.
- Reproducible release packaging (CLI binaries, Tauri 2 desktop bundles, detached SHA-256 model manifest).

**Planned Exit Gates:**
- All mandatory security, build/runtime, artifact hygiene, and no-false-compliance gates verified at `RUNTIME_VERIFIED` level.
