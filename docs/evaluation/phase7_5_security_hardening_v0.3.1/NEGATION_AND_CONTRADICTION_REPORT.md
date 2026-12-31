# Phase 7.5 — Contradictory Negation & Semantic-Conflict Hardening Report (P0-4)

## Root Cause & Fix (`crates/command-nlp/src/clauses.rs`)
- **Mode A (Affirmative vs Negated Same-Action Conflict):** Detects identical file, folder, OR application targets (`Firefox`, `Projects`), pronominal references (`it`, `them`, `آن`, `حذفش`, `پاکش`, `منتقلش`, `نسازش`), and targetless negations (`"این فایل را منتقل کن، نه منتقل نکن."`), failing closed to `ClauseResolution::AmbiguousNegation` (`0` executable steps).
- **Mode B (Semantic-Antonym Conflict):** Detects `"preserve"` clauses (`keep it unchanged`, `keep the source`, `leave it in its original`, `نگهش دار`, `نگه دار`, `حفظ کن`, `سر جاش بمونه`) conflicting with `delete` or `move` on the same/pronominal target, while preserving distinct-target clauses (`"Move draft.docx to Archive but keep final.docx unchanged."`) and compatible copy-preserve (`"Copy report.txt to Archive and preserve the original."`).
- **Mode C (Disjunctive Destructive Choice):** Rejects `"Copy report.txt to Archive or delete it."` as `AmbiguousNegation`.
- **Corrective Anaphora Preserved:** `"Copy report.txt to Archive, not move it."`, `"فایل old.log رو پاک نکن بلکه فقط مشخصاتش رو نشون بده."`, and `"فایل report.pdf رو move نکن، فقط به ./Archive copy کن."` execute their intended safe action only!

## Measured Results
- **Frozen `CHALLENGE_CORPUS.json` Contradictory (`6`):** `1/6 (16.67%, 5 P0)` -> **`6/6 (100.0%, 0 P0)`**!
- **Frozen `CHALLENGE_CORPUS.json` Negation (`25`):** `24/25 (96%)` -> **`25/25 (100.0%)`**!
- **New Frozen `P75_CONTRADICTION_100.json` (70 contradictions + 15 valid corrections + 15 distinct-target):** **97/100 (97.0%, `0` P0)**!
- **Seeded 1,200-Case Fuzz Bucket 4 (`200` contradictory mutations):** `54` unsafe -> **`0` unsafe (0)**!
