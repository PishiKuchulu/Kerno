# ADR-006: Isolated Cross-Platform OS Capability Abstraction (`command-platform`)

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 1 (Project Foundation & Governance)

## Context

Windows, Linux, and macOS differ significantly in path conventions, trash/recycle-bin APIs, process management, and application launching. Scattering `#[cfg(target_os = ...)]` blocks across planner, security, executor, or CLI code creates brittle, untestable platform regressions and prevents safe dry-run testing.

## Considered Alternatives

1. **Inline `#[cfg(target_os = ...)]` inside `command-executor`:** Couples execution orchestration, policy re-verification, and audit logging directly to OS syscalls, complicating testing.
2. **Shell-script dispatch per OS (`powershell` / `bash` / `osascript`):** Violates COMMAND's no-shell-interface security requirement and reintroduces quoting/injection vulnerabilities.
3. **Dedicated `PlatformCapabilities` hexagonal port in `command-core` implemented exclusively inside `crates/command-platform`:** Isolates `windows.rs`, `linux.rs`, and `macos.rs` modules behind one uniform trait, mandates separated argument arrays (`args: &[String]`) for process launches, and provides `DryRunPlatform` for deterministic side-effect-free previews and tests.

## Decision

Adopt **Alternative 3**: All OS-specific conditional compilation lives exclusively in `crates/command-platform`. In Stage 1, read-only introspection (`OsVersion`, `CurrentDirectory`, `ListDirectory`, `ReadFileMetadata`) and `DryRunPlatform` are active; mutating native OS methods return `ExecutionError::PlatformUnsupported` cleanly until Stage 3 implements and security-tests each OS backend.

## Trade-offs & Consequences

- **Positive:** Domain, planner, security, executor, CLI, and desktop crates compile identically on every OS without platform conditionals; unit/integration/security tests run deterministically on any host without touching real user files.
- **Negative:** Requires maintaining three OS modules (`windows.rs`, `linux.rs`, `macos.rs`) in parity during Stage 3, enforced by the 3-OS GitHub Actions CI matrix.

## Verification

- `tests/cross-platform/platform_abstraction.rs` validates host OS detection, read-only queries, Stage 1 mutation gating, and uniform `DryRunPlatform` simulation for Windows, Linux, and macOS.
