# ADR-008: FARMAN Product Identity vs Stable Internal Crate Namespace (`command-*`)

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 2 (Core & Intelligence Engine)

## Context

In Stage 2, the product's official user-facing identity transitioned from the working name `COMMAND` to **FARMAN** (*Universal Natural Language Command Intelligence* — *"Talk naturally. Let your system act."*). The workspace established in Stage 1 contains 14 tested Rust crates named `command-*` (`command-core`, `command-nlp`, `command-semantic`, `command-llm`, `command-planner`, `command-security`, `command-executor`, `command-platform`, `command-storage`, `command-i18n`, `command-config`, `command-app`, `command-cli`, `command-desktop`) referenced across `Cargo.toml`, tests, Stage 1 ADRs, and traceability tables.

## Considered Alternatives

1. **Rename all 14 Rust crate directories, package names, and Rust `use` paths to `farman-*` immediately:** Aligns internal identifiers with user branding, but introduces wide churn across 14 manifests, imports, tests, and historical Stage 1 ADR links with zero functional or security benefit.
2. **Keep `COMMAND` everywhere:** Violates the new official product identity in CLI, Desktop UI, and user-facing documentation.
3. **Adopt `FARMAN` for all user-facing surfaces (`farman` CLI binary, Desktop product name/identifier `local.farman.desktop`, localized strings, and documentation) while keeping internal Rust crate names (`command-*`) stable:** Delivers a clean, unambiguous user brand with zero migration breakage or mixed/broken Cargo dependencies.

## Decision

Adopt **Alternative 3**:
- User-facing product identity, CLI executable name (`farman`), Desktop app branding (`FARMAN`, `local.farman.desktop`), JSON Schema `$id`s (`https://farman.local/...`), localized EN/FA messages, and engineering documentation use **FARMAN** (noting previous working name `COMMAND` where historical traceability matters).
- Internal Cargo workspace package names (`command-*`) remain stable, tested, and unbroken. If a full internal crate rename to `farman-*` is ever desired before v1.0 public crate publishing, it will be executed as a dedicated isolated refactoring PR with full regression testing.

## Trade-offs & Consequences

- **Positive:** Zero broken crate graphs, zero Stage 1 test regressions, clean separation between marketing/product branding and internal library namespaces.
- **Negative:** Contributors see `command-*` crate names internally while shipping the `farman` CLI and `FARMAN` Desktop application; mitigated by documenting the mapping explicitly here and in `README.md` / `docs/ARCHITECTURE.md`.
