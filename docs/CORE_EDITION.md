# Kerno Core Edition & Optional Local AI Guide

**Product:** Kerno (`v0.1.0`) — Universal Natural Language Command Intelligence  
**Operating Configurations:** `KERNO_CORE` (Standalone) & `KERNO_AI_ENABLED` (with Optional Local GGUF/llama.cpp)

---

## 1. Two Supported Operating Configurations (Single Codebase)

Kerno ships as **one unified Rust + Tauri 2 application** with two runtime configurations that share the exact same security engine, Trusted Action Registry, and SQLite audit store:

### Configuration A — `KERNO_CORE` (Standalone Core Edition)
- **Zero external AI dependencies:** Works out of the box without a `.gguf` file, without `llama.cpp`, without internet access, and without cloud APIs.
- **Included intelligence & execution:**
  - Language detection (Persian, English, Mixed, Unknown) and literal-preserving Persian/Arabic normalization.
  - Tier-1 Deterministic Fast NLP Parser (13 bilingual intent families, sub-2 ms p95 latency).
  - Tier-2 Offline Semantic Intent Engine (42 bilingual exemplars, TF-IDF + char n-gram + concept similarity).
  - Multi-step Typed Action Planner, Ambiguity Detector, and 19-action Trusted Action Registry.
  - Default-deny Security Policy Engine, SHA-256 single-use approval binding, SQLite v3 audit history & preferences, Desktop GUI, and CLI.

### Configuration B — `KERNO_AI_ENABLED` (Core + Optional Local AI)
- Retains **100%** of `KERNO_CORE` functionality and security invariants.
- Adds Tier-3 local LLM interpretation when the user explicitly provides a compatible `llama.cpp` CPU executable (`llama-cli` / `llama-completion`) and a verified `.gguf` model artifact.
- Every LLM proposal remains **untrusted input** validated through an 8-stage JSON Schema + domain + security pipeline before planning or execution.

---

## 2. Feature Availability Matrix (`KERNO_CORE` vs `KERNO_AI_ENABLED`)

| Capability | `KERNO_CORE` (No GGUF / No `llama.cpp`) | `KERNO_AI_ENABLED` (Verified GGUF + `llama.cpp`) |
|---|---|---|
| Instant Desktop & CLI startup (offline) | **Yes** | **Yes** (lazy/user-triggered model load) |
| Persian RTL & English LTR UI + mixed text | **Yes** | **Yes** |
| System information (`system.info`) | **Yes** (Fast NLP + native `sysinfo`) | **Yes** |
| Running processes (`process.list`) | **Yes** (Fast NLP + native `sysinfo`) | **Yes** |
| Search & list files (`file.search`, e.g., `Find report.txt`, `محتویات پوشه Documents`) | **Yes** (Fast NLP / Semantic) | **Yes** |
| Sort search results (`file.sort`) | **Yes** (Fast NLP / Semantic, read-only) | **Yes** |
| File metadata inspection (`file.metadata`) | **Yes** (Fast NLP / Semantic) | **Yes** |
| Create folder (`file.create_dir`, e.g., `Create a folder named Projects`) | **Yes** (Low risk; explicit approval required) | **Yes** |
| Copy / Move file (`file.copy`, `file.move`) | **Yes** (Medium risk; explicit approval required) | **Yes** |
| Safe Trash delete (`file.delete` -> OS Trash/Recycle Bin) | **Yes** (High risk; explicit approval required) | **Yes** |
| Open allowlisted app (`app.open`) | **Yes** (Medium risk; allowlist + approval) | **Yes** |
| Package install/uninstall proposal (`app.install` / `app.uninstall`) | **Yes** (High risk; explicit approval, no auto-elevation) | **Yes** |
| Ambiguous / incomplete requests | **Safe Clarification** (never guesses destructive targets) | **Safe Clarification** |
| Complex open-ended / novel phrasing outside 13 Core families | **Honest Unsupported / Clarification Notice** (never fakes LLM output) | **Enhanced Local LLM Interpretation** (schema-validated, untrusted until verified) |
| Offline SQLite history, preferences & legacy migration | **Yes** | **Yes** |
| Security boundary (default-deny, SHA-256 approval, no raw shell, no cloud) | **Identical (Enforced)** | **Identical (Enforced)** |

