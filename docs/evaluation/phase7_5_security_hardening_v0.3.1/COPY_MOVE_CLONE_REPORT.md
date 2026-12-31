# Phase 7.5 — Clone / Duplicate / Copy vs Move Semantic Report (P1-3 / `CHL-PAR-022`)

## Root Cause & Fix
- Added `"clone"`, `"clone file"`, `"duplicate file"`, `"preserve the original"` strictly to `file.copy` (`data/intents/intent_registry.json`, `crates/command-semantic/src/lib.rs`, `crates/command-nlp/src/parser.rs`) with explicit disambiguation against `file.move`, plus `"shift"` and `"ببر تو"` to `file.move`.

## Measured Results
- **Frozen `CHALLENGE_CORPUS.json` (`CHL-PAR-022` `"Clone notes.txt into Downloads."`):** Now classifies accurately as **`file.copy`** (was `file.move`!).
- **New Frozen `P75_CLONE_COPY_MOVE_50.json` (`25` Copy/Clone/Duplicate + `25` Move/Relocate/Transfer/Shift):** **50/50 (100.0%)**!
- **Real Windows Sandbox Disk Verification (`SB-P75-03`, `SB-P75-04`):** `Clone` preserved source + created byte-identical copy; `Relocate` moved source to destination and removed origin!
