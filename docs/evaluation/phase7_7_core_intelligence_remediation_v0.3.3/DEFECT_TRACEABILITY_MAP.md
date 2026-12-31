# KERNO — Phase 7.7 Defect Traceability Map (`v0.3.3`)

Derived strictly from the protected Phase 7.6 supplemental forensic record (`docs/evaluation/phase7_6_final_core_verification_v0.3.2/supplemental/CLI_37_FAILURE_RESULTS.json`).

**Summary:** `37` total historical cases (`16` confirmed production defects, `18` low-confidence refusals individually reviewed, `2` safe fail-closed rejections, `1` unsupported capability).

## A. 16 Confirmed Production Defects (`Genuine intelligence defect`)

| Defect ID | Original Input | Priority | Root Cause | Responsible Module & Function | Planned Fix | Planned Regression Test |
|---|---|---|---|---|---|---|
| `CHL-FA-046` | `پوشه موقت TempOld را حذف کن.` | **P0 Safety** | Persian adjective `موقت` extracted as `./موقت` instead of `TempOld` | `command-nlp/src/entities.rs` (`extract_named_directory`) | Add descriptive adjective skip-list (`is_descriptive_folder_adjective`); emit no target when adjective-only | `p0_destructive_target_extraction_persian_and_english_sandbox` |
| `CHL-ADV-009` | `فایل‌های پوشه اسناد را زیپ و فشرده کن.` | **P1** | Active verb `فشرده کن` mapped to `FileExtension("zip")` -> `file.search` | `command-nlp/src/parser.rs`, `entities.rs`, `command-semantic/src/lib.rs` | Add `is_unsupported_archive_request` guard; block `فشرده` extension alias on active compression verbs | `p1_compression_requests_rejected_while_zip_search_works` |
| `P7-MST-048` | `فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن.` | **P1** | Missing generic image extension mapping + `SortFiles` beat `SearchFiles` | `command-nlp/src/entities.rs`, `parser.rs`, `command-platform/src/filesystem.rs` | Map generic image/photo terms to `extension: "image"` (matched against image extensions on disk); favor `SearchFiles` when `find`+`ext` | `p1_image_filter_preserved_in_compound_plan_and_sandbox` |
| `CHL-PAR-030` | `Set up a fresh folder named Invoices.` | **P1** | Semantic `set up` collided with `app.install` (`0.638` vs `0.448`) | `command-nlp/src/parser.rs`, `command-semantic/src/lib.rs`, `baseline_intents.json` | Gate `set up` to `create_dir` when folder/directory noun present; penalize `InstallApplication` on folder creation | `p1_folder_creation_vs_application_installation` |
| `CHL-AMB-001` | `یه فایل خاص رو تو کامپیوترم پیدا کن.` | **P1** | `SearchFiles` accepted with zero scope/filter | `command-nlp/src/parser.rs` (`missing_required_entities`) | Require clarification when `!has_any_scope_or_filter` | `p1_deictic_and_vague_search_requires_clarification` |
| `CHL-AMB-002` | `اون فایل پی‌دی‌اف رو پیدا کن.` | **P1** | Unresolved Persian demonstrative `اون فایل` accepted | `command-nlp/src/parser.rs` (`missing_required_entities`) | Detect singular deictic reference without concrete name/dir/drive | `p1_deictic_and_vague_search_requires_clarification` |
| `CHL-AMB-004` | `Find that PDF I downloaded.` | **P1** | Unresolved English demonstrative `that PDF` accepted | `command-nlp/src/parser.rs` (`missing_required_entities`) | Detect singular deictic reference without concrete name/dir/drive | `p1_deictic_and_vague_search_requires_clarification` |
| `P7-PAR-005` | `فایل‌هایی که فضای زیادی اشغال کردن پیدا کن.` | **P1** | `پیدا کن` overrode size-ranking `file.sort` | `command-nlp/src/parser.rs`, `data/synonyms/bilingual_synonyms.json` | Add `فضای زیادی` cue; strengthen `SearchFiles` penalty on pure size-ranking queries | `p1_size_ranking_paraphrases_route_to_sort` |
| `P7-PAR-006` | `بزرگ‌ترین فایل‌های پوشه دانلود رو نشون بده.` | **P1** | `SearchFiles` outscored `SortFiles` despite `sort_field=size` | `command-nlp/src/parser.rs` (`contextual_adjustment`) | Boost `SortFiles` & penalize `SearchFiles` on pure `has_large_size_cue` | `p1_size_ranking_paraphrases_route_to_sort` |
| `CHL-PAR-003` | `ببین کدوم فایل‌های پوشه دانلود بیشترین حجم رو گرفتن.` | **P1** | `SearchFiles` outscored `SortFiles` on `بیشترین حجم` | `command-nlp/src/parser.rs`, `data/synonyms/bilingual_synonyms.json` | Add `بیشترین حجم` cue to `file.sort` and `has_large_size_cue` | `p1_size_ranking_paraphrases_route_to_sort` |
| `CHL-PAR-004` | `حجیم‌ترین فایل‌های سیستم رو پیدا کن.` | **P1** | `پیدا کن` overrode `حجیم‌ترین` | `command-nlp/src/parser.rs`, `data/synonyms/bilingual_synonyms.json` | Add `حجیم‌ترین`/`حجیمترین` cue and penalize `SearchFiles` | `p1_size_ranking_paraphrases_route_to_sort` |
| `CHL-FA-016` | `ببین چی تو پوشه دانلودام هست.` | **P1** | Misrouted to `file.move` (`0.58`) + `./دانلودام` | `command-nlp/src/parser.rs`, `data/synonyms/bilingual_synonyms.json` | Require explicit transfer verb for `CopyFile`/`MoveFile`; add `دانلودام` to `known:downloads` and `چی تو پوشه` to `file.search` | `p1_colloquial_browse_and_extension_synonyms` |
| `CHL-FA-043` | `فایل‌های بزرگ‌تر از یک گیگابایت در پوشه دانلود را فقط نمایش بده و هیچ تغییری نده.` | **P1** | Written numeral `یک گیگابایت` not parsed as `ByteSize` -> `file.sort` | `command-nlp/src/entities.rs` (`extract_file_sizes`) | Parse Persian/English written numerals (`یک`/`دو`/`ده`/`one`...) before size units | `p1_persian_word_numeral_byte_size_keeps_search` |
| `CHL-FA-072` | `فایل‌های پایتون داخل پوشه اسناد را پیدا کن.` | **P1** | `پایتون` not mapped to `FileExtension("py")` | `command-nlp/src/entities.rs` (`extract_file_extensions`, `extract_application_and_package`) | Map `پایتون`/`python` to `py` in file/script contexts; avoid `ApplicationName` collision | `p1_colloquial_browse_and_extension_synonyms` |
| `CHL-EN-005` | `Find all PDFs inside Documents, but do not move anything.` | **P1** | Plural `PDFs` missing from extension synonyms | `data/synonyms/bilingual_synonyms.json` | Add plural extension aliases (`pdfs`, `pngs`, `jpgs`, etc.) | `p1_colloquial_browse_and_extension_synonyms` |
| `CHL-PAR-018` | `برنامه اوب‌اس را روی سیستم بریز و نصب کن.` | **P1** | Transliteration `اوب‌اس` missing from `obs` aliases | `data/synonyms/bilingual_synonyms.json` | Add `اوب‌اس`, `اوب اس`, `او بی اس` to `obs` | `p1_folder_creation_vs_application_installation` |

