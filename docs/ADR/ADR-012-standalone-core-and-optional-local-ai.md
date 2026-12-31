# ADR-012: Standalone Core Edition (`KERNO_CORE`) & Optional Local AI (`KERNO_AI_ENABLED`)

**Status:** Accepted  
**Date:** 2026-12-26  
**Product:** Kerno (`v0.1.0`)

## Context

In earlier phases, Kerno was architected with a hybrid 3-tier intelligence pipeline (Fast NLP -> Offline Semantic Engine -> Optional Local LLM via `llama.cpp` + GGUF). However, treating a large local GGUF model as a prerequisite for first launch creates unnecessary setup friction, bloats distribution expectations, and risks blocking users on modest hardware from using Kerno's deterministic offline intelligence and secure execution engine.

## Decision

1. **Single Codebase, Two Runtime Operating Configurations:**
   - **`KERNO_CORE` (Standalone Core Edition):** Runs 100% offline with zero GGUF weights, zero `llama.cpp` runtime binary, and zero cloud dependencies. Delivers full bilingual Persian/English Fast NLP, Offline Semantic Engine, 13-family Action Planner, 19-action `TrustedActionRegistry`, default-deny Security Policy, SHA-256 single-use Approval Binding, native OS adapters, Desktop GUI, CLI, and SQLite persistence.
   - **`KERNO_AI_ENABLED`:** The exact same Kerno binary and security boundary enhanced with an explicitly user-installed `llama.cpp` CPU runtime and verified `.gguf` model.
2. **Non-Blocking Optional AI Orchestration:**
   - Application startup (`kerno.exe` and `kerno-desktop.exe`) never loads or requires a GGUF model.
   - `IntelligenceRouter` invokes Tier-3 Local LLM **only** when `model_status.state.is_inference_capable()` (`ModelRuntimeState::Ready`), preventing background retry loops against unavailable runtimes.
   - `ModelRuntimeState` distinguishes `NotInstalled`, `RuntimeUnavailable`, `ModelNotConfigured`, `ModelInvalid`, `ManifestInvalid`, `ChecksumMismatch`, `IncompatibleVersion`, `InstalledNotLoaded`, `ModelUnloaded`, `Loading`, `Ready`, `InferenceInProgress`, `InferenceFailed`, `Degraded`, and `Unavailable`.
   - `remove_configured_model` unloads runtime state and clears Kerno's SQLite model preference without deleting the user's original `.gguf` file on disk.
3. **Footprint Optimization:**
   - Release profile tuned (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = "symbols"`) to keep Windows release executables well under the 30 MB target while keeping all security checks, unwinding diagnostics, and GGUF/runtime packages strictly separate.

## Consequences

- First-run experience works immediately out of the box on Windows 11 with zero model setup.
- Both `KERNO_CORE` and `KERNO_AI_ENABLED` share the exact same Rust security boundary and test suite.
- Complex open-ended natural-language requests outside the 13 Core intent families receive honest bilingual explanations and clarification guidance rather than fabricated LLM responses or unsafe guesses.
