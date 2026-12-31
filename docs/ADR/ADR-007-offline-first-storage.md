# ADR-007: Offline-First Local Audit & History Storage with Bundled SQLite

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 1 (Project Foundation & Governance)

## Context

COMMAND requires durable, offline-first local storage for command history and tamper-evident security audit logs (`AuditRecord`) across Windows, Linux, and macOS without requiring users to install or administer an external database server.

## Considered Alternatives

1. **Append-only JSONL flat files:** Zero binary dependencies, but poor concurrent write safety between CLI and Desktop, no transactional schema migrations, and slow filtered history queries in Stage 4 GUI.
2. **External database or embedded key-value store (sled/redb):** Either violates zero-infra local-first operation or lacks SQL indexing/ad-hoc audit querying maturity.
3. **Bundled SQLite via `rusqlite` (`features = ["bundled"]`):** Single local file, ACID transactions, WAL concurrency between CLI and Desktop, parameterized queries, versioned `schema_migrations`, in-memory mode (`Connection::open_in_memory()`) for zero-footprint tests, and no host `libsqlite3` installation dependency across Windows/Linux/macOS.

## Decision

Adopt **Alternative 3**: `crates/command-storage` implements `command-core::ports::AuditStore` via `SqliteAuditStore` using bundled SQLite in WAL mode with `foreign_keys = ON`, parameterized queries only, and mandatory credential redaction (`redact_sensitive_text`) prior to insertion.

## Trade-offs & Consequences

- **Positive:** Zero external database setup, identical SQLite version across all three OSes, fast indexed reverse-chronological history queries, effortless in-memory test isolation.
- **Negative:** Compiling bundled SQLite C source adds a few seconds to initial cold builds and requires a C toolchain (`gcc`/MinGW on Windows GNU, MSVC, clang/gcc on macOS/Linux). Verified working cleanly on the local Windows GNU toolchain.

## Verification

- `command-storage` unit tests and `tests/integration/pipeline_contracts.rs` verify offline in-memory SQLite schema migration, audit insertion, reverse-chronological retrieval, and sensitive token redaction.
