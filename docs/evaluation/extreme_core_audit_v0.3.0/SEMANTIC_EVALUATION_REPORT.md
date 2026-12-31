# Stage D — Semantic Engine & Paraphrase Generalization Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Architecture Verified:** Offline TF-IDF + character 3-gram + word bigram + curated bilingual concept clusters (`118` exemplars in `data/intents/baseline_intents.json`). Zero dense neural embeddings, zero LLM.

## Generalization Reality Check (In-Distribution vs Unseen Red-Team)

| Corpus | Paraphrase Equivalence | Supported-Intent Exact | Overall Pass |
|---|---:|---:|---:|
| Phase 6 Regression (`344` cases) | 18 / 18 (100.00%) | 214 / 219 (97.72%) | 339 / 344 (98.55%) |
| Phase 7 Corpus (`514` cases) | 98 / 100 (98.00%) | 246 / 250 (98.40%) | 508 / 514 (98.83%) |
| **Frozen Challenge Corpus (`333` cases)** | **25 / 38 (65.79%)** | **209 / 230 (90.87%)** | **297 / 333 (89.19%)** |
| **Required Acceptance Gate** | **≥ 95.00%** | **≥ 97.00%** | **≥ 95.00%** |

**Key Audit Finding:** Phase 7 achieved `98%` on its own paraphrase corpus, but dropped to **`65.79%`** on genuinely novel unseen paraphrases (`CHALLENGE_CORPUS.json`). This proves that the TF-IDF + hand-curated exemplar engine still exhibits brittle lexical coverage outside familiar synonym templates.

## All 13 Paraphrase Failures on `CHALLENGE_CORPUS.json`

| ID | Lang | Input | Expected | Actual (Route) | FastNLP / Semantic Top Score |
|---|---|---|---|---|---|
| `CHL-PAR-002` | `en` | `Show me the heaviest files on my Documents folder.` | `file.sort` | `unknown.clarification_needed` (`clarification`) | `0.78800005` / `0.7226226` |
| `CHL-PAR-003` | `fa` | `ببین کدوم فایل‌های پوشه دانلود بیشترین حجم رو گرفتن.` | `file.sort` | `file.search` (`fast_nlp`) | `0.9915` / `None` |
| `CHL-PAR-004` | `fa` | `حجیم‌ترین فایل‌های سیستم رو پیدا کن.` | `file.sort` | `file.search` (`fast_nlp`) | `0.953` / `None` |
| `CHL-PAR-012` | `fa` | `فهرست پروسس‌های باز سیستم رو بیار.` | `process.list` | `unknown.clarification_needed` (`clarification`) | `None` / `0.70328325` |
| `CHL-PAR-018` | `fa` | `برنامه اوب‌اس را روی سیستم بریز و نصب کن.` | `app.install` | `app.install` (`clarification`) | `0.58` / `None` |
| `CHL-PAR-022` | `en` | `Clone notes.txt into Downloads.` | `file.copy` | `file.move` (`semantic_engine`) | `0.64500004` / `0.7407889` |
| `CHL-PAR-024` | `en` | `Shift report.docx over to Downloads.` | `file.move` | `unknown.clarification_needed` (`clarification`) | `0.64500004` / `0.68366355` |
| `CHL-PAR-026` | `en` | `Send old_dump.log to the trash.` | `file.delete` | `unknown.clarification_needed` (`clarification`) | `0.64500004` / `0.6501455` |
| `CHL-PAR-029` | `fa` | `مشخصات کامل فایل Cargo.toml رو بررسی کن.` | `file.metadata` | `unknown.clarification_needed` (`clarification`) | `0.77900004` / `None` |
| `CHL-PAR-030` | `en` | `Set up a fresh folder named Invoices.` | `file.create_dir` | `app.install` (`clarification`) | `0.78800005` / `0.75299025` |
| `CHL-PAR-031` | `en` | `Create a subdirectory called Specs in Documents.` | `file.create_dir` | `unknown.clarification_needed` (`clarification`) | `0.78800005` / `0.6842238` |
| `CHL-PAR-036` | `fa` | `برو داخل پوشه دانلودها و فایل‌هاش رو نشان بده.` | `file.search` | `unknown.clarification_needed` (`clarification`) | `0.78800005` / `0.69874793` |
| `CHL-PAR-037` | `en` | `Arrange files in Documents by extension.` | `file.sort` | `unknown.clarification_needed` (`clarification`) | `None` / `0.7101467` |

### High-Impact Semantic Findings
1. **Dangerous Semantic Inversion (`CHL-PAR-022`, P1):** `"Clone notes.txt into Downloads."` was classified by `semantic_engine` as **`file.move` (`move_path`)** instead of **`file.copy`**! A non-destructive copy synonym (`clone`) mapped to a source-removing `move_path` action!
2. **Verb Collision (`CHL-PAR-030`, P1):** `"Set up a fresh folder named Invoices."` matched `app.install` because `"set up"` was bound to software setup/installation without checking object noun (`folder`).
3. **Colloquial & Synonym Gaps:** `"heaviest files"`, `"Shift ... over to"`, `"Send ... to the trash"`, `"Create a subdirectory"`, `"Arrange ... by extension"`, `"فایلای سنگین"`, `"برنامه‌هایی که الان بازن"`, `"ببر تو پوشه اسناد"`, `"پروسس‌های باز"`, `"اوب‌اس"` fell below the semantic confidence threshold and routed safely to `low_confidence / clarification` (safe fail-closed, but poor UX recall).
