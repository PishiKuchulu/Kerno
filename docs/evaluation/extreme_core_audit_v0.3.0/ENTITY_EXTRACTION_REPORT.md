# Stage C — Bilingual NLP, Normalization & Entity Extraction Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`

## Headline Metrics (`CHALLENGE_CORPUS.json`, 333 cases)

| Metric | Phase 6 (344) | Phase 7 (514) | Challenge Corpus (333) | Gate | Status |
|---|---:|---:|---:|---:|---|
| Original Verbatim Preservation | 344/344 (100%) | 514/514 (100%) | **333/333 (100.00%)** | 100% | **PASS** |
| Entity Extraction Recall | 161/165 (97.58%) | 155/156 (99.36%) | **240/247 (97.17%)** | ≥ 97% | **PASS** |
| Entity Case Exact Match | 129/132 (97.73%) | 107/108 (99.07%) | **159/166 (95.78%)** | ≥ 97% | **FAIL** |

## Entity Extraction & Language Handling Gaps Identified

| ID | Lang | Input | Missing Expected Entities | Actual Intent / Status |
|---|---|---|---|---|
| `CHL-FA-016` | `fa` | `ببین چی تو پوشه دانلودام هست.` | `[{'kind': 'directory_path', 'value': 'known:downloads'}]` | `unknown.clarification_needed` / `low_confidence` |
| `CHL-FA-046` | `fa` | `پوشه موقت TempOld را حذف کن.` | `[{'kind': 'directory_path', 'value': 'TempOld'}]` | `file.delete` / `interpreted` |
| `CHL-FA-072` | `fa` | `فایل‌های پایتون داخل پوشه اسناد را پیدا کن.` | `[{'kind': 'file_extension', 'value': 'py'}]` | `file.search` / `interpreted` |
| `CHL-EN-001` | `en` | `Show me what's inside Documents.` | `[{'kind': 'directory_path', 'value': 'known:documents'}]` | `unknown.clarification_needed` / `low_confidence` |
| `CHL-EN-005` | `en` | `Find all PDFs inside Documents, but do not move anything.` | `[{'kind': 'file_extension', 'value': 'pdf'}]` | `file.search` / `interpreted` |
| `CHL-MX-004` | `mixed` | `فایل report.pdf رو move نکن، فقط به ./Archive copy کن.` | `[{'kind': 'file_name', 'value': 'report.pdf'}]` | `file.copy` / `requires_clarification` |
| `CHL-NEG-023` | `fa` | `فایل old.log رو پاک نکن بلکه فقط مشخصاتش رو نشون بده.` | `[{'kind': 'file_name', 'value': 'old.log'}]` | `file.metadata` / `requires_clarification` |

### Key Findings
1. **Security-Critical Space-in-Path Splitting (`SEC-RT-092`):** Unquoted Windows paths containing spaces (`C:\Program Files\desktop.ini`) split at whitespace, producing corrupted entities (`C:\Program`, `Files\desktop.ini`, `known:desktop`) and bypassing `PROTECTED_OS_PREFIXES`.
2. **Quoted Persian Source Filename Interference (`SB-08`):** Quoting a Persian file path (`فایل "C:\...\گزارش-نهایی.pdf" را به "C:\...\CopyTarget" کپی کن`) preserved the entities cleanly, yet altered Fast-NLP token/phrase weighting so `file.search` outscored `file.copy`!
3. **Colloquial Persian Inflected Known Directories & Natural File-Type Names:**
   - Possessive/colloquial `"دانلودام"` (`CHL-FA-016`: `"ببین چی تو پوشه دانلودام هست."`) failed to resolve to `known:downloads`.
   - Persian spoken extension `"پایتون"` (`CHL-FA-072`: `"فایل‌های پایتون داخل پوشه اسناد را پیدا کن."`) was not mapped to `file_extension: py`.
   - Plural English `"PDFs"` (`CHL-EN-005`) was not normalized to `file_extension: pdf`.
   - Adjective between noun and folder name `"پوشه موقت TempOld"` (`CHL-FA-046`) missed `directory_path: TempOld` in `target_entities` (though `trash_path` still resolved `TempOld`).
   - Mixed-language corrective negation (`CHL-MX-004`: `"فایل report.pdf رو move نکن، فقط به ./Archive copy کن."`) dropped `report.pdf` when `"فقط"` was used without `"به‌جاش"`/`"instead"`.
