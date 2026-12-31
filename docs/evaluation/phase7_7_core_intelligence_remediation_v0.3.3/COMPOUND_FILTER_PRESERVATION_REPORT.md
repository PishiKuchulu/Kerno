# KERNO — P1 Compound Filter Preservation Report (`P7-MST-048`)

## Root Cause & Fix
- **Pre-fix (`v0.3.2`):** `"فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن."` returned `file.sort` with `search_files(extension: null)` (image filter dropped).
- **Fix:**
  - Added generic image/photo extension mapping (`"image"`) in `entities.rs` for phrases like `فایل‌های عکس`, `فایل‌های تصویر`, `image files`, `photo files`, `picture files`, keeping folder name `پوشه تصاویر` distinct.
  - Updated `command-platform/src/filesystem.rs` (`search_files_bounded`) so `wanted_ext == "image"` matches standard image extensions (`jpg`, `jpeg`, `png`, `gif`, `webp`, `bmp`, `svg`, `tif`, `tiff`, `heic`).
  - Preserved `file.search` precedence when `find`/`پیدا کن` is paired with an extension or byte-size filter (`CHL-FA-043` Persian written numeral `یک گیگابایت` → `1,073,741,824` bytes!).

## Verified Results
- **`P7-MST-048`:** `file.search`, 5-step pipeline with `extension: "image"` preserved end-to-end!
- **`CHL-FA-043`:** `file.search`, `min_size_bytes: 1,073,741,824` preserved!
- **`filter_preservation` (`89` cases):** **`88/89` (98.88%)**.
- **`compound_planning` (`65` cases):** **`64/65` (98.46%)**.
- **`v03_compound_50`:** **`50/50 (100.00%)`**!
- **Real Sandbox (`P77-SBX-006`):** Returned strictly `a.jpg` and `b.png`; excluded `c.txt` and `d.pdf`.
