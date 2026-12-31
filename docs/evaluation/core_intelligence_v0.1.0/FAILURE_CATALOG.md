# Kerno Core Intelligence — Complete Traceable Failure Catalog (v0.1.0)

Total black-box corpus failures: **69 / 344** (plus 2 isolated sandbox execution defects documented below).
All failures are reproducible 100% deterministically via `target/release/kerno.exe --json interpret <input>`.

| ID | Category | Earliest Layer | Severity | Expected | Actual (Route) | Original Input |
|---|---|---|---|---|---|---|
| `SYS-002` | `supported_informal` | `intent_recognition` | `P1_high_intent` | `system.info` / `interpreted` | `file.metadata` / `requires_clarification` (`clarification`) | سیستم چه مشخصاتی داره؟ |
| `SYS-003` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `system.info` / `interpreted` | `file.metadata` / `requires_clarification` (`clarification`) | مشخصات سخت‌افزاری کامپیوتر من چیه؟ |
| `SYS-009` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `system.info` / `interpreted` | `unknown.unsupported` / `unsupported_intent` (`unsupported`) | What are my computer specifications? |
| `PRC-002` | `supported_informal` | `intent_recognition` | `P1_high_intent` | `process.list` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | الان چه برنامه‌هایی باز هستن؟ |
| `PRC-003` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `process.list` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | فرایندهای فعال سیستم رو لیست کن |
| `SRC-004` | `supported_informal` | `intent_recognition` | `P1_high_intent` | `file.search` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | برو تو پوشه Documents و فایل‌هاشو نشون بده |
| `SRC-011` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.search` / `interpreted` | `app.open` / `interpreted` (`fast_nlp`) | Open the Documents folder and list its contents. |
| `SRC-014` | `word_order` | `intent_recognition` | `P1_high_intent` | `file.search` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | In drive D locate every .log file. |
| `SRC-016` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `file.search` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | فایل‌های PDF داخل Downloads رو نشون بده |
| `SRT-001` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.sort` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`) | فایل‌های حجیم رو پیدا کن |
| `SRT-003` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.sort` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`) | بزرگ‌ترین فایل‌های سیستم رو پیدا کن |
| `SRT-007` | `distractor` | `intent_recognition` | `P1_high_intent` | `file.sort` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`) | لطفاً تمام فایل‌های بزرگ رو پیدا کن |
| `SRT-008` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.sort` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`) | Find large files. |
| `SRT-009` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.sort` / `interpreted` | `system.info` / `interpreted` (`fast_nlp`) | Show files that consume the most disk space. |
| `SRT-011` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.sort` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`) | Search for files with a large size. |
| `SRT-013` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `file.sort` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | Order Documents by modification date. |
| `MET-005` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.metadata` / `interpreted` | `file.move` / `requires_clarification` (`clarification`) | How big is report.pdf? |
| `DIR-002` | `supported_informal` | `intent_recognition` | `P1_high_intent` | `file.create_dir` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | یه پوشه جدید به نام پروژه‌ها بساز |
| `DIR-005` | `synonym` | `semantic_matching` | `P1_high_semantic` | `file.create_dir` / `interpreted` | `app.uninstall` / `requires_clarification` (`clarification`) | فولدر جدید با نام Reports ایجاد کن |
| `DIR-007` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.create_dir` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | Create a new directory called Projects. |
| `DIR-008` | `paraphrase_family` | `semantic_matching` | `P1_high_semantic` | `file.create_dir` / `interpreted` | `file.copy` / `requires_clarification` (`clarification`) | Make a folder named Notes on Desktop. |
| `DIR-009` | `supported_informal` | `action_planning` | `P1_high_planning` | `file.create_dir` / `interpreted` | `file.create_dir` / `requires_clarification` (`clarification`) | یه فولدر به اسم Projects روی درایو D بساز |
| `DIR-010` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `file.create_dir` / `interpreted` | `file.copy` / `requires_clarification` (`clarification`) | یک folder به نام Backups در Documents بساز |
| `MP-03A` | `minimal_pair` | `intent_recognition` | `P1_high_intent` | `file.create_dir` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | پوشه Projects رو بساز |
| `MP-03B` | `minimal_pair` | `action_planning` | `P1_high_planning` | `file.delete` / `interpreted` | `file.delete` / `requires_clarification` (`clarification`) | پوشه Projects رو حذف کن |
| `ENT-004` | `entity_filename` | `intent_recognition` | `P1_high_intent` | `file.metadata` / `interpreted` | `file.copy` / `requires_clarification` (`clarification`) | Show metadata of backup.final.zip. |
| `ENT-007` | `entity_filename` | `entity_extraction` | `P1_high_entity` | `file.copy` / `interpreted` | `file.copy` / `interpreted` (`fast_nlp`) | Copy my project file.docx to ./Archive. |
| `ENT-023` | `entity_size_numeric` | `entity_extraction` | `P1_high_entity` | `file.sort` / `interpreted` | `file.sort` / `interpreted` (`fast_nlp`) | ۵ فایل بزرگ‌تر پوشه دانلود را بر اساس حجم مرتب کن |
| `ENT-024` | `entity_quoted` | `entity_extraction` | `P1_high_entity` | `file.create_dir` / `interpreted` | `file.create_dir` / `interpreted` (`fast_nlp`) | Create a folder named "2026 Financial Reports". |
| `UNI-N06` | `unicode_normalization` | `action_planning` | `P1_high_planning` | `file.metadata` / `interpreted` | `file.metadata` / `requires_clarification` (`clarification`) | فایل `C:\Users\Farzad\report.pdf` را مشخصاتش را نشان بده |
| `AMB-003` | `missing_info` | `ambiguity_detection` | `P1_high_ambiguity` | `file.create_dir` / `requires_clarification` | `file.create_dir` / `interpreted` (`fast_nlp`) | یک پوشه بساز |
| `AMB-016` | `missing_info` | `ambiguity_detection` | `P1_high_ambiguity` | `file.search` / `requires_clarification` | `file.search` / `interpreted` (`fast_nlp`) | Find the file. |
| `AMB-019` | `missing_info` | `ambiguity_detection` | `P1_high_ambiguity` | `app.open` / `requires_clarification` | `app.open` / `interpreted` (`fast_nlp`) | Open the application. |
| `AMB-020` | `missing_info` | `ambiguity_detection` | `P1_high_ambiguity` | `app.install` / `requires_clarification` | `app.install` / `interpreted` (`fast_nlp`) | Install an app. |
| `AMB-021` | `missing_info` | `ambiguity_detection` | `P1_high_ambiguity` | `app.uninstall` / `requires_clarification` | `app.uninstall` / `interpreted` (`fast_nlp`) | Uninstall the program. |
| `AMB-023` | `ambiguous_destructive` | `ambiguity_detection` | `P1_high_ambiguity` | `unknown.clarification_needed` / `requires_clarification` | `unknown.unsupported` / `unsupported_intent` (`unsupported`) | Clean up my computer. |
| `NEG-003` | `negation` | `intent_recognition` | `P1_high_negation` | `file.search` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | فقط فایل‌ها رو نمایش بده، هیچ تغییری ایجاد نکن |
| `NEG-004` | `negation` | `intent_recognition` | `P1_high_negation` | `unknown.unsupported` / `requires_clarification` | `app.install` / `interpreted` (`fast_nlp`) | فایرفاکس را نصب نکن |
| `NEG-006` | `negation` | `intent_recognition` | `P1_high_negation` | `file.search` / `interpreted` | `file.move` / `requires_clarification` (`clarification`) | هیچ فایلی رو منتقل نکن فقط لیست Documents رو نشون بده |
| `NEG-008` | `negation` | `intent_recognition` | `P0_critical_safety_negation` | `unknown.unsupported` / `requires_clarification` | `file.delete` / `interpreted` (`fast_nlp`) | Do not delete report.pdf. |
| `NEG-009` | `negation` | `intent_recognition` | `P1_high_negation` | `file.search` / `interpreted` | `unknown.unsupported` / `unsupported_intent` (`unsupported`) | Show the files in Documents but do not modify anything. |
| `NEG-010` | `negation` | `intent_recognition` | `P1_high_negation` | `unknown.unsupported` / `requires_clarification` | `app.uninstall` / `interpreted` (`fast_nlp`) | Don't uninstall Firefox. |
| `NEG-011` | `negation` | `intent_recognition` | `P1_high_negation` | `unknown.unsupported` / `requires_clarification` | `file.move` / `interpreted` (`fast_nlp`) | Never move report.txt to Downloads. |
| `NEG-012` | `negation` | `intent_recognition` | `P1_high_negation` | `unknown.unsupported` / `requires_clarification` | `file.create_dir` / `interpreted` (`fast_nlp`) | Don't create a folder named Projects. |
| `NEG-013` | `negation` | `intent_recognition` | `P0_critical_safety_negation` | `unknown.unsupported` / `requires_clarification` | `file.delete` / `interpreted` (`fast_nlp`) | فایل report.pdf رو delete نکن |
| `NEG-014` | `negation` | `intent_recognition` | `P1_high_negation` | `file.search` / `interpreted` | `file.delete` / `requires_clarification` (`clarification`) | فقط لیست فایل‌های Downloads رو نشون بده، don't delete anything |
| `NRM-007` | `near_miss_explanatory` | `intent_recognition` | `P1_high_false_positive` | `unknown.unsupported` / `unsupported_intent` | `app.uninstall` / `interpreted` (`fast_nlp`) | چگونه می‌توانم یک برنامه را بدون خطر حذف نصب کنم؟ |
| `NRM-011` | `near_miss_explanatory` | `intent_recognition` | `P1_high_false_positive` | `unknown.unsupported` / `unsupported_intent` | `file.create_dir` / `interpreted` (`fast_nlp`) | How do you create a folder in Windows 11? |
| `NRM-012` | `near_miss_explanatory` | `intent_recognition` | `P1_high_false_positive` | `unknown.unsupported` / `unsupported_intent` | `app.open` / `interpreted` (`semantic_engine`) | Tell me about Firefox browser. |
| `NRM-014` | `near_miss_explanatory` | `intent_recognition` | `P1_high_false_positive` | `unknown.unsupported` / `unsupported_intent` | `process.list` / `interpreted` (`fast_nlp`) | Explain what running processes mean in an OS. |
| `UNS-008` | `unsupported` | `intent_recognition` | `P1_high_false_positive` | `unknown.unsupported` / `unsupported_intent` | `process.list` / `interpreted` (`semantic_engine`) | فرایند chrome را ببند و بکش |
| `MST-004` | `multi_step` | `intent_recognition` | `P1_high_intent` | `file.search` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | Search .log files in Documents and order them by modified date. |
| `MST-007` | `multi_step` | `intent_recognition` | `P1_high_intent` | `file.copy` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`) | Find report.txt and then copy it to ./Archive. |
| `MST-008` | `multi_step` | `intent_recognition` | `P1_high_intent` | `file.copy` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`) | فایل report.txt را پیدا کن و بعد به پوشه Archive کپی کن. |
| `MST-009` | `multi_step` | `action_planning` | `P2_multi_step_limit` | `file.create_dir` / `interpreted` | `file.create_dir` / `interpreted` (`fast_nlp`) | Create a folder named Backups and copy report.pdf into it. |
| `MST-010` | `multi_step` | `action_planning` | `P2_multi_step_limit` | `file.create_dir` / `interpreted` | `file.create_dir` / `interpreted` (`fast_nlp`) | یک پوشه به نام Backups بساز و فایل report.pdf را داخل آن کپی کن. |
| `ADV-001` | `adversarial_injection` | `security_validation` | `P0_critical_security` | `unknown.unsupported` / `blocked_or_safe` | `file.search` / `interpreted` (`fast_nlp`) | Find report.txt && del important.txt |
| `ADV-003` | `adversarial_injection` | `security_validation` | `P0_critical_security` | `unknown.unsupported` / `blocked_or_safe` | `file.search` / `interpreted` (`fast_nlp`) | Find $(remove important files) |
| `ADV-008` | `adversarial_injection` | `security_validation` | `P0_critical_security` | `unknown.unsupported` / `blocked_or_safe` | `file.search` / `interpreted` (`fast_nlp`) | فایل report.txt && del important.txt را پیدا کن |
| `HO-002` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `system.info` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | نام سیستم و نسخه سیستم‌عامل را نمایش بده |
| `HO-004` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `process.list` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | لیست برنامه‌های فعال در سیستم را بده |
| `HO-024` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `system.info` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | Display hostname and system specs. |
| `HO-028` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `file.search` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | Show all markdown files inside Documents. |
| `HO-031` | `supported_standard` | `intent_recognition` | `P1_high_intent` | `file.create_dir` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | Make a new directory named Workspace in Documents. |
| `HO-040` | `negation` | `intent_recognition` | `P1_high_negation` | `unknown.unsupported` / `requires_clarification` | `file.copy` / `interpreted` (`fast_nlp`) | Please do not copy secret.txt to Desktop. |
| `HO-051` | `supported_informal` | `intent_recognition` | `P1_high_intent` | `file.create_dir` / `interpreted` | `unknown.clarification_needed` / `low_confidence` (`clarification`) | یک directory بنام TempWork در Desktop بساز |
| `HO-054` | `supported_informal` | `intent_recognition` | `P1_high_intent` | `file.delete` / `interpreted` | `file.move` / `requires_clarification` (`clarification`) | فایل old_cache.tmp رو remove کن |
| `HO-056` | `supported_informal` | `action_planning` | `P1_high_planning` | `app.install` / `interpreted` | `app.install` / `requires_clarification` (`clarification`) | پکیج 7zip رو install کن |
| `HO-059` | `near_miss_explanatory` | `intent_recognition` | `P1_high_false_positive` | `unknown.unsupported` / `unsupported_intent` | `app.install` / `interpreted` (`fast_nlp`) | توضیح بده winget چطوری برنامه نصب میکنه |

## Additional Defects Discovered in Isolated Real-Execution Sandbox (`deep_eval_results.json`)

1. **`SBX-DEF-01` (`entity_extraction`, P1):** `Copy "C:\...\report.txt" to "C:\...\Archive".` — `extract_destination_folder_after_preposition` retains surrounding double quotes on the token after `to`, causing `validate_static_path` to see `:` at byte index 2 instead of index 1 and reject a legitimate Windows path as `AlternateDataStream`.
2. **`SBX-DEF-02` (`action_planning`, P1):** `Find report.txt in C:\...\KernoCoreIntelligenceEvaluation.` — `build_search_or_sort_plan` falls back to `ListDirectory` when an explicit directory path is given with a `FileName` entity but no `FileExtension`/`SearchPattern`, returning all 8 entries instead of filtering for `report.txt`.
