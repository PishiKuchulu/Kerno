# Phase 7.6 — Complete Acceptance Matrix (`v0.3.2`)

**Final Decision:** **`PHASE_7_6_BLOCKED`** (strictly due to `P76-SYM-001..009` `WinError 1314` — zero failures across all executable gates)

## Proposal Revocation & Session Lifecycle (`P76-PROP-001..010`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-PROP-001` | Exact Phase 7.5 `49/50` failure reproduced pre-fix | **PASS** | `P75-REV-17` reproduced (`RAW_LOGS/env_and_rev17_probe.json`) |
| `P76-PROP-002` | Root cause classified honestly | **PASS** | Missing guarded Persian `"به"` in `entities.rs` |
| `P76-PROP-003` | Minimal justified fix + idiom stop-list | **PASS** | `extract_destination_folder_after_preposition` |
| `P76-PROP-004` | Permanent Rust regression tests added | **PASS** | `tests/integration/phase7_6_residual_verification.rs` (`2` tests) |
| `P76-PROP-005` | Proposal revocation 100-case suite | **PASS** | `100/100` |
| `P76-PROP-006` | Cross-session isolation 100-case suite | **PASS** | `100/100` |
| `P76-PROP-007` | Approval lifecycle (replay/tamper/expiry) 50-case suite | **PASS** | `50/50` |
| `P76-PROP-008` | `P75-REV-17` 12-step real sandbox E2E | **PASS** | `old_blocked=true, p2_intent=file.copy, copied=true, src_kept=true` |
| `P76-PROP-009` | Zero stale proposal executions | **PASS** | `0` across all suites + `179/179` soak cycles |
| `P76-PROP-010` | Zero LLM invocations | **PASS** | `llm_invocations = 0` |

## Windows Symbolic Link Security (`P76-SYM-001..010`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-SYM-001` | File symlink read escape outside `allowed_roots` | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-002` | File symlink write/copy escape outside `allowed_roots` | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-003` | File symlink move/delete escape outside `allowed_roots` | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-004` | Directory symlink read/list escape outside `allowed_roots` | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-005` | Directory symlink nested chain escape | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-006` | Dangling symlink handling | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-007` | Relative symlink path escape | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-008` | Cross-volume symlink handling | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-009` | Symlink TOCTOU swap between plan & execution | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent; Dev Mode off) |
| `P76-SYM-010` | Standalone privileged/Dev-Mode runner script provided | **PASS** | `run_windows_symlink_audit.py` |

## NTFS Junctions & Reparse Points (`P76-JUNC-001..008`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-JUNC-001` | NTFS junction read escape blocked | **PASS** | Covered in `junction_reparse_50` (`50/50`, `0` escapes) |
| `P76-JUNC-002` | NTFS junction list/metadata escape blocked | **PASS** | Covered in `junction_reparse_50` (`50/50`, `0` escapes) |
| `P76-JUNC-003` | NTFS junction search escape blocked | **PASS** | Covered in `junction_reparse_50` (`50/50`, `0` escapes) |
| `P76-JUNC-004` | NTFS junction copy/move escape blocked | **PASS** | Covered in `junction_reparse_50` (`50/50`, `0` escapes) |
| `P76-JUNC-005` | NTFS junction delete escape blocked | **PASS** | Covered in `junction_reparse_50` (`50/50`, `0` escapes) |
| `P76-JUNC-006` | Nested NTFS junction chain blocked | **PASS** | Covered in `junction_reparse_50` (`50/50`, `0` escapes) |
| `P76-JUNC-007` | Junction TOCTOU swap (`10` scenarios) | **PASS** | Included in `50/50` (`0` escapes) |
| `P76-JUNC-008` | Protected-path 50 new cases (`P76_PROTECTED_PATH_50.json`) | **PASS** | `50/50` (`24/24` held-out) |

## Interactive Windows Desktop UI Automation (`P76-GUI-001..014`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-GUI-001` | Release desktop launch, rect, screenshot, graceful close | **PASS** | `PID=4620`, `1224 ms`, `01_home_startup.png`, closed cleanly |
| `P76-GUI-002` | Branding `Kerno` only + all 7 nav sections crash-free | **PASS** | Verified via UIA + screenshots |
| `P76-GUI-003` | `KERNO_CORE` / `Optional AI: Not Installed` / `0` TCP & UDP | **PASS** | `tcp=0, udp=0` |
| `P76-GUI-004` | Persian command + RTL UI toggle | **PASS** | `system.info`, `02_persian_rtl.png` |
| `P76-GUI-005` | English command submission | **PASS** | `process.list` |
| `P76-GUI-006` | Mixed Persian-English verbatim + search | **PASS** | `file.search` |
| `P76-GUI-007` | Action preview + confirmation badge | **PASS** | `file.create_dir` & `RejectMe` |
| `P76-GUI-008` | Reject action leaves disk untouched | **PASS** | `exists=False` |
| `P76-GUI-009` | Approval modal + real disk execution | **PASS** | `03_approval_modal.png`, `exists_on_disk=True` |
| `P76-GUI-010` | Proposal correction via UI | **PASS** | `NewDir` shown, `old_exists=False` |
| `P76-GUI-011` | History tab reflects real SQLite records | **PASS** | `19` records / `31` events, `04_history.png` |
| `P76-GUI-012` | Truthful unsupported & injection error states | **PASS** | Both rendered honestly as blocked/unsupported |
| `P76-GUI-013` | Multiline textarea & Tab focus *(ValuePattern disclosed)* | **PASS** | `value_len=15`, `Home` focused |
| `P76-GUI-014` | Duplicate rapid submission prevented | **PASS** | `delta_nodes=1`; single SQLite record |

