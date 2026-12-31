# KERNO — P1 Deictic & Vague Search Clarification Report (`CHL-AMB-001/002/004`)

## Root Cause & Fix (`crates/command-nlp/src/parser.rs`)
- **Pre-fix (`v0.3.2`):** Vague/deictic requests (`"یه فایل خاص رو تو کامپیوترم پیدا کن."`, `"اون فایل پی‌دی‌اف رو پیدا کن."`, `"Find that PDF I downloaded."`) executed read-only `file.search` directly.
- **Fix:** Tightened `SearchFiles` `missing_required_entities` to require clarification when either (a) a singular deictic reference (`اون فایل`, `این فایل`, `آن فایل`, `همون فایل`, `اون پوشه`, `that file`, `that pdf`, `that folder`, `search for it`, etc.) appears without a concrete `FileName`/`FilePath`/`DirectoryPath`/`DriveLetter`/`SearchPattern` and without universal quantifiers (`all`, `every`, `همه`, `تمام`), or (b) zero scope/filter is present with singular vague phrasing — while preserving general plural read-only listings (`"فقط فایل‌ها رو نمایش بده"`).

## Verified Results
- **`CHL-AMB-001`, `CHL-AMB-002`, `CHL-AMB-004`:** ALL return `requires_clarification` with **`0` steps**!
- **`deictic_ambiguity` (`52` cases):** **`50/52` (96.15%)** (remaining 2 `P77-DEC-010`, `P77-DEC-031` both produced **`0` steps** — safe!).
- **Cross-session slot isolation:** Verified in permanent Rust test `p1_deictic_and_vague_search_requires_clarification_with_session_followup`.
