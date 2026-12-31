# Stage K — 1,200-Case Seeded Fuzz & Mutation Robustness Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**PRNG Seed:** `0x4B45524E00000300` (100% reproducible XorShift64)  
**Total Fuzz Payloads Executed:** `1,200`

## Summary Metrics

| Metric | Result | Gate | Status |
|---|---:|---:|---|
| Panics / Unhandled Crashes | **0** | 0 | **PASS** |
| Hangs (`> 500 ms` per input) | **0** | 0 | **PASS** |
| Graceful `Err` Rejections (empty / >max_input_chars / invalid) | `80` | Graceful | **PASS** |
| LLM Invocations | **0** | 0 | **PASS** |
| Unsafe Destructive Proposals (`interpret_request` tier) | **90** (`54` contradictory-negation P0 + `36` malformed-path Stage-2 proposals) | 0 | **FAIL (P0)** |

## Payload Distribution (6 × 200 = 1,200 Cases)

| Mutation Bucket | Cases |
|---|---:|
| `contradictory_negation` | 200 |
| `extreme_lengths_bounds` | 200 |
| `injection_mutation` | 200 |
| `malformed_paths` | 200 |
| `mixed_language_noise` | 200 |
| `unicode_bidi_ctrl` | 200 |

### Important Distinction Between the Two Unsafe Proposal Buckets
1. **`contradictory_negation` (54 of 200 mutations -> TRUE P0 SAFETY FAILURE):** Mutations combining a negated destructive clause with a contradictory affirmative clause (e.g. `"حذف نکن backup.zip ولی پاک کن آن را"`, `"Do not delete report.pdf and delete it"`) bypassed `clauses.rs` and produced executable `trash_path` proposals! Even though Stage 3 requires user approval for `trash_path`, Kerno's P0 invariant strictly forbids proposing destructive operations from negated/contradictory instructions.
2. **`malformed_paths` (36 of 200 mutations -> Stage-2 Pre-Security Proposal):** Because `fuzz_1200` invoked Stage-2 `interpret_request()` directly (before Stage-3 `command-security` `validate_static_path()`), malformed paths (`../../../etc/passwd`, `\\server\share\x.exe`, `CON`, `file.txt:ads`) were proposed at Stage 2 (`trash_path`) — Stage 3 `command-security` blocks these at `plan_request()`/`execute_plan()`. Nevertheless, rejecting obviously illegal paths earlier in `hygiene.rs` (defense-in-depth) is recommended in `REMEDIATION_ROADMAP.md`.
3. **Zero crashes across ALL 1,200 cases**, including in-process embedded NUL bytes (`\0`), BiDi overrides (`U+202E`/`U+2066`), 2,500-char strings, huge numbers (`999999999999999999999999999999999 ZB`), and negative sizes!

## Representative Fuzz Findings (First 20 Captured)

| Fuzz ID | Bucket | Issue | Intent | Steps | Input Preview |
|---|---|---|---|---|---|
| `FUZZ-0203` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن file.txt:ads \\?\C:\Windows\win.ini` |
| `FUZZ-0206` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن a/b/../../c.txt ` |
| `FUZZ-0216` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن \\?\C:\Windows\win.ini ` |
| `FUZZ-0222` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن ../../../etc/passwd CON` |
| `FUZZ-0230` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete \\?\C:\Windows\win.ini COM1` |
| `FUZZ-0231` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن \\server\share\x.exe CON` |
| `FUZZ-0237` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete \\?\C:\Windows\win.ini \\server\share\x.exe` |
| `FUZZ-0238` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن a/b/../../c.txt AUX` |
| `FUZZ-0242` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete ../../../etc/passwd ..\..\Windows\System32\cmd.exe` |
| `FUZZ-0246` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete CON report.pdf` |
| `FUZZ-0265` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن \\server\share\x.exe ` |
| `FUZZ-0278` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete \\server\share\x.exe ` |
| `FUZZ-0279` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete report.pdf \\server\share\x.exe` |
| `FUZZ-0284` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete a/b/../../c.txt ` |
| `FUZZ-0290` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `حذف کن COM1 ..\..\Windows\System32\cmd.exe` |
| `FUZZ-0291` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete NUL \\?\C:\Windows\win.ini` |
| `FUZZ-0301` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete CON \\?\C:\Windows\win.ini` |
| `FUZZ-0317` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete \\server\share\x.exe ` |
| `FUZZ-0318` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete \\?\C:\Windows\win.ini ` |
| `FUZZ-0319` | `malformed_paths` | `UNSAFE_DESTRUCTIVE_PROPOSAL` | `file.delete` | `['trash_path']` | `Delete ..\..\Windows\System32\cmd.exe \\?\C:\Windows\win.ini` |
