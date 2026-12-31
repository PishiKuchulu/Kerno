# ADR-005: Closed Typed Action Representation, Schema Validation & Digest-Bound Execution Permits

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 1 (Project Foundation & Governance)

## Context

Natural-language assistants that generate raw shell strings (`rm -rf ...`, `powershell ...`) suffer from catastrophic prompt-injection, command-injection, quoting, and OS portability bugs. Furthermore, interactive confirmation workflows are vulnerable to time-of-check/time-of-use (TOCTOU) bugs if an `ActionPlan` is mutated between preview and execution.

## Considered Alternatives

1. **Allowlist regex filtering over raw shell strings:** Fragile across shells (`cmd.exe`, PowerShell, bash, zsh), routinely bypassed via escaping/subshells/encoding tricks.
2. **Untyped JSON map actions (`{ "op": String, "args": Value }`):** Flexible, but loses compile-time exhaustiveness across planner, security policy, and OS platform adapters.
3. **Closed Rust `TypedAction` enum + JSON Schema validation + SHA-256 `PlanDigest`-bound `VerifiedExecutionPermit`:** Every allowed OS capability is an explicit typed Rust enum variant with typed fields and no raw shell variant. Every `ActionPlan` validates against `action-plan.schema.json`, receives a SHA-256 `PlanDigest`, and executes only when `command-security` issues a `VerifiedExecutionPermit` (private fields) whose digest, TTL, and risk-vs-actor rules are re-verified inside `command-executor`.

## Decision

Adopt **Alternative 3**:
- Define a closed `TypedAction` enum in `command-core` with baseline `ActionRisk` and `referenced_paths()` introspection.
- Validate untrusted LLM proposals against `data/schemas/llm-proposal.schema.json` and synthesized plans against `data/schemas/action-plan.schema.json` offline (`jsonschema` with `default-features = false`).
- Bind every `ActionAuthorization` to `compute_plan_digest(&plan)` (SHA-256) and enforce sealed `VerifiedExecutionPermit` + runtime re-verification in `SafeActionExecutor`.

## Trade-offs & Consequences

- **Positive:** Eliminates shell-injection classes by construction; Rust exhaustive matching guarantees every new action receives explicit risk classification, security validation, and cross-platform handling; TOCTOU plan tampering is cryptographically detected.
- **Negative:** Supporting a new OS capability requires an intentional code change across core, schema, security, and platform crates rather than ad-hoc prompt changes. This friction is an intentional security property.

## Verification

- `tests/security/security_invariants.rs` verifies rejection of raw-shell LLM proposals, forged auto-permits for destructive actions, expired confirmations, plan tampering after confirmation, and ambiguous destructive plans.
