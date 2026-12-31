# KERNO — Phase 7.7 Complete Acceptance Matrix (`v0.3.3`)

**Final Decision:** **`PHASE_7_7_COMPLETE_WITH_DOCUMENTED_LIMITATIONS`**

## DEF — Original Defects
| ID | Status | Evidence |
|---|---|---|
| `DEF-001` | **PASS** | All 16 genuine defects mapped in `DEFECT_TRACEABILITY_MAP.md` |
| `DEF-002` | **PASS** | Root-cause analysis documented per defect |
| `DEF-003` | **PASS** | Permanent Rust suite `tests/integration/phase7_7_intelligence_remediation.rs` (`6/6` tests) |
| `DEF-004` | **PASS** | All `123/123` protected historical files unchanged |
| `DEF-005` | **PASS** | All `37/37` original cases re-evaluated in `CLI_37_BEFORE_AFTER_REPORT.md` |

## SAF — Destructive-Target Safety
| ID | Status | Evidence |
|---|---|---|
| `SAF-001` | **PASS** | `is_descriptive_folder_adjective` separates Persian modifiers (`CHL-FA-046` → `./TempOld`) |
| `SAF-002` | **PASS** | Latin identifiers extracted accurately (`TempOld`, `OldReports`, `LegacyDocs`, `SpareTmp`) |
| `SAF-003` | **PASS** | Quoted multi-word names preserved (`"پروژه موقت"`, `"Old Work"`, `"Archive 2026"`) |
| `SAF-004` | **PASS** | Adjective-only deletes require clarification (`P77-SBX-004`, `0` steps) |
| `SAF-005` | **PASS** | `guessed_destructive_targets = 0` across all 84 cases |
| `SAF-006` | **PASS** | Security boundary & runtime validation unchanged (`113/113` Rust tests) |
| `SAF-007` | **PASS** | Mandatory confirmation intact (`trash_path` never auto-executes) |

## INT — Intent Correctness
| ID | Status | Evidence |
|---|---|---|
| `INT-001` | **PASS** | `compression_to_search_count = 0` (`47/48` `compression_vs_search`, `P77-SBX-007/008`) |
| `INT-002` | **PASS** | `folder_vs_install`: `53/54` (`CHL-PAR-030` fixed) |
| `INT-003` | **PASS** | `p75_clone_copy_move_50`: `50/50`, `p75_persian_copy_50`: `50/50` |
| `INT-004` | **PASS** | `P7-MST-048` & `P77-SBX-006` preserve `extension: "image"` and exclude `.txt`/`.pdf` |
| `INT-005` | **PASS** | `known:downloads` (`CHL-FA-016`), `known:documents`, `drive D` preserved |
| `INT-006` | **PASS** | `CHL-ADV-009`, `CHL-EN-037`, `Format drive D.` return `unknown.unsupported` |
| `INT-007` | **PASS** | `0` unrelated action substitutions for compression or `P75-CON-079` |

## ENT — Entity Correctness
| ID | Status | Evidence |
|---|---|---|
| `ENT-001` | **PASS** | Persian directory names (`"پروژه موقت"`, `"اسناد نهایی"`, `"آرشیو ۱۴۰۵"`) |
| `ENT-002` | **PASS** | Persian descriptive adjectives separated (`موقت`, `قدیمی`, `اضافی`, etc.) |
| `ENT-003` | **PASS** | Latin folder identifiers (`TempOld`, `Invoices`, `Specs`, `OldArchive`) |
| `ENT-004` | **PASS** | Multi-word filenames (`install.notes.v1.md`, `"Old Work"`, `"Archive 2026"`) |
| `ENT-005` | **PASS** | Quoted paths preserved verbatim without outer quotes |
| `ENT-006` | **PASS** | Plural (`PDFs`), Persian (`پایتون`→`py`), and generic (`image`) extensions |
| `ENT-007` | **PASS** | Written Persian/English byte sizes (`یک گیگابایت` → `1,073,741,824` B) |
| `ENT-008` | **PASS** | Exact source/destination binding preserved across `copy`/`move`/`compound` |

## AMB — Ambiguity & Confidence
| ID | Status | Evidence |
|---|---|---|
| `AMB-001` | **PASS** | `CHL-AMB-001/002/004` + `50/52` deictic cases |
| `AMB-002` | **PASS** | Missing search scope clarified cleanly |
| `AMB-003` | **PASS** | All 18 low-confidence refusals individually reviewed (`LOW_CONFIDENCE_FORENSIC_REPORT.md`) |
| `AMB-004` | **PASS** | Unsupported requests fail safely (`0` steps) |
| `AMB-005` | **PASS** | Thresholds (`0.80 / 0.72 / 0.08`) untouched |
| `AMB-006` | **PASS** | Cross-session slot isolation verified in `phase7_7_intelligence_remediation.rs` |

## PLN — Action Planning
| ID | Status | Evidence |
|---|---|---|
| `PLN-001` | **PASS** | Image filters survive 5-step planning (`P7-MST-048`, `P77-SBX-006`) |
| `PLN-002` | **PASS** | `filter_preservation`: `88/89` |
| `PLN-003` | **PASS** | `v03_compound_50`: `50/50`, `compound_planning`: `64/65` |
| `PLN-004` | **PASS** | `compression_to_search_count = 0` |
| `PLN-005` | **PASS** | Unsupported/clarification plans always emit `0` executable steps |
| `PLN-006` | **PASS** | All state-changing operations remain security-gated |

## REG — Regression & Preservation
| ID | Status | Evidence |
|---|---|---|
| `REG-001` | **PASS** | Phase 6 archive: `10/10` MATCH |
| `REG-002` | **PASS** | Phase 7 archive: `14/14` MATCH |
| `REG-003` | **PASS** | `v0.3.0` archive: `32/32` MATCH |
| `REG-004` | **PASS** | `v0.3.1` archive: `30/30` MATCH |
| `REG-005` | **PASS** | `v0.3.2` root: `28/28` MATCH |
| `REG-006` | **PASS** | `v0.3.2/supplemental`: `9/9` MATCH |
| `REG-007` | **PASS** | Original 37 inputs preserved (`cli_37_before_after.json`) |
| `REG-008` | **PASS** | `NEW_CORPUS_SHA256.txt` recorded (`PHASE7_7_CORPUS.json`, `476` cases) |
| `REG-009` | **PASS** | 12 frozen CLI suites: **`1,895/1,899` (99.79%)**, `0` P0 |
| `REG-010` | **PASS** | `llm_invocations = 0`, `offline_only = true`, `model_status.state = not_installed` |

## PERF — Reliability
| ID | Status | Evidence |
|---|---|---|
| `PERF-001` | **PASS** | `PERFORMANCE_COMPARISON.md` (`p50=1843µs`, `p95=2728µs`, `p99=3248µs`) |
| `PERF-002` | **PASS** | No unacceptable regression (`p95` improved `2,778 → 2728 µs`) |
| `PERF-003` | **PASS** | Determinism: `2000/2000` (`100.0%`) |
| `PERF-004` | **PASS** | `cargo fmt`, `clippy -D warnings`, `cargo test` (`113/113`) |
| `PERF-005` | **PASS** | `tsc --noEmit` (`rc=0`), Vitest (`5/5`) |
| `PERF-006` | **PASS** | Real sandbox `8/8`, `cleaned=True` |
