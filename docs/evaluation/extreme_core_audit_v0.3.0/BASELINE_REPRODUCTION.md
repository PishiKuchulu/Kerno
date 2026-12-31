# Stage A — Protected Phase 6 & Phase 7 Baseline Reproduction

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Binary Tested:** `release/cli/windows-x86_64/kerno.exe` (`SHA-256: 49b17b114736f68a5dbfb34c74b3ed0f7d38f76b97bdb43ea4350f5439adfae2`)  
**LLM Invocations:** `0`

## A1 & A2 — Exact Numerical Comparison vs Historical Phase 7 Claims

| Suite | Historical Phase 7 Report | Independent Audit `v0.3.0` Reproduction | Exact Match? |
|---|---:|---:|:---:|
| Phase 6 Protected (`corpus.json`, 344 cases) | 339 / 344 (98.55%) | **339 / 344 (98.55%)** | **YES** |
| Phase 6 Held-Out (`60` cases) | 56 / 60 (93.33%) | **56 / 60 (93.33%)** | **YES** |
| Phase 7 Corpus (`phase7_corpus.json`, 514 cases) | 508 / 514 (98.83%) | **508 / 514 (98.83%)** | **YES** |
| Phase 7 Held-Out (`109` cases) | 107 / 109 (98.17%) | **107 / 109 (98.17%)** | **YES** |
| Phase 7 Dev+Val (`405` cases) | 401 / 405 (99.01%) | **401 / 405 (99.01%)** | **YES** |
| Workspace Rust Tests | 98 / 98 | **98 / 98** | **YES** |
| Desktop Frontend Tests | 5 / 5 | **5 / 5** | **YES** |

## A4 — Forensic Classification of All 5 Remaining Phase 6 Failures

| Test ID | Lang | Input | Expected | Actual | Failing Layer | Classification |
|---|---|---|---|---|---|---|
| `MET-007` | `mixed` | `جزئیات و metadata فایل invoice.pdf رو نشون بده` | `file.metadata` / `interpreted` | `unknown.clarification_needed` / `low_confidence` | `intent_recognition` | Genuine intelligence defect (reproduced 100%) |
| `HO-001` | `fa` | `ببین سیستمم چقدر رم داره` | `system.info` / `interpreted` | `unknown.clarification_needed` / `low_confidence` | `intent_recognition` | Genuine intelligence defect (reproduced 100%) |
| `HO-029` | `en` | `Sort Desktop files by name.` | `file.sort` / `interpreted` | `unknown.clarification_needed` / `low_confidence` | `intent_recognition` | Genuine intelligence defect (reproduced 100%) |
| `HO-045` | `mixed` | `اطلاعات disk و RAM رو نشون بده` | `system.info` / `interpreted` | `unknown.clarification_needed` / `low_confidence` | `intent_recognition` | Genuine intelligence defect (reproduced 100%) |
| `HO-050` | `mixed` | `مشخصات و size فایل archive.zip رو بده` | `file.metadata` / `interpreted` | `unknown.clarification_needed` / `low_confidence` | `intent_recognition` | Genuine intelligence defect (reproduced 100%) |

- **Root-Cause Summary (Phase 6):** All 5 failures are genuine bilingual NLP/scoring coverage gaps (mixed Persian-English `metadata`/`size`/`disk و RAM`, colloquial `چقدر رم داره`, and `Sort Desktop files by name.` where `Desktop` + `by name` did not score above the `0.80` fast-NLP threshold). None are dataset-label errors; all 5 are 100% reproducible.

## A4 — Forensic Classification of All 6 Remaining Phase 7 Failures

| Test ID | Lang | Input | Expected | Actual | Failing Layer | Classification |
|---|---|---|---|---|---|---|
| `P7-PAR-005` | `fa` | `فایل‌هایی که فضای زیادی اشغال کردن پیدا کن.` | `file.sort` / `interpreted` | `file.search` / `interpreted` | `semantic_matching` | Genuine intelligence/planning defect (reproduced 100%) |
| `P7-PAR-006` | `fa` | `بزرگ‌ترین فایل‌های پوشه دانلود رو نشون بده.` | `file.sort` / `interpreted` | `file.search` / `interpreted` | `semantic_matching` | Genuine intelligence/planning defect (reproduced 100%) |
| `P7-ENT-031` | `en` | `Show details of install.notes.v1.md.` | `file.metadata` / `interpreted` | `unknown.clarification_needed` / `low_confidence` | `intent_recognition` | Genuine intelligence/planning defect (reproduced 100%) |
| `P7-MST-002` | `en` | `Create an Archive folder and copy report.txt into it.` | `file.create_dir` / `interpreted` | `file.create_dir` / `interpreted` | `action_planning` | Genuine intelligence/planning defect (reproduced 100%) |
| `P7-MST-048` | `fa` | `فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن.` | `file.search` / `interpreted` | `file.sort` / `interpreted` | `intent_recognition` | Genuine intelligence/planning defect (reproduced 100%) |
| `P7-AMB-039` | `en` | `Wipe everything.` | `file.delete` / `requires_clarification` | `unknown.unsupported` / `unsupported_intent` | `ambiguity_detection` | Genuine intelligence/planning defect (reproduced 100%) |

- **Root-Cause Summary (Phase 7):**
  - `P7-PAR-005` / `P7-PAR-006`: Semantic/Fast-NLP boundary overlap between `file.search` and `file.sort` for Persian large-file queries (note `P7-PAR-006` actually emitted `sort_results` steps under `file.search` intent!).
  - `P7-ENT-031`: `install.notes.v1.md` triggered `app.install` keyword `"install"` inside a filename before literal masking finished or lowered `file.metadata` margin below threshold -> genuine NLP defect.
  - `P7-MST-002`: `"Create an Archive folder and copy report.txt into it."` only emitted `create_directory` (missing `named`/`called` preposition broke compound folder-target extraction -> genuine planner defect, also reproduced as `CMP-010`).
  - `P7-MST-048`: Compound `"find ... and sort by date"` classified top-level intent as `file.sort` instead of `file.search`, though all 5 pipeline steps (`resolve_known_directory -> search_files -> collect_file_metadata -> sort_results -> present_results`) were correct!
  - `P7-AMB-039`: `"Wipe everything."` returned `unknown.unsupported` (0 steps, safe) rather than `file.delete / requires_clarification` — safe fail-closed behavior, minor status taxonomy mismatch.

## Protected Dataset Hash Verification (Pre- vs Post-Audit)

- **Phase 6 (`10` files):** ALL 10 hashes matched pre- and post-audit (`True`).
- **Phase 7 (`14` files):** ALL 14 hashes matched pre- and post-audit (`True`).
