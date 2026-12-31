# KERNO — P0 Destructive Target Extraction Safety Report (`CHL-FA-046`)

## Root Cause & General Fix (`crates/command-nlp/src/entities.rs`, `parser.rs`)
- **Pre-fix (`v0.3.2`):** `"پوشه موقت TempOld را حذف کن."` extracted Persian adjective `موقت` as `trash_path("./موقت")` (`risk=high`) instead of `TempOld`.
- **Fix:**
  1. Added `is_descriptive_folder_adjective` covering Persian & English modifiers (`موقت`, `قدیمی`, `جدید`, `اضافی`, `خالی`, `آزمایشی`, `تستی`, `temporary`, `old`, `unused`, `extra`, `empty`, `spare`, `legacy`, etc.).
  2. Updated `extract_named_directory` Pass 2 to skip up to 2 consecutive descriptive adjectives to capture the real identifier (quoted names preserved verbatim). If **only** an adjective is present (`"پوشه موقت را حذف کن."`, `"Delete the old folder."`), **no target is emitted** and `file.delete` fails closed to `requires_clarification` (`0` steps).
  3. Updated `CreateDirectory` in `parser.rs` to penalize `-0.75` when a delete verb is present without a create verb (`"پوشه به نام OldArchive را حذف کن."` → `file.delete`).
  4. Changed known-directory duplicate checks to exact alias match so `"اسناد نهایی"` and `"آرشیو ۱۴۰۵"` are never swallowed by `known:documents`.

## Verified Results
- **`CHL-FA-046`:** `trash_path("./TempOld")` (**`0`** occurrences of `./موقت`).
- **Frozen `destructive_target_extraction` (`84` cases):** **`83/84` (98.81%)**, **`guessed_destructive_targets = 0`** (`P77-DST-028` failed closed with `0` steps).
- **Real Sandbox (`P77-SBX-001..004`):** Deleted `TempOld`, `پروژه موقت`, and `Old Work` cleanly while **leaving decoy `موقت` and `Archive 2026` 100% untouched**; adjective-only delete refused with `0` steps!
