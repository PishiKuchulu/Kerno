# Kerno Local Model Guide (GGUF & `llama.cpp`)

**Version:** `0.1.0`  
**Contract Compatibility:** `1.0.0`

---

## 1. Offline & Local-First Policy

- Kerno **never** bundles large `.gguf` weights into the executable or commits them to version control.
- Kerno **never** downloads models automatically in the background and **never** falls back to cloud LLM APIs.
- Tier-1 Fast NLP (`command-nlp`) and Tier-2 Offline Semantic Matching (`command-semantic`) handle clear and paraphrased Persian/English requests offline in **< 2 ms** without invoking the LLM.
- Tier-3 Local LLM inference (`command-llm`) is invoked **only** when lower tiers cannot reach confidence thresholds or multi-step contextual reasoning is needed — and **every LLM output is treated as untrusted input** validated through an 8-stage JSON Schema + domain + policy pipeline.

---

## 2. Target Hardware Sizing & Candidate Catalog

Reference Windows 11 development host inspected during Phase 5: **Intel Core i7-4610M (2C/4T, x86_64), 7.91 GB system RAM, CPU-only inference**. For 8 GB RAM consumer laptops, `Q4_K_M` 0.5B–1.7B models (~0.5–1.2 GB disk, ~1–2 GB RAM peak at `ctx = 2048`) are the practical baseline.

Inspect [models/manifest/models.manifest.json](../models/manifest/models.manifest.json):

| Candidate ID | Format / Quant | Est. Size | Min RAM | License | Provenance / Benchmark Status |
|---|---|---:|---:|---|---|
| `qwen2.5-0.5b-instruct-q4_k_m` | GGUF `Q4_K_M` | ~491 MB | 1 GB | Apache-2.0 | `candidate_unbenchmarked` (`NOT TESTED`) |
| `qwen2.5-1.5b-instruct-q4_k_m` | GGUF `Q4_K_M` | ~1.12 GB | 2 GB | Apache-2.0 | `candidate_unbenchmarked` (`NOT TESTED`) |
| `smollm2-1.7b-instruct-q4_k_m` | GGUF `Q4_K_M` | ~1.06 GB | 2 GB | Apache-2.0 | `candidate_unbenchmarked` (`NOT TESTED`) |
| `aya-expanse-8b-or-compact-persian-candidate` | GGUF `Q4_K_M` | ~1.80 GB | 3 GB | TBD open weights | `candidate_unbenchmarked` (`NOT TESTED`) |

> **Honest Provenance Disclosure:** No candidate has been promoted to `verified_release` yet because live `llama-cli` CPU benchmarking against downloaded weights has not been executed in this environment (`AI-001`–`AI-009` `BLOCKED`). Kerno refuses to load any model whose `selection_status` is not `verified_release` or whose `sha256` digest does not match the actual `.gguf` file on disk.

---

## 3. Manual Offline Model Import & Verification Workflow

1. Obtain a licensed `llama.cpp` CPU binary (`llama-cli` or `llama-completion`, MIT license) from an approved upstream release and verify its binary hash.
2. Obtain a licensed `.gguf` model artifact (e.g., Apache-2.0 `Qwen2.5-1.5B-Instruct-Q4_K_M.gguf`) and place it in `models/weights/` (or import it via **Kerno Desktop -> Model Manager -> Browse .gguf...**).
3. Inspect the binary GGUF v2/v3 header completely offline:
   ```powershell
   kerno model inspect --file .\models\weights\your-model.gguf
   ```
4. Compute the exact SHA-256 digest:
   ```powershell
   Get-FileHash .\models\weights\your-model.gguf -Algorithm SHA256
   ```
5. Record the exact `sha256`, `file_name`, `size_bytes`, `license`, and set `selection_status = "verified_release"` and `default_model_id` in your local `models/manifest/models.manifest.json`.
6. Configure your TOML file (`kerno.toml`):
   ```toml
   [model]
   manifest_path = "models/manifest/models.manifest.json"
   weights_dir = "models/weights"
   active_model_id = "qwen2.5-1.5b-instruct-q4_k_m"
   llama_cli_path = "C:/Tools/llama.cpp/llama-cli.exe"
   cpu_threads = 4
   context_window = 2048
   max_output_tokens = 512
   inference_timeout_ms = 15000
   require_sha256_verification = true
   ```
7. Verify readiness:
   ```powershell
   kerno --config kerno.toml config check
   kerno --config kerno.toml model status
   ```

---

## 4. Fail-Closed Integrity States

| `ModelRuntimeState` | Trigger | Safe Behavior |
|---|---|---|
| `NotInstalled` | Manifest or `.gguf` file absent, or no `default_model_id` selected | Deterministic Tier-1/Tier-2 continue working offline; Tier-3 requests explain limitation clearly. |
| `ManifestInvalid` | Manifest exists but fails JSON or `model-manifest.schema.json` validation | Loading blocked; diagnostic error surfaced. |
| `ChecksumMismatch` | Computed streaming SHA-256 differs from manifest digest | Loading aborted immediately (protects against corrupted or trojanized weights). |
| `IncompatibleVersion` | Major `schema_compatibility` version mismatch | Loading aborted fail-closed. |
| `InstalledNotLoaded` | Header + SHA-256 verified on disk | Ready for on-demand CPU load via `llama.cpp`. |
| `Ready` | Verified GGUF + `llama-cli` loaded and validated | Available for Tier-3 fallback inference. |
