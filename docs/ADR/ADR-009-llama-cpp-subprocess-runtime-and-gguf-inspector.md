# ADR-009: Isolated `llama.cpp` Subprocess CPU Runtime & Pure-Rust GGUF Inspector

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 2 (Core & Intelligence Engine)

## Context

Stage 2 requires a provider-neutral local LLM runtime supporting `llama.cpp` + GGUF CPU-first inference, binary GGUF metadata inspection, SHA-256 integrity checks, context/token limits, hard wall-clock timeouts, cooperative cancellation, and deterministic resource cleanup across Windows (GNU and MSVC), Linux, and macOS — while preserving `#![forbid(unsafe_code)]` and without silently downloading multi-hundred-megabyte weights.

Environment evaluation on the reference Windows GNU host (`x86_64-pc-windows-gnu`, MinGW64 `g++ 16.2.0`, `cmake 4.4.4`) confirmed that `clang` / `libclang.dll` (`LIBCLANG_PATH`) is absent, preventing `bindgen`-based C++ FFI crates (`llama-cpp-2` / `llama-cpp-sys-2`) from building cleanly without extra system LLVM installation, and in-process C FFI decode loops complicate hard timeout/cancellation isolation and crash containment.

## Considered Alternatives

1. **Direct C++ FFI (`llama-cpp-2` / `llama-cpp-sys-2`) as mandatory default dependency:** Enables in-process KV cache reuse, but requires `libclang` + C++17 CMake compilation on every developer/CI machine, breaks `#![forbid(unsafe_code)]`, risks crashing the host CLI/GUI process on GGUF OOM/faults, and is difficult to cancel mid-token-batch.
2. **Require an external HTTP inference daemon (e.g., Ollama / local HTTP server):** Violates zero-port local-first simplicity and adds external daemon lifecycle/auth surface.
3. **Provider-neutral `InferenceEngine` trait + Pure-Rust GGUF v2/v3 Binary Inspector (`gguf.rs`) + Isolated CPU-First `LlamaCppProcessBackend` (`llama-cli` / `llama-completion` via separated argv arrays):** Compiles cleanly everywhere with zero `unsafe` code and zero `libclang` requirement; enforces CPU-first (`-ngl 0`), native `--json-schema` grammar constraints, wall-clock timeout with `child.kill()`, cooperative `Arc<AtomicBool>` cancellation, and guaranteed OS memory reclamation on exit/unload.

## Decision

Adopt **Alternative 3**:
- Implement pure-Rust binary GGUF v2/v3 metadata parsing (`crates/command-llm/src/gguf.rs`) with strict allocation caps to inspect architecture, model name, tensor count, KV count, and context length safely before loading.
- Implement `LlamaCppProcessBackend` behind the provider-neutral `InferenceEngine` trait (`crates/command-llm/src/runtime.rs`), invoking a locally installed `llama-cli` / `llama-completion` binary with strictly separated argv arrays (never a shell), `-ngl 0`, `--threads`, `--ctx-size`, `-n`, `--temp 0`, and `--json-schema`.
- Keep all rest-of-workspace crates strictly decoupled from `llama.cpp` types so an opt-in in-process FFI backend (`llama-cpp-2` behind a Cargo feature) can be added later without changing any domain contract.

## Trade-offs & Consequences

- **Positive:** 100% safe Rust workspace (`#![forbid(unsafe_code)]`), clean crash/OOM isolation, deterministic timeout & cancellation enforcement, cross-platform build stability without `libclang`, zero local network ports.
- **Negative:** Cold per-request process startup adds latency compared to a warm resident in-process context; mitigated because FARMAN's Intelligence Router handles deterministic & paraphrased requests via Tier-1 Fast NLP (< 1 ms) and Tier-2 Semantic Engine (< 1 ms), invoking Tier-3 Local LLM only for genuinely complex fallback requests. Live GGUF inference requires the user/installer to place a verified `.gguf` file and `llama-cli` binary locally.

## Verification

- `command-llm::gguf::tests` verifies pure-Rust binary GGUF v3 parsing and rejection of malformed/truncated headers.
- `command-llm::tests::subprocess_harness_enforces_real_os_timeout_and_cancellation` verifies real OS child-process spawning, JSON capture, timeout kill, and cooperative cancellation.
- Live GGUF model inference and candidate model accuracy/latency remain explicitly marked `NOT TESTED` until a verified `.gguf` artifact and `llama-cli` binary are provisioned on the host.
