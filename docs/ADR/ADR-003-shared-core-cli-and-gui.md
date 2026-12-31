# ADR-003: Single Shared Application Core Between CLI and Desktop GUI

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 1 (Project Foundation & Governance)

## Context

COMMAND exposes two first-class user surfaces: a scriptable cross-platform CLI (`apps/command-cli`) and an interactive Desktop GUI (`apps/command-desktop`). If each surface independently wires NLP, planning, security evaluation, confirmation checks, and audit storage, subtle security or behavioral divergence can emerge (e.g., CLI skipping redaction or Desktop applying different risk thresholds).

## Considered Alternatives

1. **CLI calls Desktop daemon over local HTTP/IPC:** Requires a background daemon, port management, and local IPC authentication even for simple offline CLI invocations.
2. **Duplicate orchestration logic inside `command-cli` and `command-desktop`:** High risk of policy drift and duplicated security bugs.
3. **In-process Shared Application Facade (`crates/command-app`):** Both binaries link `command-app::CommandApplication` directly in-process, calling identical `plan_request`, `execute_plan`, `model_status`, `list_history`, and `doctor` methods backed by identical `CommandConfig` and SQLite storage.

## Decision

Adopt **Alternative 3**: Both `apps/command-cli` and `apps/command-desktop/src-tauri` depend exclusively on `command-app`, `command-config`, and `command-core`. Presentation layers are strictly prohibited from importing `command-executor`, `command-platform`, `command-security`, `command-llm`, or `command-storage` directly.

## Trade-offs & Consequences

- **Positive:** Guaranteed behavioral and security parity across CLI and Desktop; zero daemon/socket attack surface; both surfaces share identical versioned `PlanPreviewResponse` and `DoctorReport` JSON schemas.
- **Negative:** Concurrent CLI + Desktop invocations share the local SQLite database file; mitigated by enabling SQLite WAL mode (`journal_mode = WAL`) in `command-storage`.

## Verification

- `apps/command-cli/Cargo.toml` and `apps/command-desktop/src-tauri/Cargo.toml` list only `command-app`, `command-config`, and `command-core` among internal workspace crates.
- Unit and integration tests exercise identical flows from both `RequestSource::Cli` and `RequestSource::DesktopGui`.
