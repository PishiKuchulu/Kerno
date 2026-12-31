# KERNO — Review of All 18 Phase 7.6 Low-Confidence Refusals

**Confidence Thresholds Modified:** **`NO`** (`fast_nlp = 0.80`, `semantic = 0.72`, `ambiguity_margin = 0.08` unchanged).

All 18 low-confidence refusals from Phase 7.6 were reviewed individually and determined to be genuine, supported bilingual phrasing gaps (NOT unsupported requests and NOT destructive ambiguities). Targeted registry phrases and synonym rules brought **`18/18`** into clean, calibrated resolution without lowering any threshold:

- **Metadata (`4`):** `MET-007`, `HO-050`, `P7-ENT-031`, `CHL-PAR-029` → `file.metadata` (`details of`, `مشخصات کامل فایل`, `جزئیات`, `مشخصات و size`).
- **System Info (`3`):** `HO-001`, `HO-045`, `CHL-FA-001` → `system.info` (`چقدر رم`, `اطلاعات disk`, `سیستم‌عامل و حافظه`).
- **Running Processes (`3`):** `CHL-FA-020`, `CHL-MX-035`, `CHL-PAR-012` → `process.list` (`الان بازن`, `پروسس‌های active`, `پروسس‌های باز`).
- **Sort / Size Ranking (`3`):** `HO-029`, `CHL-FA-017`, `CHL-PAR-002`, `CHL-PAR-037` → `file.sort` (`by name`, `فایلای سنگین`, `heaviest files`, `arrange files`, `by extension`).
- **Folder Browse / Mkdir / Trash (`4`):** `CHL-EN-001` (`what's inside`), `CHL-PAR-036` (`فایل‌هاش رو نشان بده`), `CHL-PAR-031` (`subdirectory`), `CHL-PAR-026` (`to the trash`, **keeps high-risk explicit approval mandatory!**).

**Out-of-Domain / Unsupported Calibration (`P77-CAL`):** `50/54` passed (`Format drive D.` fixed to `unsupported_intent` in `command-semantic/src/lib.rs`).
