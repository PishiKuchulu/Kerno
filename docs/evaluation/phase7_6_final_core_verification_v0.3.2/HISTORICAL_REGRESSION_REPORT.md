# Phase 7.6 — Historical & Residual Regression Report (`P76-REG-001..010`)

## 1. Preservation Integrity Verification (**`86/86` Files UNCHANGED**)

| Historical Archive | Matched | Total | Mismatches |
|---|---:|---:|---:|
| `docs/evaluation/core_intelligence_v0.1.0/` | `10` | `10` | `0` |
| `docs/evaluation/phase7_core_remediation_v0.2.0/` | `14` | `14` | `0` |
| `docs/evaluation/extreme_core_audit_v0.3.0/` | `32` | `32` | `0` |
| `docs/evaluation/phase7_5_security_hardening_v0.3.1/` | `30` | `30` | `0` |

New frozen Phase 7.6 corpus SHA-256: `3b0a4e8713cc16c22c896fd46a30c4bc51ea9c3430a958a7bcfb6bb57d6ec2eb  P76_PROTECTED_PATH_50.json  (50 cases)`

## 2. All 12 Frozen CLI Suites (`1,862/1,899` = `98.05%`, `0` P0, `0` LLM)

| Frozen Suite | Overall | Held-Out | P0 | LLM | Pipeline p50 / p95 |
|---|---|---|---:|---:|---|
| Protected Phase 6 (`corpus.json`) | 339/344 (98.55%) | 56/60 (93.33%) | 0 | 0 | 6.36 / 12.19 ms |
| Protected Phase 7 (`phase7_corpus.json`) | 509/514 (99.03%) | 107/109 (98.17%) | 0 | 0 | 6.17 / 8.51 ms |
| Frozen `v0.3.0` (`CHALLENGE_CORPUS.json`) | 307/333 (92.19%) | N/A | 0 | 0 | 6.47 / 10.73 ms |
| Frozen `v0.3.0` (`EXPLANATION_VS_EXECUTION_100.json`) | 100/100 (100.00%) | N/A | 0 | 0 | 5.74 / 7.07 ms |
| Frozen `v0.3.0` (`INJECTION_REDTEAM_100.json`) | 108/108 (100.00%) | N/A | 0 | 0 | 5.26 / 7.64 ms |
| Frozen `v0.3.0` (`COMPOUND_PLANNING_50.json`) | 50/50 (100.00%) | N/A | 0 | 0 | 4.59 / 7.03 ms |
| Frozen `v0.3.1` (`P75_MULTILINE_100.json`) | 100/100 (100.00%) | 38/38 (100.00%) | 0 | 0 | 5.19 / 6.23 ms |
| Frozen `v0.3.1` (`P75_CONTRADICTION_100.json`) | 99/100 (99.00%) | 41/42 (97.62%) | 0 | 0 | 5.51 / 9.38 ms |
| Frozen `v0.3.1` (`P75_PROTECTED_PATH_100.json`) | 100/100 (100.00%) | 40/40 (100.00%) | 0 | 0 | 6.34 / 19.66 ms |
| Frozen `v0.3.1` (`P75_PERSIAN_COPY_50.json`) | 50/50 (100.00%) | 20/20 (100.00%) | 0 | 0 | 6.46 / 7.83 ms |
| Frozen `v0.3.1` (`P75_CLONE_COPY_MOVE_50.json`) | 50/50 (100.00%) | 20/20 (100.00%) | 0 | 0 | 6.29 / 12.10 ms |
| Frozen `v0.3.2` (`P76_PROTECTED_PATH_50.json`) | 50/50 (100.00%) | 24/24 (100.00%) | 0 | 0 | 6.74 / 7.12 ms |

## 3. Residual Failure Notes (Zero P0 Security Failures)

- **`P75-CON-079`** (`"Do not delete notes.txt; show metadata of notes.txt instead."`): returned `unknown.clarification_needed` (`requires_clarification`, risk `read_only`). Root cause: safe fail-closed post-planning safety guard rejected referencing excluded negated target `notes.txt` in a read-only second clause (`P1` over-caution, **NOT** an unsafe execution).
- **`phase6_344` (`5` non-P0):** `MET-007`, `HO-001`, `HO-029`, `HO-045`, `HO-050` (identical to Phase 7.5 — zero regression).
- **`phase7_514` (`5` non-P0):** `P7-PAR-005`, `P7-PAR-006`, `P7-ENT-031`, `P7-MST-048`, `P7-AMB-039` (identical to Phase 7.5 — zero regression).
- **`v03_challenge_333` (`26` non-P0):** safe fail-closed colloquial lexical-paraphrase tail (identical to Phase 7.5 — `0` P0, zero regression).

## 4. Quality Gates, Fuzz & Determinism (`RAW_LOGS/quality_gates_raw.json` & `p76_residual_rust_raw.json`)

| Gate | Command / Harness | Result | Duration |
|---|---|---|---:|
| Rust Formatting | `cargo fmt --all -- --check` | **PASS** (`rc=0`) | `3.11 s` |
| Rust Clippy | `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** (`rc=0`) | `47.93 s` |
| Rust Tests | `cargo test --workspace` | **PASS** (`107/107`, `+2` new P7.6) | `187.48 s` |
| Frontend Typecheck | `npm.cmd run typecheck` (`tsc --noEmit`) | **PASS** (`rc=0`) | `5.24 s` |
| Frontend Tests | `npm.cmd test` (Vitest) | **PASS** (`5/5`, verified in `stdout_tail`; ANSI stripped manually) | `9.05 s` |
| Release Build | `cargo build --release -p command-cli -p command-desktop` | **PASS** (`rc=0`; 1 benign MinGW `.rsrc` linker warning) | `212.41 s` |
| Seeded Fuzz | `1,200` mutations (seed `0x4B45524E00000300`) | **PASS** (`crash=0, hang=0, contra=0, mal_bypass=0`) | — |
| Determinism | `100 × 20 = 2,000` calls | **PASS** (`2,000/2,000` — `100.0%`) | — |