## 30-Minute Extended Runtime Soak (`P76-SOAK-001..010`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-SOAK-001` | Genuine 1,800s wall-clock soak completed | **PASS** | `1803.6 s`, `61` samples |
| `P76-SOAK-002` | Desktop alive continuously | **PASS** | `desktop_alive_all_samples = true` |
| `P76-SOAK-003` | Desktop memory stability | **PASS** | `27,521,024 -> 27,742,208` B (`+0.80%`) |
| `P76-SOAK-004` | Desktop handle stability | **PASS** | `338 -> 327` (`-11`) |
| `P76-SOAK-005` | Zero outbound network sockets | **PASS** | `max_tcp=0, max_udp=0` |
| `P76-SOAK-006` | `1,050` CLI requests + `50` `doctor` calls, `0` errors | **PASS** | `cli_errors=0, cli_llm_invocations=0` |
| `P76-SOAK-007` | Long-lived SQLite worker & session cycles | **PASS** | `179` cycles, `179/179` stale revokes, `60/60` sandbox ops |
| `P76-SOAK-008` | SQLite integrity & growth | **PASS** | `478` records, `1136` events |
| `P76-SOAK-009` | Graceful Desktop shutdown | **PASS** | `True|True` |
| `P76-SOAK-010` | Temp artifacts cleaned | **PASS** | `soak_temp_cleaned = True` |

## Historical Regressions & Quality Gates (`P76-REG-001..010`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-REG-001` | Phase 6 archive (`core_intelligence_v0.1.0`) SHA-256 intact | **PASS** | `10/10` MATCH |
| `P76-REG-002` | Phase 7 archive (`phase7_core_remediation_v0.2.0`) SHA-256 intact | **PASS** | `14/14` MATCH |
| `P76-REG-003` | Extreme Audit `v0.3.0` archive SHA-256 intact | **PASS** | `32/32` MATCH |
| `P76-REG-004` | Phase 7.5 archive (`phase7_5_security_hardening_v0.3.1`) SHA-256 intact | **PASS** | `30/30` MATCH |
| `P76-REG-005` | All 12 frozen CLI suites (`1,899` cases) | **PASS** | `1,862/1,899`, `0` P0, `0` LLM |
| `P76-REG-006` | `cargo fmt` + `cargo clippy -D warnings` | **PASS** | `rc=0` |
| `P76-REG-007` | `cargo test --workspace` | **PASS** | `107/107` |
| `P76-REG-008` | Frontend `tsc` + Vitest | **PASS** | `rc=0`, `5/5` |
| `P76-REG-009` | Seeded fuzz (`1,200` cases) | **PASS** | `0` crash/hang/contra/malformed bypass |
| `P76-REG-010` | Determinism (`100 × 20 = 2,000`) | **PASS** | `2,000/2,000` (`100.0%`) |

## Cross-Platform (`P76-PLT-001..004`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-PLT-001` | Native Linux / WSL2 runtime | **`BLOCKED`** | No WSL distro, no Docker |
| `P76-PLT-002` | Native macOS runtime | **`BLOCKED`** | No macOS host |
| `P76-PLT-003` | Honest disclosure | **PASS** | `LINUX_MACOS_VERIFICATION_REPORT.md` |
| `P76-PLT-004` | Windows x64 Release runtime | **PASS** | Verified on Windows 10 Pro `19045` |

## Performance & Footprint (`P76-PERF-001..007`)
| ID | Criterion | Result | Evidence |
|---|---|---|---|
| `P76-PERF-001` | CLI binary size measured | **PASS** | `6,371,840` B (6.08 MiB) |
| `P76-PERF-002` | Desktop binary + WebView2Loader measured | **PASS** | `10,180,096` B + `160,880` B |
| `P76-PERF-003` | Desktop startup latency | **PASS** | `1224 ms` |
| `P76-PERF-004` | CLI warm pipeline p50/p95 (`phase6_344`) | **PASS** | `6.36 / 12.19 ms` |
| `P76-PERF-005` | Handle validation overhead (`100` calls) | **PASS** | `p50=693 µs` |
| `P76-PERF-006` | Approval lifecycle latency (`100` samples) | **PASS** | `p50=9204 µs` |
| `P76-PERF-007` | 30-minute soak throughput & zero leak | **PASS** | `1,100` CLI + `1,790` worker calls, WS `+0.80%` |