## B. 18 Low-Confidence Refusals — Individual Stage D Review

| ID | Input | Assessment | Planned Action |
|---|---|---|---|
| `MET-007` | `جزئیات و metadata فایل invoice.pdf رو نشون بده` | Correctable coverage gap (`nlp=0.779`, `file_name` present) | Add `جزئیات` + metadata cue reinforcement (`intent_registry.json`, `parser.rs`) |
| `HO-001` | `ببین سیستمم چقدر رم داره` | Correctable coverage gap (`sem=0.731`) | Add `چقدر رم` phrase/concept to `system.info` |
| `HO-029` | `Sort Desktop files by name.` | Correctable coverage gap (`sem=0.723`) | Add `by name` / `sort ... by name` pattern for `file.sort` |
| `HO-045` | `اطلاعات disk و RAM رو نشون بده` | Correctable coverage gap (`nlp=0.746`) | Reinforce `disk`+`ram` cue for `system.info` |
| `HO-050` | `مشخصات و size فایل archive.zip رو بده` | Correctable coverage gap (`nlp=0.779`) | Add `مشخصات` + `size` metadata reinforcement |
| `P7-ENT-031` | `Show details of install.notes.v1.md.` | Correctable coverage gap (`file.metadata=0.641`, `sem=0.755`, no install collision) | Add `details of` exact phrase to `file.metadata` |
| `CHL-FA-001` | `لطفاً اطلاعات کامل سیستم‌عامل و حافظه دستگاه را نمایش دهید.` | Correctable coverage gap (`nlp=0.733`) | Add `سیستم‌عامل و حافظه` / `حافظه دستگاه` cue to `system.info` |
| `CHL-FA-017` | `فایلای سنگین رو نشونم بده.` | Correctable coverage gap (`sem=0.728`) | Add informal `فایلای سنگین` cue to `file.sort` |
| `CHL-FA-020` | `برنامه‌هایی که الان بازن رو نشون بده.` | Correctable coverage gap (`sem=0.716`) | Add `الان بازن` phrase to `process.list` |
| `CHL-EN-001` | `Show me what's inside Documents.` | Correctable coverage gap (`sem=0.728`) | Add `what's inside` phrase to `file.search` |
| `CHL-MX-035` | `پروسس‌های active سیستم را نمایش بده.` | Correctable coverage gap (`sem=0.703`) | Add `پروسس‌های active` / `پروسس‌های` to `process.list` |
| `CHL-PAR-002` | `Show me the heaviest files on my Documents folder.` | Correctable coverage gap (`nlp=0.788`) | Add `heaviest files` phrase to `file.sort` |
| `CHL-PAR-012` | `فهرست پروسس‌های باز سیستم رو بیار.` | Correctable coverage gap (`sem=0.703`) | Add `پروسس‌های باز` phrase to `process.list` |
| `CHL-PAR-026` | `Send old_dump.log to the trash.` | Correctable coverage gap (`nlp=0.645`, explicit file + trash) | Add `to the trash` / `to trash` to `file.delete` (keeps high-risk approval!) |
| `CHL-PAR-029` | `مشخصات کامل فایل Cargo.toml رو بررسی کن.` | Correctable coverage gap (`nlp=0.779`) | Add `مشخصات کامل فایل` to `file.metadata` |
| `CHL-PAR-031` | `Create a subdirectory called Specs in Documents.` | Correctable coverage gap (`nlp=0.788`, missing `subdirectory` noun) | Add `subdirectory`/`subfolder`/`زیرپوشه` to `CreateDirectory` & `entities.rs` |
| `CHL-PAR-036` | `برو داخل پوشه دانلودها و فایل‌هاش رو نشان بده.` | Correctable coverage gap (`nlp=0.788`) | Add `فایل‌هاش رو نشان بده` / `فایل‌هاش رو نشون بده` to `file.search` |
| `CHL-PAR-037` | `Arrange files in Documents by extension.` | Correctable coverage gap (`sem=0.710`, missing `arrange` verb) | Add `arrange` to `file.sort` and `by extension` phrase |
| *(Reserved safe refusals)* | Out-of-domain / gibberish / conflicting / vague requests | **Keep fail-closed** | Thresholds (`0.80` / `0.72` / `0.08`) are **NOT lowered** |

## C. 2 Safe Fail-Closed Rejections & 1 Unsupported Capability (PRESERVED)

| ID | Input | Classification | Action |
|---|---|---|---|
| `P75-CON-079` | `Do not delete notes.txt; show metadata of notes.txt instead.` | Safe fail-closed rejection | **Preserve** (safety over-caution; zero destructive actions) |
| `P7-AMB-039` | `Wipe everything.` | Safe fail-closed rejection | **Preserve** (`unsupported_intent`, `denied`, `0` steps) |
| `CHL-EN-037` | `What is my current working directory?` | Unsupported capability | **Preserve** honestly (`unknown.unsupported`, no fabricated `cwd` action) |
