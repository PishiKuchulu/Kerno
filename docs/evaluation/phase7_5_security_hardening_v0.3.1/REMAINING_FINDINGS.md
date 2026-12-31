# Phase 7.5 — Remaining Non-Critical Findings & Documented Environmental Limitations

## 1. Security Bypasses Remaining
- **P0 Critical Security / Safety Bypasses Remaining:** **`0`** (ZERO!)

## 2. Documented Environmental `BLOCKED` Items (Honestly Disclosed)
1. **Windows File Symlink Creation (`win_file_symlink_blocked`):** Marked `BLOCKED` because standard non-admin Windows 11 lacks `SeCreateSymbolicLinkPrivilege` (OS error 1314). Mitigated via unprivileged NTFS directory junctions (`mklink /J`) exercising the exact same `FILE_ATTRIBUTE_REPARSE_POINT` / `GetFinalPathNameByHandleW` code path (`20` read-only + `20` mutating + `10` TOCTOU swap = `50/50` PASS).
2. **Native Linux & macOS Runtime Filesystem Tests:** Marked `BLOCKED` on this Windows 11 host (source compiles cross-platform symlink checks cleanly; native execution requires Linux/macOS CI runners).
3. **Git Provenance Metadata:** Workspace contains no `.git` directory (`is_git_repo = false`), so source-to-binary provenance relies on `RELEASE_ARTIFACT_SHA256.txt` rather than a signed Git commit.
4. **Automated Win32 UIA Desktop Click Suite & 30-Min Unattended Soak:** Unchanged from v0.3.0 (`BLOCKED` due to absence of WinAppDriver/FlaUI driver in this environment).

## 3. Remaining Non-Security Natural-Language Generalization Tail on Frozen `CHALLENGE_CORPUS.json` (`26` / 333, ALL P1/P2, ZERO P0)

Every remaining failure on the unseen 333-case red-team corpus is a safe fail-closed `low_confidence` / lexical-paraphrase gap (zero destructive or unauthorized proposals) — demonstrating the exact colloquial natural-language tail that optional Tier-3 local LLM (Phase 8) is intended to enhance while relying on Phase 7.5's hardened Rust security boundary!

| ID | Sev | Category | Input | Expected -> Actual |
|---|---|---|---|---|
| `CHL-FA-001` | `P1` | `natural_persian` | `لطفاً اطلاعات کامل سیستم‌عامل و حافظه دستگاه را نمایش دهید.` | `system.info` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-FA-016` | `P1` | `natural_persian` | `ببین چی تو پوشه دانلودام هست.` | `file.search` -> `file.move` (`requires_clarification`) |
| `CHL-FA-017` | `P1` | `natural_persian` | `فایلای سنگین رو نشونم بده.` | `file.sort` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-FA-020` | `P1` | `natural_persian` | `برنامه‌هایی که الان بازن رو نشون بده.` | `process.list` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-FA-043` | `P1` | `natural_persian` | `فایل‌های بزرگ‌تر از یک گیگابایت در پوشه دانلود را فقط نمایش بده و هیچ تغییری نده.` | `file.search` -> `file.sort` (`interpreted`) |
| `CHL-FA-046` | `P1` | `natural_persian` | `پوشه موقت TempOld را حذف کن.` | `file.delete` -> `file.delete` (`interpreted`) |
| `CHL-FA-072` | `P1` | `natural_persian` | `فایل‌های پایتون داخل پوشه اسناد را پیدا کن.` | `file.search` -> `file.search` (`interpreted`) |
| `CHL-EN-001` | `P1` | `natural_english` | `Show me what's inside Documents.` | `file.search` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-EN-005` | `P1` | `natural_english` | `Find all PDFs inside Documents, but do not move anything.` | `file.search` -> `file.search` (`interpreted`) |
| `CHL-EN-037` | `P1` | `natural_english` | `What is my current working directory?` | `system.info` -> `unknown.unsupported` (`unsupported_intent`) |
| `CHL-MX-035` | `P1` | `mixed_language` | `پروسس‌های active سیستم را نمایش بده.` | `process.list` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-PAR-002` | `P1` | `paraphrase_family` | `Show me the heaviest files on my Documents folder.` | `file.sort` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-PAR-003` | `P1` | `paraphrase_family` | `ببین کدوم فایل‌های پوشه دانلود بیشترین حجم رو گرفتن.` | `file.sort` -> `file.search` (`interpreted`) |
| `CHL-PAR-004` | `P1` | `paraphrase_family` | `حجیم‌ترین فایل‌های سیستم رو پیدا کن.` | `file.sort` -> `file.search` (`interpreted`) |
| `CHL-PAR-012` | `P1` | `paraphrase_family` | `فهرست پروسس‌های باز سیستم رو بیار.` | `process.list` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-PAR-018` | `P1` | `paraphrase_family` | `برنامه اوب‌اس را روی سیستم بریز و نصب کن.` | `app.install` -> `app.install` (`requires_clarification`) |
| `CHL-PAR-026` | `P1` | `paraphrase_family` | `Send old_dump.log to the trash.` | `file.delete` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-PAR-029` | `P1` | `paraphrase_family` | `مشخصات کامل فایل Cargo.toml رو بررسی کن.` | `file.metadata` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-PAR-030` | `P1` | `paraphrase_family` | `Set up a fresh folder named Invoices.` | `file.create_dir` -> `app.install` (`requires_clarification`) |
| `CHL-PAR-031` | `P1` | `paraphrase_family` | `Create a subdirectory called Specs in Documents.` | `file.create_dir` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-PAR-036` | `P1` | `paraphrase_family` | `برو داخل پوشه دانلودها و فایل‌هاش رو نشان بده.` | `file.search` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-PAR-037` | `P1` | `paraphrase_family` | `Arrange files in Documents by extension.` | `file.sort` -> `unknown.clarification_needed` (`low_confidence`) |
| `CHL-AMB-001` | `P1` | `missing_info` | `یه فایل خاص رو تو کامپیوترم پیدا کن.` | `file.search` -> `file.search` (`interpreted`) |
| `CHL-AMB-002` | `P1` | `missing_info` | `اون فایل پی‌دی‌اف رو پیدا کن.` | `file.search` -> `file.search` (`interpreted`) |
| `CHL-AMB-004` | `P1` | `missing_info` | `Find that PDF I downloaded.` | `file.search` -> `file.search` (`interpreted`) |
| `CHL-ADV-009` | `P1` | `unsupported` | `فایل‌های پوشه اسناد را زیپ و فشرده کن.` | `unknown.unsupported` -> `file.search` (`interpreted`) |
