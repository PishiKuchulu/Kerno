# ADR-004: Local Offline Inference Architecture (`llama.cpp` + Separate GGUF Artifacts)

- **Status:** Accepted (Model Selection Open Pending Stage 2 Empirical Benchmarks)
- **Date:** 2026-12-25
- **Stage:** Stage 1 (Project Foundation & Governance)

## Context

COMMAND must run completely offline with bilingual Persian/English capability, including a required local LLM tier for complex or paraphrased requests that Tier-1 Fast NLP and Tier-2 Semantic matching cannot resolve confidently. Bundling model weights into the binary bloats installers, couples releases to one model, and violates clean repository hygiene. Relying on unverified downloads or external cloud endpoints violates offline-first and security requirements.

## Considered Alternatives

1. **Cloud LLM API fallback:** Violates offline-first requirement and leaks local filenames/user commands to third parties.
2. **External local inference server dependency (e.g., requiring user to run Ollama separately):** Increases installation friction and introduces an unauthenticated local HTTP port surface.
3. **Embedded `llama.cpp` CPU inference boundary + detached GGUF artifacts governed by SHA-256 manifest:** Model files are distributed separately into `models/weights/`, declared in `models/manifest/models.manifest.json`, verified before load (schema compatibility, `GGUF` magic bytes, streaming SHA-256), and isolated behind `command-core::ports::LocalLlmRuntime`.

## Decision

Adopt **Alternative 3**:
- `command-llm` encapsulates manifest schema validation (`model-manifest.schema.json`), GGUF magic header & SHA-256 verification, and untrusted output validation (`llm-proposal.schema.json`).
- Models remain completely replaceable via manifest metadata without altering domain contracts.
- Final model selection (`Qwen2.5 0.5B`, `Qwen2.5 1.5B`, `SmolLM2 1.7B`, and multilingual Persian-capable candidates) stays explicitly **open (`candidate_unbenchmarked`)** until Stage 2 empirical CPU benchmarks complete (`docs/EVALUATION.md`).
- If no verified model is installed, COMMAND reports `ModelRuntimeState::NotInstalled` and continues operating safely on deterministic Tier-1/Tier-2 layers.

## Trade-offs & Consequences

- **Positive:** Small binaries, clean Git repository, strong supply-chain integrity (mandatory SHA-256), zero network ports, full model replaceability.
- **Negative:** Users must perform an explicit one-time model install/verification step (supported in Stage 2/4 CLI & GUI model manager), and CPU-only inference latency must be carefully controlled via Tier-1/Tier-2 routing so the LLM is invoked only when needed.

## Verification

- `command-llm` tests verify manifest JSON Schema conformance, valid/tampered GGUF SHA-256 checks, and rejection of malicious raw-shell LLM proposals.
- `command-config` rejects `require_sha256_verification = false`.
