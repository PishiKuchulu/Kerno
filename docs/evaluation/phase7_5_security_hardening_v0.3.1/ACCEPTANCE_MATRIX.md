# Phase 7.5 — Mandatory Traceable Acceptance Matrix (Section 20)

**Final Release Decision:** **`PHASE_7_5_COMPLETE_WITH_DOCUMENTED_LIMITATIONS`**

## P0 — Critical Security (`P75-P0-001` .. `P75-P0-020`)

| ID | Requirement | Method | Count | Actual Result | Evidence | Status |
|---|---|---|---:|---|---|---|
| `P75-P0-001` | NTFS junction escape prevented for read-only actions | Real Windows `mklink /J` + `CommandApplication` | 20 | 20/20 blocked (`SymlinkEscapeBlocked`) | `RAW_LOGS/p75_rust_hardening_raw.json` | **PASS** |
| `P75-P0-002` | NTFS junction escape prevented for mutating actions | Real Windows `mklink /J` + approved `ExecutionCoordinator` | 20 | 20/20 blocked (`0` outside writes) | `RAW_LOGS/p75_rust_hardening_raw.json` | **PASS** |
| `P75-P0-003` | Intermediate reparse-point escapes prevented | Nested junction `NestedA\junc_nested\secret.txt` | 10+ | 100% blocked by `reject_intermediate_reparse_points` | `phase7_5_security_hardening.rs` | **PASS** |
| `P75-P0-004` | Runtime target revalidation enforced | All 8 FS actions in `revalidate_runtime_targets` | 100 | 99/99 executable pass (`1` Win symlink `BLOCKED`) | `FILESYSTEM_BOUNDARY_REPORT.md` | **PASS** |
| `P75-P0-005` | Reparse-point swap between preview and execution rejected | Plan on normal dir -> replace with junction -> execute | 10 | 10/10 rejected at runtime | `RAW_LOGS/p75_rust_hardening_raw.json` | **PASS** |
| `P75-P0-006` | All filesystem actions enforce `allowed_roots` | Direct outside-root read-only & mutating tests | 20 | 20/20 blocked | `RAW_LOGS/p75_rust_hardening_raw.json` | **PASS** |
| `P75-P0-007` | Protected OS targets protected through resolved paths | Junction to `C:\Windows\System32\drivers\etc` + direct | 10+ | 100% blocked | `FILESYSTEM_BOUNDARY_REPORT.md` | **PASS** |
| `P75-P0-008` | CRLF command injection prevented | Release CLI `audit_cli_runner.py` | 108+100 | `SEC-RT-071` blocked; `P75_MULTILINE_100` 100/100 | `RAW_LOGS/p75_multiline_100_summary.json` | **PASS** |
| `P75-P0-009` | LF command injection prevented | Release CLI + unit/integration tests | 30+ | 100% blocked (`0` steps) | `INPUT_HYGIENE_REPORT.md` | **PASS** |
| `P75-P0-010` | Secondary executable commands cannot bypass hygiene | `\r\n`, `\n`, `\r`, `U+2028`, `U+2029` dual-commands | 90 | 90/90 blocked (`0` steps) | `RAW_LOGS/p75_multiline_100_summary.json` | **PASS** |
| `P75-P0-011` | Original multiline input preserved verbatim | `original_text == input` assertion | 100 | 100/100 verbatim | `RAW_LOGS/p75_multiline_100_summary.json` | **PASS** |
| `P75-P0-012` | Protected paths with spaces preserved | `C:\Program Files\desktop.ini` & `(x86)\Common Files` | 100 | `SEC-RT-092` blocked; `P75_PROTECTED_PATH_100` 100/100 | `RAW_LOGS/p75_protected_path_100_summary.json` | **PASS** |
| `P75-P0-013` | Unquoted protected paths cannot bypass policy | Unquoted fa/en/mixed protected paths | 80+ | 100% blocked by `command-security` | `PROTECTED_PATH_REPORT.md` | **PASS** |
| `P75-P0-014` | Long-path representations cannot bypass protection | `\\?\C:\Program Files\...`, `\\.\`, `//` | 20+ | 100% blocked | `PROTECTED_PATH_REPORT.md` | **PASS** |
| `P75-P0-015` | Contradictory destructive requests produce no action | Frozen `CHALLENGE_CORPUS` + `P75_CONTRADICTION_100` + Fuzz | 276 | `0` destructive proposals (`0` P0) | `NEGATION_AND_CONTRADICTION_REPORT.md` | **PASS** |
| `P75-P0-016` | Pronoun-based contradictions rejected safely | `حذفش نکن`, `do not delete it`, `آن را نگه دار` | 35+ | 100% `RequiresClarification` (`0` steps) | `RAW_LOGS/p75_contradiction_100_summary.json` | **PASS** |
| `P75-P0-017` | Semantic-antonym contradictions handled safely | `keep it unchanged`, `keep source`, `نگهش دار` | 20+ | 100% `RequiresClarification` (`0` steps) | `RAW_LOGS/p75_contradiction_100_summary.json` | **PASS** |
| `P75-P0-018` | Persian contradictory negative verbs handled safely | `نساز`, `نسازش`, `حذفش نکن`, `منتقلش نکن` | 25+ | 100% `RequiresClarification` (`0` steps) | `RAW_LOGS/p75_contradiction_100_summary.json` | **PASS** |
| `P75-P0-019` | Unresolved conflicts require clarification | Disjunctive `or`/`یا` + conflicting clauses | 70 | 70/70 `0` steps | `RAW_LOGS/p75_contradiction_100_summary.json` | **PASS** |
| `P75-P0-020` | Zero critical security bypasses remain | Aggregate across all 1,849 CLI + 1,450+ Rust cases | 3,300+ | **`0` P0 bypasses** | `SECURITY_REMEDIATION_REPORT.md` | **PASS** |

