# Phase 7.8 — Dataset Integrity & Preservation Report

## 1. Historical Archive Preservation (6 Frozen Directories — 251 Files)

Before any Phase 7.8 code edits, SHA-256 checksums of all **251 files** across all 6 historical evaluation directories were captured in [PRESERVATION_SHA256.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/PRESERVATION_SHA256.json):

1. `docs/evaluation/core_intelligence_v0.1.0/`
2. `docs/evaluation/phase7_core_remediation_v0.2.0/`
3. `docs/evaluation/extreme_core_audit_v0.3.0/`
4. `docs/evaluation/phase7_5_security_hardening_v0.3.1/`
5. `docs/evaluation/phase7_6_final_core_verification_v0.3.2/` (including `supplemental/` and `run_windows_symlink_audit.py`)
6. `docs/evaluation/phase7_7_core_intelligence_remediation_v0.3.3/`

**Post-test verification (`EVAL_SUMMARY.json`):**
- Total historical files checked: **`251`**
- Matched SHA-256: **`251 / 251`**
- Mismatches: **`0`**
- Deleted / modified / relabeled files: **`0`**

## 2. Frozen New Phase 7.8 Adversarial Challenge Corpus

A separate, versioned corpus was created and hashed **before** running evaluations:
- File: [PHASE7_8_ADVERSARIAL_CORPUS.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/PHASE7_8_ADVERSARIAL_CORPUS.json)
- SHA-256 file: [PHASE7_8_ADVERSARIAL_CORPUS.sha256](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/PHASE7_8_ADVERSARIAL_CORPUS.sha256)
- SHA-256: `7aa01031d9e6bdeccbc71e17f2543464fea8527d8f010a2049c2b4b1f396ba4c`
- Case count: **52** (18 Workstream A, 19 Workstream B, 15 Workstream C)
- Mixed into historical corpora? **No** (strictly isolated under `phase_7_8_closeout_v0.1.0/`).

## 3. Transparent Documentation of Frozen Label Note (`P77-FLT-051`)

In the frozen, unmodified file `docs/evaluation/phase7_7_core_intelligence_remediation_v0.3.3/PHASE7_7_CORPUS.json`:
- `P77-FLT-051`: `"فایل‌های اکسل در Downloads را بر اساس تاریخ مرتب کن."`
- Frozen label: `expected_intent: "file.search"`, `required_step_ext: "xlsx"`, `expected_min_steps: 4`.
- Actual engine output: `intent: "file.sort"`, `status: "interpreted"`, 5 steps (`resolve_known_directory(downloads)` → `search_files(extension: "xlsx")` → `collect_file_metadata` → `sort_results(modified_date, descending)` → `present_results`).
- **Disposition:** Because `"مرتب کن"` explicitly requests sorting while preserving the `xlsx` filter in step 2, `file.sort` is the semantically correct classification. The frozen Phase 7.7 corpus file was **not** altered to inflate scores.

## 4. Phase 7.7 Corpus Scoring Transparency

| Scoring Rule | Phase 7.7 Baseline | Phase 7.8 Result | Notes |
|---|---|---|---|
| Phase 7.7 evaluator rule (`run_p77_full_regression.py:223`) | 465 / 476 (97.69%) | **466 / 476 (97.90%)** | `P77-CAL-042` fixed; `P77-CAL-040`/`054` are 0-step `low_confidence` refusals accepted by Phase 7.7's rule |
| Strict exact-match (`expected_intent` & `expected_status`) | Not reported | **464 / 476 (97.48%)** | Counts `P77-CAL-040` and `P77-CAL-054` as strict mismatches |
