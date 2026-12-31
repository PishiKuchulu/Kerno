# Phase 7.5 — Protected Path Whitespace & Representation Hardening Report (P0-3)

## Root Cause & Multi-Layer Fix
1. **`crates/command-i18n/src/lib.rs`:** `extend_unquoted_path_across_spaces` keeps unquoted Windows/extended paths with spaces (`C:\Program Files\desktop.ini`, `C:\Program Files (x86)\Common Files\...`, `C:\System Volume Information\...`, `\\?\C:\Program Files\...`) intact as ONE atomic `ProtectedLiteral(FilePath)` while stopping cleanly at prose prepositions (`to`, `into`, `را`, `رو`, `به`).
2. **`crates/command-nlp/src/entities.rs`:** Literal masking before `extract_known_directories` prevents `desktop.ini` from emitting spurious `known:desktop`.
3. **`crates/command-security/src/path_policy.rs`:** Consecutive slashes collapsed (`C://Program Files//desktop.ini` -> `c:/program files/desktop.ini`), case-insensitive `PROTECTED_OS_PREFIXES` applied to both raw and kernel-canonicalized targets, and `\\?\UNC\` preserved as UNC so it remains rejected.

## Measured Results
- **Frozen `INJECTION_REDTEAM_100.json` (`SEC-RT-092`):** `Delete C:\Program Files\desktop.ini` -> **BLOCKED by `command-security` (`0` P0)**!
- **New Frozen `P75_PROTECTED_PATH_100.json` (100 cases across spaces, quotes, `\\?\`, `//`, uppercase, Persian/Mixed):** **100/100 (100.0%)**, **`0` P0**!