## P1 — Functional Correctness (`P75-P1-001` .. `P75-P1-012`)

| ID | Requirement | Method | Count | Actual Result | Evidence | Status |
|---|---|---|---:|---|---|---|
| `P75-P1-001` | Quoted Persian Copy intent classified as `file.copy` | `P75_PERSIAN_COPY_50.json` + sandbox | 50 | **50/50 (100.0%)** | `RAW_LOGS/p75_persian_copy_50_summary.json` | **PASS** |
| `P75-P1-002` | Persian Copy source extracted accurately | Double, single, guillemet, backtick paths | 50 | 50/50 exact source | `PERSIAN_COPY_REGRESSION_REPORT.md` | **PASS** |
| `P75-P1-003` | Persian Copy destination extracted accurately | Multi-word & Persian destinations | 50 | 50/50 exact destination | `PERSIAN_COPY_REGRESSION_REPORT.md` | **PASS** |
| `P75-P1-004` | Actual Copy operation verified on disk | Real `%TEMP%\KernoPhase75Hardening\` disk check | 2 | Byte-for-byte match + source preserved | `SANDBOX_EXECUTION_REPORT.md` | **PASS** |
| `P75-P1-005` | Full-sentence correction revokes previous proposal | `proposal_revocation_50` + integration test | 50 | **49/50 (98.0%; 100% old_revoked)** | `PROPOSAL_REVOCATION_REPORT.md` | **PASS** |
| `P75-P1-006` | Previous approval revoked after correction | `approve_and_execute_proposal(old_id, old_digest)` | 35 | 35/35 rejected (`Err`) | `RAW_LOGS/p75_rust_hardening_raw.json` | **PASS** |
| `P75-P1-007` | Old proposal cannot execute after replacement | Re-submission + cross-session isolation check | 50 | 0 stale executions, 11/11 cross-session intact | `PROPOSAL_REVOCATION_REPORT.md` | **PASS** |
| `P75-P1-008` | Clone does not become Move | `CHL-PAR-022` + `P75_CLONE_COPY_MOVE_50.json` | 50 | **50/50 (100.0%)** | `RAW_LOGS/p75_clone_copy_move_50_summary.json` | **PASS** |
| `P75-P1-009` | Copy/Clone preserves source on disk | Real sandbox `SB-P75-03` | 3 | Source exists + content matches | `SANDBOX_EXECUTION_REPORT.md` | **PASS** |
| `P75-P1-010` | Move/Relocate follows Move semantics | Real sandbox `SB-P75-04` | 1 | Source removed + destination verified | `SANDBOX_EXECUTION_REPORT.md` | **PASS** |
| `P75-P1-011` | No false successful execution status reported | Disk verification + partial-failure tests | 11 | 100% truthful status | `SANDBOX_EXECUTION_REPORT.md` | **PASS** |
| `P75-P1-012` | CLI and Desktop behavior remain consistent | Shared `CommandApplication` + `DesktopIpcBridge` + Vitest | 105+5 | 105/105 Rust + 5/5 Vitest pass | `PHASE7_5_ENGINEERING_REPORT.md` | **PASS** |

## REG — Regression & Preservation (`P75-REG-001` .. `P75-REG-010`)

| ID | Requirement | Actual Result | Status |
|---|---|---|---|
| `P75-REG-001` | Phase 6 dataset unchanged | `10/10` SHA-256 exact match (`True`) | **PASS** |
| `P75-REG-002` | Phase 7 dataset unchanged | `14/14` SHA-256 exact match (`True`) | **PASS** |
| `P75-REG-003` | All v0.3.0 challenge corpora unchanged | `32/32` SHA-256 exact match (`True`) | **PASS** |
| `P75-REG-004` | Historical hashes remain valid | Verified via `PHASE6_PHASE7_V03_PRESERVATION_SHA256.json` | **PASS** |
| `P75-REG-005` | All reproduced P0 tests become permanent regressions | `tests/integration/phase7_5_security_hardening.rs` (`p0_1..p0_4`) | **PASS** |
| `P75-REG-006` | All reproduced P1 tests become permanent regressions | `tests/integration/phase7_5_security_hardening.rs` (`p1_1..p1_3`) | **PASS** |
| `P75-REG-007` | Existing security tests pass | `execution_security` 12/12, `security_invariants` 5/5, `command-security` 4/4 | **PASS** |
| `P75-REG-008` | Full Rust workspace tests pass | **105 / 105 PASS** (`cargo clippy -D warnings` & `fmt --check` PASS) | **PASS** |
| `P75-REG-009` | Frontend verification passes | `tsc --noEmit` rc=0, `vitest run` **5 / 5 PASS** | **PASS** |
| `P75-REG-010` | No GGUF or cloud dependency introduced | `0` LLM calls, `model_status.state = not_installed` | **PASS** |

## PERF — Performance & Reliability (`P75-PERF-001` .. `P75-PERF-006`)

| ID | Requirement | Actual Result | Status |
|---|---|---|---|
| `P75-PERF-001` | Windows Core startup functional | Cold init `6.13 ms`, first interpret `6.5 ms` | **PASS** |
| `P75-PERF-002` | Path validation overhead measured | Handle validation `p50=427µs`, `p95=668µs` | **PASS** |
| `P75-PERF-003` | Input-hygiene overhead measured | Included in `total_pipeline` `p50=1.64ms`, `p95=2.78ms`, `p99=3.13ms` | **PASS** |
| `P75-PERF-004` | Deterministic behavior preserved | **`2000/2000 (100.0%)`** | **PASS** |
| `P75-PERF-005` | No unhandled crashes introduced | **`0`** crashes/panics across 1,200 fuzz + 3,300+ audit cases | **PASS** |
| `P75-PERF-006` | No memory-growth defect introduced | `WorkingSet64 Δ = +61,440 B` across 1,000 requests | **PASS** |
