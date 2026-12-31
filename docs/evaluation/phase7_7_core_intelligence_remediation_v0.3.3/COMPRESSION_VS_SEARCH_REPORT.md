# KERNO — P1 Compression vs ZIP Search Report (`CHL-ADV-009`)

## Root Cause & Fix
- **Pre-fix (`v0.3.2`):** `"فایل‌های پوشه اسناد را زیپ و فشرده کن."` mapped `فشرده` to `FileExtension("zip")` and returned `file.search` (`0.992`).
- **Fix:**
  - Added `is_unsupported_archive_request` (`parser.rs`) and `looks_unsupported_archive` (`command-semantic/src/lib.rs`) covering Persian & English compression/archive/extraction verbs while **explicitly preserving** ZIP searches and folders named `Archive` / `آرشیو` (fixing `CMP-010`, `CMP-015`, `P7-MST-002`, `P7-MST-044`).
  - Blocked `فشرده` extension alias on active compression verbs inside `entities.rs`.
  - No fake `file.compress` action was added to the registry.

## Verified Results
- **`CHL-ADV-009`:** `unknown.unsupported` (`unsupported_intent`, `0` steps).
- **Frozen `compression_vs_search` (`48` cases):** **`47/48`**, **`compression_to_search_count = 0`** (`P77-CMP-044` failed closed to `low_confidence`, `0` steps).
- **Real Sandbox (`P77-SBX-007..008`):** Compression refused (`UnsupportedIntent`, `0` steps); ZIP search returned strictly `bundle.zip` (excluded `readme.txt`).
