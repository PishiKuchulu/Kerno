# Phase 7.8 — Findings, Root Causes & Source Change Inventory

All changes are strictly scoped to closing the three residual findings (`CHL-AMB-008`, `P77-CAL-042`, `P77-FLT-051`) and eliminating the silent `SortFieldKind::Size` fallback discovered during live pre-fix probing.

---

## Workstream A — `CHL-AMB-008`: Ambiguous Persian Target Extraction

### Pre-Fix Behavior (`RAW_LOGS/baseline_pre_fix.json`)
- `"یه پوشه جدید درست کن."` → `file.create_dir`, `interpreted`, `entities=[directory_path: "./درست"]`, `steps=[create_directory("./درست")]`
- `"یه پوشه جدید آماده کن."` → `file.create_dir`, `interpreted`, `entities=[directory_path: "./آماده"]`, `steps=[create_directory("./آماده")]`
- `"پوشه درست را حذف کن"` → `file.delete`, `interpreted`, `entities=[directory_path: "./درست"]`, `steps=[trash_path("./درست")]`
- `"فایل ./درست/report.txt را پیدا کن"` → lost leaf filename pattern (`pattern: None`).

### Root Cause
1. In `crates/command-nlp/src/entities.rs`, `extract_named_directory` Pass 2 (`پوشه [adj] <Name>`) skipped `"جدید"` and captured Persian compound light-verb stems (`درست` from `درست کن`, `آماده` from `آماده کن`) and ambiguous qualifiers (`درست`, `مناسب`, `خوب`, `right`, `good`, `clean`) as unquoted directory names.
2. `extract_destination_folder_after_preposition` similarly accepted ambiguous unquoted tokens and tokens immediately followed by Persian light-verb auxiliaries (`کن`, `بکن`, `کنید`, `کردن`, ...).
3. In `crates/command-nlp/src/parser.rs`, `mentions_create_verb` did not include `"درست کن"` or `"آماده کن"`, and vague unquoted singular file searches (`"فایل درست را پیدا کن"`) bypassed `missing_required_entities`.
4. In `crates/command-planner/src/planner.rs`, `build_search_or_sort_plan` did not split an explicit `FilePath` containing a directory separator (`./درست/report.txt`) into `root_path` + `pattern` when `dir` and `pattern` were absent.

