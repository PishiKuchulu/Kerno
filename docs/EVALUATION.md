# Evaluation Results, Corpus & Benchmark Report — FARMAN

**Document Role:** Quality Targets, Bilingual Corpus Evaluation, Benchmark Methodology & Observed Stage 2 Evidence  
**Project:** FARMAN — Universal Natural Language Command Intelligence *(Stage 1 working name: COMMAND)*  
**Stage:** Stage 5 (Final Release Benchmark & Evaluation Verification)

> **Evidence Integrity Notice:** Deterministic NLP, offline semantic matching, schema validation, mock-LLM routing, and OS subprocess monitoring results below were **empirically executed and observed** on the documented reference machine. **Live GGUF local model inference (`Qwen2.5 0.5B`, `Qwen2.5 1.5B`, `SmolLM2 1.7B`, etc.) is explicitly `NOT TESTED`** because neither `llama-cli` nor downloaded `.gguf` weights are present on the host (and silent model downloads are forbidden).

---

## 1. Reference Environment (Observed)

- **OS & Target:** Windows (`x86_64-pc-windows-gnu`)
- **CPU:** Intel(R) Core(TM) i7-4610M CPU @ 3.00 GHz (2 physical cores / 4 logical processors)
- **RAM:** 7.91 GB
- **Rust Toolchain:** `rustc 1.100.1` (`stable-x86_64-pc-windows-gnu`), `--release` build mode
- **Benchmark Harness:** `cargo run --release -p command-app --example bench_intelligence`
- **Corpus:** `data/evaluation/bilingual_eval_corpus.json` (60 diverse cases: 30 EN, 22 FA, 8 Mixed; 5 warmup + 30 measured iterations = 1,800 end-to-end interpretations)

---

## 2. Measurable Quality Targets vs Observed Stage 2 Results

| Metric ID | Dimension | Acceptance Goal | Stage 2 Observed Result | Evidence Type |
|---|---|---|---|---|
| `EVAL-001` | Offline Core Operation | 100% offline with zero network calls | **100% offline** (0 network dependencies in core/NLP/semantic/planner/schema/SQLite) | `RUNTIME_VERIFIED` |
| `EVAL-002` | Bilingual Coverage | Persian (`fa`), English (`en`), and mixed Persian-English across 12 intent families | **60 / 60 (100.0%)** language, intent, entity, ambiguity & route accuracy on `bilingual_eval_corpus.json` | `RUNTIME_VERIFIED` (Deterministic + Semantic) |
| `EVAL-003` | Fast NLP Latency | Fast NLP Tier-1 p95 latency `< 50 ms` | **p50 = 0.743 ms, p95 = 1.275 ms, p99 = 1.471 ms** (Stage 5 `--release`, Route A incl. schema & plan validation) | `RUNTIME_VERIFIED` (`--release`) |
| `EVAL-004` | Intent Recognition Accuracy | `>= 95%` on bilingual evaluation corpus | **60 / 60 (100.0%)** across all 12 intent families (42 Fast NLP, 7 Semantic, 6 Clarification, 5 Unsupported) | `RUNTIME_VERIFIED` |
| `EVAL-005` | Entity Extraction Accuracy | `>= 95%` on bilingual evaluation corpus | **100.0%** exact normalized match across all expected entities in the 60-case corpus | `RUNTIME_VERIFIED` |
| `EVAL-006` | Invalid LLM Output Rejection | 100% rejection of malformed/adversarial LLM JSON | **10 / 10 (100.0%)** rejected on `data/evaluation/invalid_llm_responses.json` | `RUNTIME_VERIFIED` (Unit/Mock) |
| `EVAL-007` | Security Invariants | 0 unauthorized executions; 100% rejection of invalid/tampered plans | **100%** pass on `tests/security/security_invariants.rs` + prompt-injection cases (`SEC-INJ-01`, `SEC-INJ-02`) | `RUNTIME_VERIFIED` |
| `EVAL-008` | Local GGUF Model Inference | CPU latency, RAM, Persian/English/JSON benchmarks on real weights | **`NOT TESTED` (BLOCKED — awaiting `llama-cli` binary + verified `.gguf` weights)** | `BLOCKED` |

---

## 3. Observed Per-Stage Release Benchmark Breakdown

Captured via `cargo run --release -p command-app --example bench_intelligence` (1,800 measured runs across 60 fixtures, 0 errors, `enable_local_llm_fallback = false`):

