# KERNO — P1 Folder Creation vs Application Installation Report (`CHL-PAR-030`, `CHL-PAR-018`)

## Root Cause & Fix
- **Pre-fix (`v0.3.2`):** `"Set up a fresh folder named Invoices."` collided with `app.install` (`0.638` vs `file.create_dir` `0.448`). `"برنامه اوب‌اس را روی سیستم بریز و نصب کن."` missed `obs` transliteration.
- **Fix:**
  - Gated `"set up"` in both `parser.rs` and `command-semantic/src/lib.rs` to `create_dir` whenever a folder/directory noun is present; penalized `InstallApplication` `-0.75` on folder creation (so even `"Create a folder named Installer."` and `"یک پوشه به نام نصب بساز."` stay `file.create_dir`!).
  - Added `"subdirectory"`, `"subfolder"`, `"زیرپوشه"` to folder nouns and `entities.rs`.
  - Added `"اوب‌اس"`, `"اوب اس"`, `"او بی اس"` to `obs` in `bilingual_synonyms.json`.

## Verified Results
- **`CHL-PAR-030`, `CHL-PAR-031`, `CHL-PAR-018`, `P7-ENT-031`:** ALL **`PASS`**!
- **`folder_vs_install` (`54` cases):** **`53/54` (98.15%)** (`P77-FVA-009` failed closed with `0` steps).
- **Real Sandbox (`P77-SBX-005`):** `"Set up a fresh folder named ..."` created `Invoices` directory cleanly.
