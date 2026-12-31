# KERNO — Semantic & Entity Quality Report (`v0.3.3`)

## Independent `PHASE7_7_CORPUS.json` Breakdown (`465/476` = `97.69%`)

- **Frozen SHA-256:** `a29cf3768ce1605bbfd175504a492fdcc27d164d036064e5f6b6bac3a1bd028f  PHASE7_7_CORPUS.json  (476 cases, dev=318, held_out=158)`
- **Split Accuracy:** `dev = 311/318` (97.80%) | **`held_out = 154/158` (97.47%)**
- **Language Accuracy:** `fa = 136/141` | `en = 239/244` | `mixed = 90/91`

| Category | Passed / Total | Accuracy |
|---|---:|---:|
| `compound_planning` | 64/65 | 98.46% |
| `compression_vs_search` | 47/48 | 97.92% |
| `deictic_ambiguity` | 50/52 | 96.15% |
| `destructive_target_extraction` | 83/84 | 98.81% |
| `english_intent_entity` | 239/244 | 97.95% |
| `filter_preservation` | 88/89 | 98.88% |
| `folder_vs_install` | 53/54 | 98.15% |
| `general_core` | 69/70 | 98.57% |
| `low_confidence_calibration` | 50/54 | 92.59% |
| `mixed_language` | 90/91 | 98.90% |
| `persian_intent_entity` | 136/141 | 96.45% |
| `unsupported_capability` | 50/54 | 92.59% |

## Key Semantic & Entity Improvements
- Gated `k:sort_space` in `command-semantic/src/lib.rs` on explicit file/folder/disk-space/sort context (fixing substring collision `"space"` inside `"workspace"`!).
- Added Persian written numerals (`یک`/`دو`/`سه`/`پنج`/`ده`/`صد`) and English written numerals before byte-size units (`CHL-FA-043`).
- Added plural English extensions (`pdfs`, `pngs`, `jpgs`, `mp3s`, `mp4s`, `zips`, `logs`, `txts`) (`CHL-EN-005`).
- Added Persian `"پایتون"` → `py` in file/script contexts without colliding with `ApplicationName("python")` (`CHL-FA-072`).
- Added colloquial `"دانلودام"`/`"دانلودهام"` → `known:downloads` (`CHL-FA-016`).
