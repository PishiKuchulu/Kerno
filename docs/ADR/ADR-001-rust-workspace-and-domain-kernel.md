# ADR-001: Acyclic Multi-Crate Rust Workspace & Pure Domain Kernel (`command-core` + `command-app`)

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 1 (Project Foundation & Governance)

## Context

COMMAND spans 11 specialist technical concerns (NLP, semantic matching, local LLM inference, planning, security policy, execution, platform adapters, SQLite storage, i18n, config, and CLI/Desktop presentation). If a single `command-core` crate owns both shared domain types (`UserRequest`, `ActionPlan`, `ExecutionError`) AND top-level orchestration calling sibling crates (`command-nlp`, `command-llm`, `command-executor`), Cargo's crate graph creates a circular dependency.

## Considered Alternatives

1. **Single monolithic crate with internal modules:** Simplest `Cargo.toml`, but allows presentation code, LLM adapters, or NLP layers to accidentally import `command-platform` or `command-executor` without compiler-enforced boundaries.
2. **Duplicate DTO definitions per crate:** Avoids cycles, but causes schema drift, repetitive conversion glue, and inconsistent risk/authorization definitions.
3. **Pure Leaf Domain Kernel (`command-core`) + Composition Root (`command-app`):** `command-core` owns all canonical domain types, versioned envelopes, and hexagonal port traits with zero workspace dependencies; all specialist crates depend downward on `command-core`; `command-app` composes them into one Application API for CLI and Desktop.

## Decision

Adopt **Alternative 3**: a 14-member Cargo workspace organized into 5 strictly acyclic layers (`Layer 4 Presentation -> Layer 3 command-app -> Layer 2 Composed Engines -> Layer 1 Foundation Adapters -> Layer 0 command-core`), with centralized `[workspace.dependencies]` and `[workspace.lints]` (`unsafe_code = "forbid"`, `unwrap_used = "deny"`, `panic = "deny"`).

## Trade-offs & Consequences

- **Positive:** Cargo enforces architectural boundaries at compile time (`command-llm` literally cannot import `command-executor` or `command-platform`; `command-cli` and `command-desktop` cannot bypass `command-app`). Incremental compilation stays fast because editing a specialist crate does not recompile unrelated adapters.
- **Negative:** Adds one thin composition crate (`command-app`) beyond the initial 11-crate sketch and requires small trait-object adapters at the composition root.

## Verification

- `cargo metadata --no-deps` confirms an acyclic 14-member workspace graph.
- `cargo clippy --workspace --all-targets -- -D warnings` enforces workspace safety lints across all crates.