---

## 3. Explicit Optional AI Runtime States

Kerno separates **Core Intelligence Readiness** (NLP, Semantic, Planner, Security, Storage) from **Optional Local AI Status** and never reports `Ready` merely because a file path was typed:

| State | Meaning | Core Edition Impact |
|---|---|---|
| `not_installed` | Neither `llama-cli` nor a GGUF model is configured | **None** — `KERNO_CORE` fully operational |
| `model_not_configured` | `llama-cli` detected, no GGUF model selected | **None** — `KERNO_CORE` fully operational |
| `runtime_unavailable` | Valid GGUF model configured, `llama-cli` binary missing | **None** — `KERNO_CORE` fully operational |
| `model_invalid` / `manifest_invalid` / `checksum_mismatch` / `incompatible_version` | Configured artifact failed GGUF header, schema, or SHA-256 verification | **None** — fails closed safely |
| `installed_not_loaded` | Valid GGUF and runtime detected; awaiting explicit user load | **None** — `KERNO_CORE` active |
| `model_unloaded` | User explicitly unloaded model from memory | **None** — `KERNO_CORE` active |
| `loading` / `inference_in_progress` | Explicit user-triggered load or active inference | Non-blocking async IPC |
| `ready` | Verified GGUF + runtime actively loaded (`KERNO_AI_ENABLED`) | Tier-3 fallback enabled |
| `inference_failed` | Last local inference timed out, cancelled, or errored | Core continues safely; zero cloud fallback |

---

## 4. Core-Only Installation & CLI Usage Without a Model

1. Run `kerno-desktop.exe` or `kerno.exe` directly — no GGUF file or `llama.cpp` installation is required.
2. Verify standalone status in CLI:
   ```powershell
   kerno.exe doctor
   kerno.exe model status
   kerno.exe preview "Create a folder named Projects."
   kerno.exe preview "محتویات پوشه Documents را نمایش بده" --lang fa
   kerno.exe execute "Show system information." --ephemeral
   kerno.exe history --limit 10
   ```
3. In Kerno Desktop, you may dismiss the first-run optional AI notice once; your dismissal is stored offline in SQLite (`ui_preferences`) and will not nag on subsequent launches.

---

## 5. Adding, Replacing, or Removing an Optional Local Model

- **Add / Replace:** Open **Model Manager** -> browse to a local `.gguf` file and compatible `llama-cli` executable -> click **Inspect & SHA-256 Verify** -> **Save Paths** -> **Load / Verify Runtime**.
- **Remove Without Data Loss:** Click **Remove from Config (Keep File)** to unload runtime state and clear Kerno's configured model path **without deleting your `.gguf` file on disk**.
- **Hardware & RAM Guidance:**
  - `KERNO_CORE`: Runs comfortably on any 64-bit Windows/Linux/macOS system (~24 MB native working set + WebView2).
  - `KERNO_AI_ENABLED` on 8 GB RAM CPU-only machines: Use compact `Q4_K_M` models (`0.5B` ~500 MB disk / ~1 GB RAM, or `1.5B–1.7B` ~1.1 GB disk / ~2 GB RAM at `ctx = 2048`).
- **No Silent Downloads / No Cloud Fallback:** Kerno never embeds weights, never downloads models silently, and never sends prompts or system data to external cloud AI services.

---

## 6. Troubleshooting

- **"Optional AI: Not Installed" shown on Home / Diagnostics:** Normal in `KERNO_CORE` mode; all 13 Core intent families and 19 registered actions remain available offline.
- **"Display command history" / «تاریخچه دستورات را نشان بده» in Assistant:** Command history is inspected via the **History** navigation tab in Kerno Desktop or `kerno history` in the CLI (not an OS execution action).
- **Complex multi-sentence request returns Clarification or Unsupported:** Expected in `KERNO_CORE` mode for requests outside the 13 deterministic/semantic families; either rephrase using explicit targets or configure an optional local GGUF model.
