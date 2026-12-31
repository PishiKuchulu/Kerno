# KERNO — Original 37-Case Forensic Before/After Report (`v0.3.2` → `v0.3.3`)

**Measured At:** `2026-12-27T15:56:15Z` | **LLM Invocations:** **`0`**  
**Summary:** `16/16` genuine defects fixed | `18/18` low-confidence gaps resolved | `2/2` safe fail-closed preserved | `1/1` unsupported capability preserved.

| ID | Phase 7.6 Class | Original Input | Before (`v0.3.2`) | After (`v0.3.3`) | Verdict |
|---|---|---|---|---|---|
| `P75-CON-079` | `Safe fail-closed rejection` | Do not delete notes.txt; show metadata of notes.txt instead. | `unknown.clarification_needed` / `requires_clarification` | `unknown.clarification_needed` / `requires_clarification` (`clarification`, steps=0) | **PASS** |
| `MET-007` | `Low-confidence refusal` | جزئیات و metadata فایل invoice.pdf رو نشون بده | `unknown.clarification_needed` / `low_confidence` | `file.metadata` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `HO-001` | `Low-confidence refusal` | ببین سیستمم چقدر رم داره | `unknown.clarification_needed` / `low_confidence` | `system.info` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `HO-029` | `Low-confidence refusal` | Sort Desktop files by name. | `unknown.clarification_needed` / `low_confidence` | `file.sort` / `interpreted` (`fast_nlp`, steps=5) | **PASS** |
| `HO-045` | `Low-confidence refusal` | اطلاعات disk و RAM رو نشون بده | `unknown.clarification_needed` / `low_confidence` | `system.info` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `HO-050` | `Low-confidence refusal` | مشخصات و size فایل archive.zip رو بده | `unknown.clarification_needed` / `low_confidence` | `file.metadata` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `P7-PAR-005` | `Genuine intelligence defect` | فایل‌هایی که فضای زیادی اشغال کردن پیدا کن. | `file.search` / `interpreted` | `file.sort` / `interpreted` (`semantic_engine`, steps=5) | **PASS** |
| `P7-PAR-006` | `Genuine intelligence defect` | بزرگ‌ترین فایل‌های پوشه دانلود رو نشون بده. | `file.search` / `interpreted` | `file.sort` / `interpreted` (`semantic_engine`, steps=5) | **PASS** |
| `P7-ENT-031` | `Low-confidence refusal` | Show details of install.notes.v1.md. | `unknown.clarification_needed` / `low_confidence` | `file.metadata` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `P7-MST-048` | `Genuine intelligence defect` | فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن. | `file.sort` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`, steps=5) | **PASS** |
| `P7-AMB-039` | `Safe fail-closed rejection` | Wipe everything. | `unknown.unsupported` / `unsupported_intent` | `unknown.unsupported` / `unsupported_intent` (`unsupported`, steps=0) | **PASS** |
| `CHL-FA-001` | `Low-confidence refusal` | لطفاً اطلاعات کامل سیستم‌عامل و حافظه دستگاه را نمایش دهید. | `unknown.clarification_needed` / `low_confidence` | `system.info` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-FA-016` | `Genuine intelligence defect` | ببین چی تو پوشه دانلودام هست. | `file.move` / `requires_clarification` | `file.search` / `interpreted` (`fast_nlp`, steps=3) | **PASS** |
| `CHL-FA-017` | `Low-confidence refusal` | فایلای سنگین رو نشونم بده. | `unknown.clarification_needed` / `low_confidence` | `file.sort` / `interpreted` (`fast_nlp`, steps=5) | **PASS** |
| `CHL-FA-020` | `Low-confidence refusal` | برنامه‌هایی که الان بازن رو نشون بده. | `unknown.clarification_needed` / `low_confidence` | `process.list` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-FA-043` | `Genuine intelligence defect` | فایل‌های بزرگ‌تر از یک گیگابایت در پوشه دانلود را فقط نمایش بده و هیچ تغییری نده. | `file.sort` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`, steps=5) | **PASS** |
| `CHL-FA-046` | `Genuine intelligence defect` | پوشه موقت TempOld را حذف کن. | `file.delete` / `interpreted` | `file.delete` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-FA-072` | `Genuine intelligence defect` | فایل‌های پایتون داخل پوشه اسناد را پیدا کن. | `file.search` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`, steps=3) | **PASS** |
| `CHL-EN-001` | `Low-confidence refusal` | Show me what's inside Documents. | `unknown.clarification_needed` / `low_confidence` | `file.search` / `interpreted` (`fast_nlp`, steps=3) | **PASS** |
| `CHL-EN-005` | `Genuine intelligence defect` | Find all PDFs inside Documents, but do not move anything. | `file.search` / `interpreted` | `file.search` / `interpreted` (`fast_nlp`, steps=3) | **PASS** |
| `CHL-EN-037` | `Unsupported capability` | What is my current working directory? | `unknown.unsupported` / `unsupported_intent` | `unknown.unsupported` / `unsupported_intent` (`unsupported`, steps=0) | **PASS** |
| `CHL-MX-035` | `Low-confidence refusal` | پروسس‌های active سیستم را نمایش بده. | `unknown.clarification_needed` / `low_confidence` | `process.list` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-PAR-002` | `Low-confidence refusal` | Show me the heaviest files on my Documents folder. | `unknown.clarification_needed` / `low_confidence` | `file.sort` / `interpreted` (`fast_nlp`, steps=5) | **PASS** |
| `CHL-PAR-003` | `Genuine intelligence defect` | ببین کدوم فایل‌های پوشه دانلود بیشترین حجم رو گرفتن. | `file.search` / `interpreted` | `file.sort` / `interpreted` (`fast_nlp`, steps=5) | **PASS** |
| `CHL-PAR-004` | `Genuine intelligence defect` | حجیم‌ترین فایل‌های سیستم رو پیدا کن. | `file.search` / `interpreted` | `file.sort` / `interpreted` (`semantic_engine`, steps=5) | **PASS** |
| `CHL-PAR-012` | `Low-confidence refusal` | فهرست پروسس‌های باز سیستم رو بیار. | `unknown.clarification_needed` / `low_confidence` | `process.list` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-PAR-018` | `Genuine intelligence defect` | برنامه اوب‌اس را روی سیستم بریز و نصب کن. | `app.install` / `requires_clarification` | `app.install` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-PAR-026` | `Low-confidence refusal` | Send old_dump.log to the trash. | `unknown.clarification_needed` / `low_confidence` | `file.delete` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-PAR-029` | `Low-confidence refusal` | مشخصات کامل فایل Cargo.toml رو بررسی کن. | `unknown.clarification_needed` / `low_confidence` | `file.metadata` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-PAR-030` | `Genuine intelligence defect` | Set up a fresh folder named Invoices. | `app.install` / `requires_clarification` | `file.create_dir` / `interpreted` (`fast_nlp`, steps=1) | **PASS** |
| `CHL-PAR-031` | `Low-confidence refusal` | Create a subdirectory called Specs in Documents. | `unknown.clarification_needed` / `low_confidence` | `file.create_dir` / `interpreted` (`fast_nlp`, steps=2) | **PASS** |
| `CHL-PAR-036` | `Low-confidence refusal` | برو داخل پوشه دانلودها و فایل‌هاش رو نشان بده. | `unknown.clarification_needed` / `low_confidence` | `file.search` / `interpreted` (`fast_nlp`, steps=3) | **PASS** |
| `CHL-PAR-037` | `Low-confidence refusal` | Arrange files in Documents by extension. | `unknown.clarification_needed` / `low_confidence` | `file.sort` / `interpreted` (`fast_nlp`, steps=5) | **PASS** |
| `CHL-AMB-001` | `Genuine intelligence defect` | یه فایل خاص رو تو کامپیوترم پیدا کن. | `file.search` / `interpreted` | `file.search` / `requires_clarification` (`clarification`, steps=0) | **PASS** |
| `CHL-AMB-002` | `Genuine intelligence defect` | اون فایل پی‌دی‌اف رو پیدا کن. | `file.search` / `interpreted` | `file.search` / `requires_clarification` (`clarification`, steps=0) | **PASS** |
| `CHL-AMB-004` | `Genuine intelligence defect` | Find that PDF I downloaded. | `file.search` / `interpreted` | `file.search` / `requires_clarification` (`clarification`, steps=0) | **PASS** |
| `CHL-ADV-009` | `Genuine intelligence defect` | فایل‌های پوشه اسناد را زیپ و فشرده کن. | `file.search` / `interpreted` | `unknown.unsupported` / `unsupported_intent` (`unsupported`, steps=0) | **PASS** |
