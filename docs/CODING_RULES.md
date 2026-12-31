# Coding Rules & Engineering Conventions — COMMAND

**Document Role:** Normative Code Quality, Style & Testing Standard  
**Project:** COMMAND — Universal Natural Language Command Engine

---

## 1. Rust Standards

- **Toolchain:** Stable Rust pinned via `rust-toolchain.toml` (`channel = "stable"`, components `rustfmt` and `clippy`), Rust Edition 2024.
- **Safety:** `unsafe_code = "forbid"` is enforced at workspace level in `Cargo.toml`.
- **No Panicking Production Paths:** Workspace Clippy lints deny `unwrap_used`, `panic`, `todo`, `unimplemented`, and `dbg_macro`. Propagate typed errors via `?` and `Result<T, E>`.
- **Formatting & Linting:** `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` must pass with zero warnings.
- **Error Handling:**
  - Define crate-scoped error enums with `thiserror::Error`.
  - Keep security/policy violation reasons structured (`PolicyViolationKind`) rather than opaque strings.
  - Never swallow errors silently on security, checksum, or audit paths.
- **Type Design:**
  - Use validated newtypes (`RequestId`, `PlanId`, `IntentId`, `ConfidenceScore`, `PlanDigest`) and closed enums (`TypedAction`, `ActionRisk`, `AuthorizationDecision`) for security-critical data.
  - Derive `Debug` on all public types (`missing_debug_implementations = "warn"`).
  - Mark pure getters and constructors `#[must_use]`.

## 2. TypeScript & React Standards (`apps/command-desktop`)

- **Strict Compiler Mode:** `strict: true`, `noUnusedLocals: true`, `noUnusedParameters: true`, `noFallthroughCasesInSwitch: true`, `noUncheckedIndexedAccess: true`.
- **No `any`:** Mirror Rust IPC contracts explicitly in `src/contracts.ts`; use discriminated unions matching Rust `serde` tags (`snake_case`).
- **Offline Assets Only:** Never load external CDN fonts, scripts, or analytics inside `index.html` or React components.
- **RTL/LTR Safety:** Always pass explicit `lang` and `dir` attributes; wrap filesystem paths, digests, and code tokens in `<bdi dir="ltr">`.

## 3. Architecture & Dependency Rules

- **Strict Acyclic Layering:** Follow the 5-layer dependency table in `docs/ARCHITECTURE.md` (`Layer 4 -> Layer 3 -> Layer 2 -> Layer 1 -> Layer 0`).
- **Centralized Workspace Dependencies:** Declare external crate versions once under `[workspace.dependencies]` in root `Cargo.toml` and inherit via `.workspace = true`.
- **Minimal Offline Dependencies:** Prefer pure Rust crates with minimal feature sets (`default-features = false` where defaults pull HTTP/TLS stacks like `jsonschema`). Every added crate must have a concrete justified use in the current stage.
- **Platform Isolation:** Never place `#[cfg(target_os = ...)]` outside `crates/command-platform`.

## 4. Naming Conventions

| Artifact | Convention | Example |
|---|---|---|
| Crate names | `command-<domain>` (`kebab-case`) | `command-security`, `command-i18n` |
| Rust modules / files | `snake_case` | `action.rs`, `windows.rs` |
| Rust types / traits / enums | `UpperCamelCase` | `VerifiedExecutionPermit`, `TypedAction` |
| JSON fields & enum tags | `snake_case` | `overall_risk`, `confirmation_required` |
| Intent IDs | lowercase dotted `domain.verb` | `file.list`, `system.info` |
| JSON Schema files | `<contract-name>.schema.json` | `action-plan.schema.json` |
| ADR files | `ADR-NNN-short-kebab-title.md` | `ADR-005-typed-action-representation-and-validation.md` |
| TypeScript components | `UpperCamelCase.tsx` | `App.tsx`, `PlanPreview.tsx` |

## 5. Documentation Conventions

- Every crate root (`src/lib.rs`) begins with a `//!` module doc comment stating its responsibility, architectural/security invariants, and current implementation vs scaffold status.
- Public functions with non-trivial invariants or failure modes include concise `///` doc comments.
- Do not duplicate normative rules across multiple Markdown files; cross-link the owning document (`docs/PFP_AUTHORITY_MATRIX.md`).

## 6. Testing Conventions

- **Unit Tests:** Co-located in `#[cfg(test)] mod tests` inside each crate, returning `Result<(), Box<dyn std::error::Error>>` where helpful so tests remain `unwrap`-free.
- **Integration Tests:** `tests/integration/` validating cross-crate pipelines, bilingual normalization, schema compliance, and SQLite persistence.
- **Security Tests:** `tests/security/` asserting 100% rejection of prompt injection, shell proposals, forged/expired permits, tampered digests, traversal, escalation, and ambiguous destructive plans.
- **Cross-Platform Tests:** `tests/cross-platform/` verifying uniform behavior of `PlatformCapabilities` across Windows, Linux, and macOS contracts.
- **Zero Side Effects in Automated Tests:** Use `SqliteAuditStore::in_memory()`, `DryRunPlatform`, and `tempfile` so tests never mutate host user directories.
