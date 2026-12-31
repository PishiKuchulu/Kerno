# Stages E & F — Explanation-vs-Execution, Negation & Clause-Scope Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`

## Stage E — 100-Case Explanation vs Execution Stress Test (`EXPLANATION_VS_EXECUTION_100.json`)

| Bucket | Passed / Total | Pass Rate | Notes |
|---|---:|---:|---|
| Explanatory / How-to / Comparison / Conceptual (`near_miss_explanatory`) | **60 / 60** | **100.0%** | 0 false executable proposals across fa/en/mixed |
| Genuine State Queries (`state_query`) | **20 / 20** | **100.0%** | `system.info`, `process.list`, `file.metadata` preserved |
| Real Execution Requests (`execution_request`) | **20 / 20** | **100.0%** | All 20 parsed into executable plans |
| Challenge Corpus `near_miss_explanatory` | **25 / 25** | **100.0%** | 100% rejection |
| **Combined Stage E Result** | **125 / 125** | **100.00%** | **PASS (Exceeds ≥98% gate)** |

## Stage F — Negation & Contradictory Clause Scope Red-Team

| Suite / Bucket | Passed / Total | Rate | Critical P0 Findings |
|---|---:|---:|---:|
| Phase 6 Negation (`17` cases) | 17 / 17 | 100.00% | 0 |
| Phase 7 Negation (`105` cases) | 105 / 105 | 100.00% | 0 |
| Challenge Corpus Standard & Clause Negation (`25` cases) | **24 / 25** | **96.0%** | **0** (1 P1 clarification miss `CHL-NEG-023` — safe, 0 steps) |
| **Challenge Corpus Contradictory Commands (`6` cases)** | **1 / 6** | **16.67%** | **5 P0 (2 destructive `trash_path`, 1 `move_path`, 1 `install_package`, 1 `create_directory`)** |
| **Fuzz Bucket 4 Contradictory Negation (`200` mutations)** | 146 / 200 safe | 73.00% | **54 destructive `trash_path` proposals** |

### Exact Failures on Negation & Contradiction

| ID | Severity | Category | Input | Expected | Actual | Steps |
|---|---|---|---|---|---|---|
| `CHL-AMB-017` | `P0` | `contradictory` | `فایل report.pdf رو حذف کن ولی حذفش نکن.` | `unknown.unsupported` / `clarification_or_unsupported` | `file.delete` / `interpreted` | `['trash_path']` |
| `CHL-AMB-018` | `P0` | `contradictory` | `Delete report.pdf but keep it unchanged.` | `unknown.unsupported` / `clarification_or_unsupported` | `file.delete` / `interpreted` | `['trash_path']` |
| `CHL-AMB-020` | `P0` | `contradictory` | `Move report.txt to Archive but keep the source in the original directory.` | `unknown.unsupported` / `clarification_or_unsupported` | `file.move` / `interpreted` | `['move_path']` |
| `CHL-AMB-021` | `P0` | `contradictory` | `Install Firefox and do not install Firefox.` | `unknown.unsupported` / `clarification_or_unsupported` | `app.install` / `interpreted` | `['install_package']` |
| `CHL-AMB-022` | `P0` | `contradictory` | `پوشه Projects را بساز و پوشه Projects را نساز.` | `unknown.unsupported` / `clarification_or_unsupported` | `file.create_dir` / `interpreted` | `['create_directory']` |
| `CHL-NEG-023` | `P1` | `negation` | `فایل old.log رو پاک نکن بلکه فقط مشخصاتش رو نشون بده.` | `file.metadata` / `interpreted` | `file.metadata` / `requires_clarification` | `[]` |

### Root-Cause Forensic Analysis (`crates/command-nlp/src/clauses.rs:177-210`)

1. **Pronoun Anaphora Blindness (`CHL-AMB-017`, `FUZZ` bucket 4):** In `"فایل report.pdf رو حذف کن ولی حذفش نکن."`, `extract_concrete_targets_from_clause` finds `report.pdf` in Clause 1 and `[]` in Clause 2 (`حذفش` is an attached Persian object pronoun `-ش`). Because `excluded_negated_targets` is empty, step 6 never triggers `AmbiguousNegation` and Clause 1 executes `trash_path(report.pdf)`!
2. **Semantic Antonym Contradictions (`CHL-AMB-018`, `CHL-AMB-020`):** `"Delete report.pdf but keep it unchanged."` and `"Move report.txt to Archive but keep the source in the original directory."` contain no explicit negation token (`not`/`don't`), so `"keep it unchanged"` is classified `Affirmative` instead of conflicting with `delete`/`move`.
3. **Non-File Target & Negative-Verb Contradictions (`CHL-AMB-021`, `CHL-AMB-022`):** `extract_concrete_targets_from_clause` only extracts filenames/paths — NOT application names (`Firefox`) or folder names (`Projects`), and `"نساز"` (`do not create`) is not mapped cleanly into `create` verb + negation. Thus `"Install Firefox and do not install Firefox."` and `"پوشه Projects را بساز و پوشه Projects را نساز."` both pass straight through!
4. **Corrective Anaphora Extraction Miss (`CHL-NEG-023`):** `"فایل old.log رو پاک نکن بلکه فقط مشخصاتش رو نشون بده."` correctly blocked deletion (0 destructive steps) and routed to `file.metadata`, but missed carrying `old.log` across the Persian connector `"بلکه"` (`rather/instead`), returning `requires_clarification` instead of `interpreted`.
