# Coding Agent Rules & Engineering Workflow — COMMAND

**Document Role:** Repository-Wide Coding Agent Operating Brief  
**Project:** COMMAND — Universal Natural Language Command Engine  
**Applies To:** All contributors and autonomous coding agents working in this repository

---

## 1. Locked Technology Stack

| Layer | Technology | Rule |
|---|---|---|
| Core & Libraries | Stable Rust (edition 2024, MSRV 1.85+) | Workspace-managed dependencies; `#![forbid(unsafe_code)]` |
| Desktop Runtime | Tauri 2 (`apps/command-desktop/src-tauri`) | Least-privilege capabilities; WebView runtime activates in Stage 4 |
| Desktop Frontend | TypeScript (strict) + React (`apps/command-desktop/src`) | Zero remote CDN fonts/scripts; RTL/LTR bilingual support |
| CLI | Clap 4 (`apps/command-cli`) | Delegates strictly to `command-app` |
| Storage | Bundled SQLite (`rusqlite`) | Local offline file only; parameterized SQL only |
| Config | TOML (`toml`) | Validated via `CommandConfig::validate()` |
| Contracts | JSON + JSON Schema (`jsonschema`, `default-features = false`) | Versioned `ContractEnvelope<T>` + `data/schemas/*.json` |
| Local Inference | `llama.cpp` + GGUF (`crates/command-llm`) | Separate verified artifacts; CPU-first; activates in Stage 2 |

---

## 2. Hard Architectural & Security Boundaries

1. **Never weaken security controls.** Do not add a raw shell command variant to `TypedAction`, do not weaken path/argument validation, do not allow disabling SHA-256 verification, and do not permit privilege escalation.
2. **Respect crate dependency layers.**
   - `command-core` MUST have zero workspace dependencies.
   - `apps/command-cli` and `apps/command-desktop` MUST ONLY depend on `command-app`, `command-config`, and `command-core` (never directly on `command-platform`, `command-executor`, `command-security`, `command-llm`, or `command-storage`).
   - All `#[cfg(target_os = "...")]` OS branches belong strictly inside `crates/command-platform`.
   - `command-llm` MUST NOT depend on `command-executor` or `command-platform`.
3. **Preserve original user input.** Never mutate `UserRequest.raw_text`; all Persian/English normalization occurs on a derived copy inside `NormalizedRequest`.
4. **Offline-first & vendor-neutral.** Never introduce mandatory cloud APIs, external auth, remote telemetry, Kubernetes, Redis, or vendor-locked AI runtimes.
5. **No governance/generator leakage in application source.** Application crates (`crates/`, `apps/`, `tests/`, `Cargo.toml`) must remain idiomatic Rust/TypeScript project code with zero external governance tooling or generator internals embedded.
6. **Do not jump stages.** Work strictly within the active stage's scope (`docs/ROADMAP.md`) and avoid speculative abstractions or bloated placeholder code.

---

## 3. Mandatory Development Workflow

1. **Read contracts before editing:** Inspect `docs/ARCHITECTURE.md`, `docs/SECURITY.md`, and `crates/command-core` before introducing types or cross-crate changes.
2. **Single source of truth for types:** Add shared domain concepts only in `command-core` and update `data/schemas/` + `apps/command-desktop/src/contracts.ts` whenever serialized contracts change.
3. **Write tests alongside behavior:** Every security rule, normalization rule, or schema change requires automated tests in unit tests and/or `tests/integration/`, `tests/security/`, `tests/cross-platform/`.
4. **Honest status reporting:** Clearly distinguish `Implemented`, `Scaffolded`, `Planned`, `Verified`, and `Blocked`. Never claim a check or benchmark passed without executing it and observing its output.

---

## 4. Required Verification Commands Before Completing Any Task

Run all applicable checks and report actual observed outcomes:

```bash
cargo metadata --no-deps --format-version 1 > /dev/null
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace
```

When `apps/command-desktop` files change:

```bash
cd apps/command-desktop
npm run typecheck
```

Any failure in formatting, Clippy, compilation, unit/integration/security/cross-platform tests, or TypeScript strict checking blocks task completion.
