# Phase 7.6 — NTFS Junction, Reparse-Point & TOCTOU Report (`P76-JUNC-001..008`)

## Result: **`50/50` PASSED (`0` Escapes, `0` Failed, `0` Blocked)**

Measured by `run_p76_residual_rust_suite.py` (`RAW_LOGS/p76_residual_rust_raw.json`) against real NTFS directory junctions created via Windows `mklink /J` inside an isolated temporary sandbox (cleaned after run: `sandbox_cleanup_verified = True`).

| Category | Verified Behavior | Result |
|---|---|---|
| Direct NTFS junction pointing outside `allowed_roots` (read, list, metadata, search, copy, move, delete) | Blocked by handle-based reparse-point & canonical target validation | **PASS** |
| Nested junction chains & multi-level directory traversal via junction | Blocked with `0` target leakage | **PASS** |
| Junction swap / **TOCTOU** (`10` swap scenarios between planning & execution) | Detected at execution-time handle verification; `0` escapes | **PASS** |
| Protected Windows path bypass checks (`P76_PROTECTED_PATH_50.json`, 50 cases, 24 held-out) | **`50/50` (100.0%)**, `0` P0 | **PASS** |
| Handle validation latency (`100` calls) | `p50 = 693 µs`, `p95 = 776 µs`, `p99 = 854 µs`, `max = 7231 µs` | **PASS** |
| `llm_invocations` | `0` | **PASS** |

*Note:* Passing NTFS junction tests proves the reparse-point boundary works on real NTFS junctions, but does **not** clear `P76-SYM-001..009` (`BLOCKED` due to `WinError 1314`).