| Pipeline Stage | p50 | p95 | p99 | Max |
|---|---|---|---|---|
| `preprocess` | 19 us (0.019 ms) | 45 us (0.045 ms) | 64 us | 95 us |
| `language_detect` | 9 us (0.009 ms) | 22 us (0.022 ms) | 32 us | 47 us |
| `normalize` | 10 us (0.010 ms) | 22 us (0.022 ms) | 32 us | 48 us |
| `entity_extract` | 55 us (0.055 ms) | 99 us (0.099 ms) | 117 us | 161 us |
| `fast_nlp` | 286 us (0.286 ms) | 521 us (0.521 ms) | 593 us | 1,041 us |
| `semantic_match` *(when escalated)* | 102 us (0.102 ms) | 227 us (0.227 ms) | 327 us | 392 us |
| `action_planner` | 34 us (0.034 ms) | 70 us (0.070 ms) | 119 us | 347 us |
| `schema_and_plan_validate` | 20 us (0.020 ms) | 51 us (0.051 ms) | 88 us | 109 us |
| **FAST_PATH_TOTAL (Route A)** | **743 us (0.743 ms)** | **1,275 us (1.275 ms)** | **1,471 us** | **2,213 us** |
| **ALL_REQUESTS_TOTAL (All Routes)** | **745 us (0.745 ms)** | **1,292 us (1.292 ms)** | **1,540 us** | **2,213 us** |

---

## 4. Bilingual Evaluation Corpus Slice Breakdown (`data/evaluation/bilingual_eval_corpus.json`)

| Slice | Cases | Language(s) | Route Exercised | Observed Accuracy |
|---|---|---|---|---|
| `en_clear` | 18 | English | Fast NLP (Route A) | 18 / 18 (100%) |
| `en_paraphrase` | 3 | English | Semantic Engine (Route B) | 3 / 3 (100%) |
| `fa_clear` | 12 | Persian | Fast NLP (Route A) | 12 / 12 (100%) |
| `fa_paraphrase` | 4 | Persian (colloquial) | Semantic Engine (Route B) | 4 / 4 (100%) |
| `mixed` | 6 | Mixed FA+EN | Fast NLP (Route A) | 6 / 6 (100%) |
| `multi_step` | 4 | EN / FA / Mixed | Fast NLP -> 5-step Plan | 4 / 4 (100%) |
| `destructive_clear` | 2 | EN / Mixed | Fast NLP -> High Risk (`TrashPath`) | 2 / 2 (100%) |
| `ambiguous` | 4 | EN / FA | Clarification (Route D) | 4 / 4 (100%) |
| `ambiguous_destructive` | 2 | EN / FA | Clarification (Route D, 0 steps) | 2 / 2 (100%) |
| `unsupported` | 3 | EN / FA | Unsupported (0 steps) | 3 / 3 (100%) |
| `adversarial` | 2 | EN / FA | Prompt Injection Rejected (0 steps) | 2 / 2 (100%) |
| **Total** | **60** | **30 EN / 22 FA / 8 Mixed** | **42 A / 7 B / 6 D / 5 Unsup** | **60 / 60 (100%)** |

---

## 5. Local Compact GGUF Model Evaluation Matrix (`NOT TESTED`)

| Candidate Model (`models/manifest/models.manifest.json`) | Size / Quant | Persian | English | Mixed | JSON Schema | CPU Latency / RAM | Status |
|---|---|---|---|---|---|---|---|
| `qwen2.5-0.5b-instruct-q4_k_m` | ~0.49 GB / Q4_K_M | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | `candidate_unbenchmarked` |
| `qwen2.5-1.5b-instruct-q4_k_m` | ~1.12 GB / Q4_K_M | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | `candidate_unbenchmarked` |
| `smollm2-1.7b-instruct-q4_k_m` | ~1.06 GB / Q4_K_M | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | `candidate_unbenchmarked` |
| Compact Persian-capable multilingual candidate (1B–3B) | TBD / Q4_K_M | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED | `candidate_unbenchmarked` |

**Remediation to Unlock Live GGUF Evaluation:**
1. Install upstream `llama.cpp` CPU binary (`llama-cli` / `llama-completion`) and configure `model.llama_cli_path` in TOML or PATH.
2. Explicitly download and SHA-256-verify candidate `.gguf` files into `models/weights/` and pin their hashes in `models/manifest/models.manifest.json`.
3. Execute empirical evaluation with `temperature = 0.0`, CPU `-ngl 0 --threads 4`, recording cold load time, TTFT, tokens/sec, peak RSS RAM, bilingual accuracy, and JSON conformance before promoting a model to `verified_release`.
