# Kerno Local Model Registry & Manifests

Kerno operates **offline-first** with a local LLM runtime (`llama.cpp` + GGUF) acting as the Tier-3 intelligence layer behind the deterministic Fast NLP parser (Tier 1) and offline Semantic Intent Engine (Tier 2).

## Core Rules

1. **No bundled weights:** Large `.gguf` model files are never committed to this repository or embedded into the application binary.
2. **Manifest-driven replacement:** Models are declared in `models/manifest/models.manifest.json` and validated against `data/schemas/model-manifest.schema.json`. Replacing a model requires no domain contract or application redesign.
3. **Integrity-first loading (fail-closed):** Before any GGUF artifact is loaded by `command-llm`, the runtime must verify:
   - Schema and contract compatibility (`schema_compatibility`)
   - File existence and GGUF v2/v3 magic header (`GGUF`)
   - Exact streaming SHA-256 digest match against a `verified_release` manifest entry
4. **No unverified benchmark claims:** Candidate models currently listed remain `candidate_unbenchmarked` (`not_yet_evaluated`) until empirically evaluated against a live `llama-cli` CPU runtime (see [docs/EVALUATION.md](../docs/EVALUATION.md) and [docs/MODEL_GUIDE.md](../docs/MODEL_GUIDE.md)).

## Directory Layout

- `models/manifest/models.manifest.json` — Candidate and verified model catalog metadata.
- `models/weights/` — Local runtime directory (gitignored) where installed `.gguf` files are placed manually by the user.