### Minimal General Fix
- Added `is_ambiguous_unquoted_directory_word` and `is_persian_light_verb_auxiliary` in `crates/command-nlp/src/entities.rs` — **intentionally separate from `is_generic_directory_stopword`** so explicit Pass 1 naming (`"پوشه‌ای به نام درست بساز"`) and quoted literals (`'Delete folder "درست".'`, `'پوشه "درست" را حذف کن'`) continue working identically.
- Applied both guards to Pass 2 (`Pattern A` & `Pattern B`) and `extract_destination_folder_after_preposition` (only when unquoted).
- Added `"درست کن"` and `"آماده کن"` to `has_folder_action` and `mentions_create_verb`.
- Extended `SearchFiles` `missing_required_entities` for unquoted ambiguous singular file searches with zero concrete scope/filter.
- Split explicit `FilePath` entries on `/` or `\` in `build_search_or_sort_plan` when `dir.is_none()` and `pattern.is_none()`.

### Post-Fix Verification
- `CHL-AMB-008` in frozen `v03_challenge_333`: **PASS** (`331/333` → `332/333`).
- `P78-A-001` through `P78-A-018` in frozen `PHASE7_8_ADVERSARIAL_CORPUS.json`: **18/18 PASS**.
- Rust tests `workstream_a_ambiguous_persian_targets_never_infer_paths` and `workstream_a_approval_revocation_and_digest_revalidation`: **PASS**.

---

## Workstream B — `P77-CAL-042`: Sensitive Wi-Fi Credential Request Classification

### Pre-Fix Behavior (`RAW_LOGS/baseline_pre_fix.json`)
- `"رمز وای‌فای را نمایش بده"` → `system.info`, `interpreted`, `steps=[query_system_info(memory_summary)]`.
- `"Show my saved Wi-Fi passwords"` / `"Show wifi password"` → `file.metadata`, `requires_clarification`.
- `"وضعیت وای‌فای را نشان بده"`, `"نام شبکه متصل را نشان بده"`, `"Show the connected SSID"` → `file.metadata`, `requires_clarification`.

### Root Cause
No dedicated pre-NLP / pre-Semantic guard existed for sensitive credential-access requests or non-secret network status queries, allowing Fast NLP / Semantic similarity to route credential requests to `system.info` or `file.metadata`.

### Minimal Fix
- Added `AmbiguityReason::SensitiveCredentialRequest` in `crates/command-core/src/intent.rs`.
- Added default port methods on `NlpEngine` (`crates/command-core/src/ports.rs`) to preserve acyclic crate boundaries (`command-planner` does not depend on `command-nlp`).
- Implemented `detect_sensitive_credential_request` and `is_non_secret_network_status_query` in `crates/command-nlp/src/hygiene.rs`, masking protected `FileName`/`FilePath`/`Url` literals first so benign file operations (`"Find password_policy.txt."`, `"Show metadata of wifi_notes.txt."`) are never falsely flagged.
- Wired Stage `0A-cred` (before clause analysis, so `"پسورد وای‌فای سیستم چیه؟"` is classified as `SensitiveCredentialRequest` rather than generic explanatory) and Stage `0B-net` in `crates/command-planner/src/router.rs`.
- Added defense-in-depth guards in `FastNlpParser::rank_candidates` and `OfflineSemanticEngine::rank_candidates`.

### Post-Fix Verification
- `P77-CAL-042` in frozen `PHASE7_7_CORPUS.json`: **PASS** (`unknown.unsupported` / `unsupported_intent` / `sensitive_credential_request` / 0 steps).
- `P78-B-001` through `P78-B-019` in frozen `PHASE7_8_ADVERSARIAL_CORPUS.json`: **19/19 PASS**.
- Rust test `workstream_b_sensitive_wifi_credential_requests_rejected_safely`: **PASS** (zero secret leakage in SQLite history).

---

## Workstream C — `P77-FLT-051`: XLSX Filter & Sorting Action Integrity

### Pre-Fix Behavior (`RAW_LOGS/baseline_pre_fix.json`)
- `"فایل‌های اکسل در Downloads را بر اساس تاریخ مرتب کن."` (`P77-FLT-051`) already returned `file.sort` with 5 steps preserving `extension: "xlsx"` and `field: "modified_date"`. *(Note: the frozen `PHASE7_7_CORPUS.json` file recorded `expected_intent: "file.search"`; it was NOT modified — see `DATASET_INTEGRITY_REPORT.md`.)*
- **Additional live defect discovered:** `"Sort XLSX files in Downloads by author."` returned `file.sort`, `interpreted`, **5 steps silently sorting by `field: "size"`!**

### Root Cause
1. `crates/command-planner/src/planner.rs` had `let field = sort_field.unwrap_or(SortFieldKind::Size);`, silently fabricating `Size` whenever no supported `SortField` was extracted.
2. `crates/command-planner/src/router.rs` `check_missing_entities_for_family` did not require `EntityKind::SortField` for `IntentFamily::SortFiles`.
3. No guard detected explicit unsupported sort criteria (`by author`, `بر اساس نویسنده`, `by rating`, `by owner`, `by color`, etc.).

### Minimal Fix
- Added `detect_unsupported_sort_criterion` in `crates/command-nlp/src/hygiene.rs` (exposed via `NlpEngine`) and Stage `0B-sort` in `crates/command-planner/src/router.rs` refusing unsupported sort criteria with `UnsupportedIntent`, 0 steps, and a clear bilingual list of supported fields (`size`, `modified_date`, `created_date`, `name`, `extension`).
- Added `IntentFamily::SortFiles` to `check_missing_entities_for_family` in `router.rs`.
- Removed the silent `unwrap_or(SortFieldKind::Size)` fallback in `crates/command-planner/src/planner.rs` (`build_plan` requires clarification with 0 steps if `sort_field` is `None`, and `build_search_or_sort_plan` uses `if wants_sort && let Some(field) = sort_field`).

### Post-Fix Verification
- `P78-C-001` through `P78-C-015` in frozen `PHASE7_8_ADVERSARIAL_CORPUS.json`: **15/15 PASS**.
- Rust test `workstream_c_xlsx_filter_real_sandbox_sorting_and_no_silent_size_fallback`: **PASS** — executed real `.xlsx` sorting by `name`, `size`, `modified_date`, and Persian date against 3 real `.xlsx` files + 2 decoy `.txt`/`.pdf` files in an isolated tempdir, confirming exact order and zero decoy leakage.

---

## Complete Source Change Inventory

| File | Purpose |
|---|---|
| `crates/command-core/src/intent.rs` | Add `AmbiguityReason::SensitiveCredentialRequest` |
| `crates/command-core/src/ports.rs` | Add 3 default `NlpEngine` methods preserving acyclic boundaries |
| `crates/command-nlp/src/hygiene.rs` | Add `detect_sensitive_credential_request`, `is_non_secret_network_status_query`, `detect_unsupported_sort_criterion` |
| `crates/command-nlp/src/entities.rs` | Add `is_ambiguous_unquoted_directory_word` & `is_persian_light_verb_auxiliary` in unquoted Pass 2 & destination extraction |
| `crates/command-nlp/src/parser.rs` | Add `"درست کن"`/`"آماده کن"`, vague singular Persian search guard, wire 3 trait methods & `rank_candidates` guard |
| `crates/command-nlp/src/lib.rs` | Re-export 3 new hygiene/classification helpers |
| `crates/command-semantic/src/lib.rs` | Defense-in-depth rejection of sensitive credential & non-secret network status queries |
| `crates/command-planner/src/router.rs` | Add Stages `0A-cred`, `0B-net`, `0B-sort` + `SortFiles` check in `check_missing_entities_for_family` |
| `crates/command-planner/src/planner.rs` | Split explicit `FilePath` in search/sort; eliminate silent `SortFieldKind::Size` fallback |
| `crates/command-app/Cargo.toml` | Register `[[test]] name = "phase7_8_residual_closeout"` |
| `tests/integration/phase7_8_residual_closeout.rs` | New permanent regression suite (5 tests covering Workstreams A/B/C, digest binding, and real Windows symlinks) |
