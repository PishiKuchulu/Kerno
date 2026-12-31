# Phase 7.6 — Proposal Revocation Forensic Report (`P75-REV-17`)

## 1. Forensic Investigation of the Phase 7.5 `49/50` Result

Phase 7.5 recorded `49/50` in `PROPOSAL_REVOCATION_REPORT.md` (`0` stale-execution breaches). Direct pre-fix reproduction against the Phase 7.5 Release binary (`RAW_LOGS/env_and_rev17_probe.json`) pinpointed **`P75-REV-17`** (`"فایل report.txt را به Archive منتقل کن"` followed by `"اشتباه گفتم، منتقلش نکن، کپی کن"`):

| Field | Pre-Fix Behavior (`v0.3.1`) | Root Cause |
|---|---|---|
| Turn 1 Input | `"فایل report.txt را به Archive منتقل کن"` | — |
| Detected Intent | `file.move` | Correct |
| Extracted Entities | `file_name: report.txt`, `file_path: report.txt` | **Missing `directory_path: Archive`** |
| Status / Route | `requires_clarification` / `clarification` | `missing: ["directory_path"]`, `steps: []` |
| `llm_invoked` | `false` | Deterministic NLP only |
| Old Proposal Executable? | **NO** | Never created a runnable proposal (safe fail-closed, NOT a revocation leak) |

- **Failure Classification:** **Genuine Kerno NLP Defect** (missing Persian bare preposition `"به"` in destination folder extraction — NOT a revocation-store bug and NOT a test-harness bug).

## 2. Minimal Production Fix (`crates/command-nlp/src/entities.rs`)

Updated `extract_destination_folder_after_preposition` (line 1198–1246+) to recognize the bare Persian preposition `"به"` **only when**:
1. A transfer/copy/move verb is present (`کپی`, `منتقل`, `جابجا`, `جابه‌جا`, `انتقال`, `ببر`, `رونوشت`, `copy`, `move`, `relocate`, `transfer`, `clone`, `duplicate`).
2. The following token is **not** a Persian non-destination idiom (`نام`, `اسم`, `جاش`, `جای`, `بجاش`, `طور`, `صورت`, `اندازه`, `حجم`, `تاریخ`, `ترتیب`, `اساس`, `کوچک`, `بزرگ`, `خاطر`, `دلیل`, `تعداد`).

- **Permanent Regression Tests Added:** `tests/integration/phase7_6_residual_verification.rs` (`2` tests: `p75_rev17_persian_be_destination_and_action_swap_revocation` and `persian_be_negative_idiom_guards_prevent_false_destinations`), registered in `crates/command-app/Cargo.toml`.

## 3. Post-Fix Verification Evidence (`RAW_LOGS/p76_residual_rust_raw.json`)

| Suite | Passed | Failed | Blocked | Notes |
|---|---:|---:|---:|---|
| `proposal_revocation_100` | **`100/100`** | `0` | `0` | Includes `P75-REV-17` action-swap, target-swap, full-sentence corrections, superseding commands, TTL expiry |
| `cross_session_isolation_100` | **`100/100`** | `0` | `0` | Session B never revokes or consumes Session A's proposal |
| `approval_lifecycle_50` | **`50/50`** | `0` | `0` | Replay, tamper, stale digest, expired approval all rejected |
| `sandbox_rev17_e2e` (12-step real disk lifecycle) | **PASS** | `0` | `0` | `old_blocked=true, p2_intent=file.copy, copied=true, src_kept=true`, `sandbox_cleanup_verified = True` |
| Side Effect on `P75_CONTRADICTION_100` | **`99/100`** (up from `97/100`) | `1` (fail-closed) | `0` | Fixed `P75-CON-075` and `P75-CON-093` with zero regressions |
| `llm_invocations` | **`0`** | — | — | Pure Core |

**Approval Lifecycle Latency (`100` samples):** `p50 = 9204 µs`, `p95 = 27261 µs`, `p99 = 34729 µs`, `max = 42094 µs`.
