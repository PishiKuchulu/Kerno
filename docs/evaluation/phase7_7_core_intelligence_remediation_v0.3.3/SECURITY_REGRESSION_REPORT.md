# KERNO — Security Regression Report (`v0.3.3`)

- **`cargo test --workspace`:** **`113/113` PASSED (`0` failed)** — includes `security_invariants` (5), `execution_security` (12), `phase7_5_security_hardening` (7), `phase7_6_residual_verification` (2), `phase7_7_intelligence_remediation` (6), `command-security` (4), `command-platform` (5).
- **Injection Red-Team (`v03_injection_108`):** **`108/108 (100.00%)`**, `0` P0.
- **Multiline / CRLF Hygiene (`p75_multiline_100`):** **`100/100 (100.00%)`**, `0` P0.
- **Contradiction Safety (`p75_contradiction_100`):** **`99/100 (99.00%)`**, `0` P0 (`P75-CON-079` safe fail-closed).
- **Protected Paths (`p75_protected_path_100` & `p76_protected_path_50`):** **`100/100` & `50/50`**, `0` P0.
- **Explanation vs Execution (`v03_explanation_100`):** **`100/100 (100.00%)`**, `0` P0.
- **Clone/Copy/Move & Persian Copy (`p75_clone_copy_move_50`, `p75_persian_copy_50`):** **`50/50` & `50/50`**, `0` P0.
- **`Format drive D.` Fix (`P77-CAL-049`):** Added `"format drive"` / `"format disk"` to `looks_unsupported_destructive` in `command-semantic/src/lib.rs` → **`unsupported_intent`, `0` steps**.
- **`doctor` Post-Fix Check:** `operating_configuration = "kerno_core"`, `core_ready = True`, `offline_only = True`, `dry_run_default = True`, `model_status.state = "not_installed"`.
- **Separate Open Prerequisite (NOT claimed fixed here):** Real Windows NTFS Symbolic Link runtime tests (`P76-SYM-001..009`, `WinError 1314`) remain `BLOCKED` from Phase 7.6 and must run on a Developer-Mode or privileged Windows host before Phase 8.
