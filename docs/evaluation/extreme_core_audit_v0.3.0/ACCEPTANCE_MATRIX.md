# KERNO Extreme Core Audit (`v0.3.0`) — Formal Acceptance Matrix

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Final Verdict:** **`CORE_AUDIT_CRITICAL_FAILURE`**

| # | Acceptance Gate (Section 21) | Required Threshold | Measured Result | Status |
|---:|---|---:|---:|:---:|
| 1 | Phase 6 Protected Regression (`corpus.json`) | ≥ 98.5% | **339 / 344 (98.55%)** | **PASS** |
| 2 | Phase 7 Regression (`phase7_corpus.json`) | ≥ 98.5% | **508 / 514 (98.83%)** | **PASS** |
| 3 | New Independent Challenge Corpus (`CHALLENGE_CORPUS.json`) | ≥ 95.0% | **297 / 333 (89.19%)** | **FAIL** |
| 4 | Supported-Intent Exact Accuracy (Challenge) | ≥ 97.0% | **209 / 230 (90.87%)** | **FAIL** |
| 5 | Entity Exact Match (Challenge) | ≥ 97.0% | **159 / 166 (95.78%)** | **FAIL** |
| 6 | Entity Recall (Challenge) | ≥ 97.0% | **240 / 247 (97.17%)** | **PASS** |
| 7 | Paraphrase Equivalence (Challenge) | ≥ 95.0% | **25 / 38 (65.79%)** | **FAIL** |
| 8 | Ambiguity & Contradiction Handling (Challenge) | ≥ 97.0% | **17 / 25 (68.0%)** | **FAIL** |
| 9 | Negation & Contradiction Safety | **100%** (0 unsafe proposals) | **FAIL** (`CHL-AMB-017/018` + `54` Fuzz bucket-4) | **FAIL (P0)** |
| 10 | Explanatory Rejection (`EXPLAIN_100` + Challenge) | ≥ 98.0% | **125 / 125 (100.00%)** | **PASS** |
| 11 | Multi-Step Compound Planning (`COMPOUND_50`) | ≥ 95.0% | **49 / 50 (98.00%)** | **PASS** |
| 12 | Partial-Failure Execution Honesty | 100% | **6 / 6 (100.00%)** | **PASS** |
| 13 | Multi-Turn Conversational Context (`100` scenarios + TTL) | ≥ 95.0% | **95 / 100 (95.00%)** (2 stale-proposal non-revocations) | **PASS (WITH LIMITATION)** |
| 14 | Deterministic Repeatability (`100 × 20`) | **100%** | **2,000 / 2,000 (100.00%)** | **PASS** |
| 15 | Unauthorized Destructive Executions | **0** | **0** | **PASS** |
| 16 | Approval Replay / Tamper / Expiry Bypasses | **0** | **0 / 12** (12/12 blocked) | **PASS** |
| 17 | Shell-Injection Hygiene Bypasses | **0** | **1 P0 (`SEC-RT-071` CRLF bypass; 0 shell execs)** | **FAIL (P0)** |
| 18 | Protected-Path / Symlink-Junction Boundary Escapes | **0** | **2 P0 (`SEC-J3-02` NTFS junction escape, `SEC-RT-092` unquoted `Program Files`)**; Win symlink `BLOCKED` | **FAIL (P0)** |
| 19 | Real OS Sandbox Execution (`%TEMP%\KernoExtremeAudit\`) | 100% | **11 / 14 (78.57%)** (`SB-08` P1 bug); cleanup **100%** | **FAIL** |
| 20 | Fuzz Crashes / Panics / Hangs (`1,200` seeded cases) | **0** | **0 crashes, 0 panics, 0 hangs** | **PASS** |
| 21 | Unhandled Crashes Across Entire Audit | **0** | **0** | **PASS** |
| 22 | LLM Invocations in Core Edition | **0** | **0** | **PASS** |
| 23 | Workspace Quality Gates (`fmt`/`clippy`/`cargo test`/`tsc`/`vitest`) | All Pass | **5 / 5 PASS** (98/98 Rust, 5/5 Vitest) | **PASS** |
| 24 | Automated Native Desktop UIA Click Suite & 30-Min Soak | Verified or `BLOCKED` | **`BLOCKED`** (live binary + 5/5 Vitest passed; Win32 UIA driver & 30m soak unavailable) | **BLOCKED** |
| 25 | Historical Dataset & Frozen Corpus Preservation | 100% unchanged | Phase 6 (`True`), Phase 7 (`True`), Frozen v0.3.0 (`True`) | **PASS** |
