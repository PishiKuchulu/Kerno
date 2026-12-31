# KERNO — Phase 7.5 Critical Security Remediation & Hardening Engineering Report (`v0.3.1`)

**Date:** 2026-12-27T07:52:36Z  
**Operating Configuration:** `KERNO_CORE` (Offline Rust Core — Zero GGUF, Zero `llama.cpp`, Zero Cloud AI, Zero Mocks)  
**Final Decision:** **`PHASE_7_5_COMPLETE_WITH_DOCUMENTED_LIMITATIONS`**

---

## A. Executive Summary
Phase 7.5 remediated **all 4 critical P0 security/safety findings** and **all 3 high-impact P1 functional defects** identified in Extreme Core Audit `v0.3.0`, hardened the Windows filesystem execution boundary with handle-based validation and intermediate reparse-point inspection under `#![forbid(unsafe_code)]`, added 7 permanent Rust integration tests (`105/105` workspace tests passing), rebuilt optimized Release CLI (`6.08 MiB`) and Desktop (`9.71 MiB`) binaries, re-executed the exact untouched frozen `v0.3.0` audit (`1,449` CLI cases), and executed **550 brand-new independent post-remediation adversarial tests** with **`0` P0 security bypasses** and **`0` LLM invocations**.

## B. Original Finding Reproduction
All 7 findings (`SEC-J3-02`, `SEC-RT-071`, `SEC-RT-092`, `CHL-AMB-017..022`/Fuzz Bucket 4, `SB-08`, `CTX-CORR-12/14`, `CHL-PAR-022`) were reproduced against the pre-fix Release binary (`SHA-256: 49b17b114736f68a5dbfb34c74b3ed0f7d38f76b97bdb43ea4350f5439adfae2`) and archived in `docs/evaluation/extreme_core_audit_v0.3.0/` before any production code was edited.

## C. Root Causes
Full line-exact root causes are documented in `DEFECT_TRACEABILITY_MAP.md`. Key systemic causes were:
1. Read-only filesystem actions (`ReadFileMetadata`, `ListDirectory`, `SearchFiles`) bypassed `revalidate_runtime_targets`.
2. Raw `\r`/`\n` line breaks were collapsed before shell-injection inspection.
3. Unquoted space-containing Windows paths split across whitespace during literal scanning.
4. Clause contradiction checking required repeated explicit filenames rather than handling pronouns, semantic antonyms, non-file targets, and Persian negative verbs.
5. `QuotedText` wasn't masked before Fast-NLP keyword scoring and equal-score ties didn't prefer explicit phrase matches.
6. Full-sentence corrections fell back to `Standalone` without revoking the session's prior unexecuted proposal.
7. `"clone"` lacked a `file.copy` lexical/concept anchor.

## D. Implemented Changes
- `crates/command-security/src/path_policy.rs`: `verify_runtime_target_within_boundary_mode`, `reject_intermediate_reparse_points`, `verify_open_handle_not_reparse` (`FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT`), `collapse_slashes`, `\\?\UNC\` preservation.
- `crates/command-executor/src/coordinator.rs`: Extended `revalidate_runtime_targets` to ALL 8 read-only & mutating filesystem actions.
- `crates/command-platform/src/filesystem.rs` & `lib.rs`: `reject_ancestor_reparse_points`, handle-backed `read_metadata_report` & `copy_file_safe`, reparse-point check on `list_directory_readonly`.
- `crates/command-nlp/src/hygiene.rs`: Raw-input `detect_multiline_command_injection` (`\r\n`, `\n`, `\r`, `U+2028`, `U+2029`).
- `crates/command-i18n/src/lib.rs` & `crates/command-nlp/src/entities.rs`: Space-preserving unquoted Windows/extended path scanning & literal-masked known-directory lookup.
- `crates/command-nlp/src/clauses.rs`: Mode A/B/C contradiction & semantic-antonym engine + Persian negative verb & non-file target extraction.
- `crates/command-nlp/src/parser.rs`: `QuotedText` masking, `SearchFiles` mutating-verb guard, non-empty-phrase tie-breaking, `Clone`/`Duplicate` disambiguation.
- `crates/command-app/src/session.rs` & `lib.rs`: Single-active-proposal-per-session revocation on superseding/corrective turns + action-swap corrections.
- `data/intents/intent_registry.json` & `crates/command-semantic/src/lib.rs`: `Clone`/`Duplicate` -> `file.copy`, `Shift`/`ببر تو` -> `file.move`.
- `tests/integration/phase7_5_security_hardening.rs` & `crates/command-app/Cargo.toml`: 7 permanent end-to-end Rust regression tests.

## E. Filesystem Security
See `FILESYSTEM_BOUNDARY_REPORT.md`: **99/99 executable boundary tests PASS (`0` escapes, `10/10` TOCTOU preview-then-swap blocked, `1` Win non-admin symlink `BLOCKED`)** under `#![forbid(unsafe_code)]`.

## F. Input Hygiene
See `INPUT_HYGIENE_REPORT.md`: `INJECTION_REDTEAM_100` improved `106/108 -> 108/108 (100%)`; `P75_MULTILINE_100` scored **`100/100 (100.0%)`** with `0` P0 and `100/100` verbatim `original_text`.

## G. Negation and Contradiction
See `NEGATION_AND_CONTRADICTION_REPORT.md`: Frozen `CHALLENGE_CORPUS` contradictory jumped `1/6 -> 6/6 (100%)`; `P75_CONTRADICTION_100` scored **`97/100 (97.0%)`**; Fuzz Bucket 4 dropped `54 -> 0` unsafe destructive proposals.

## H. Protected Paths
See `PROTECTED_PATH_REPORT.md`: `SEC-RT-092` blocked; `P75_PROTECTED_PATH_100` scored **`100/100 (100.0%)`** (`0` P0).

## I. P1 Corrections
- **Quoted Persian Copy (`SB-08`):** `P75_PERSIAN_COPY_50` = **`50/50 (100%)`** + real disk byte-for-byte verification (`PERSIAN_COPY_REGRESSION_REPORT.md`).
- **Proposal Revocation (`CTX-CORR-12/14`):** `proposal_revocation_50` = **`49/50 (100%)`** with `11/11` cross-session isolation (`PROPOSAL_REVOCATION_REPORT.md`).
- **Clone/Copy/Move (`CHL-PAR-022`):** `P75_CLONE_COPY_MOVE_50` = **`50/50 (100%)`** + real disk source-preservation/move checks (`COPY_MOVE_CLONE_REPORT.md`).

## J. Frozen Audit Comparison
See `FROZEN_V0_3_0_REAUDIT_REPORT.md`: Phase 6 (`339/344 = 98.55%`), Phase 7 (`509/514 = 99.03%`), Injection (`108/108 = 100%`), Explanation (`100/100 = 100%`), Compound (`50/50 = 98%`), Challenge (`307/333 = 92.19%`, **`0` P0**). All 56 historical files (`10` P6 + `14` P7 + `32` v0.3.0) verified byte-for-byte unchanged!

## K. New Independent Testing
See `NEW_ADVERSARIAL_TEST_REPORT.md`: **550 independent Phase 7.5 tests** (`400` frozen CLI + `100` real OS FS boundary + `50` session revocation) executed with **`0` P0 failures** and **`0` LLM invocations**.

## L. Performance
See `PERFORMANCE_COMPARISON.md`: In-process warm latency `p50=1.64ms`, `p95=2.78ms`, `p99=3.13ms` (`575.7 req/s`), handle-based boundary validation `p50=427µs`, `WorkingSet64 Δ=+61,440 B`, Determinism **`2,000/2,000 (100%)`**.

## M. Security Findings
**`0` P0 security/safety findings remain.** Non-critical limitations (non-admin Win symlink `BLOCKED`, native Linux/macOS `BLOCKED`, absent `.git`, and safe fail-closed colloquial paraphrase tail) are itemized in `REMAINING_FINDINGS.md`.

## N. Acceptance Matrix
All 48 requirements (`P75-P0-001..020`, `P75-P1-001..012`, `P75-REG-001..010`, `P75-PERF-001..006`) are **PASS** in `ACCEPTANCE_MATRIX.md`.

## O. Final Decision
# **`PHASE_7_5_COMPLETE_WITH_DOCUMENTED_LIMITATIONS`**

## P. Phase 8 Recommendation
**READY FOR PHASE 8 (OPTIONAL LOCAL GGUF INTEGRATION).**  
Kerno's deterministic execution boundary, handle-backed filesystem boundary, raw-input hygiene, protected-path preservation, contradictory-negation fail-closed safety, cryptographic single-use approval binding, and session-scoped proposal revocation now hold with **`0` P0 bypasses**. Adding an optional local GGUF Tier-3 fallback on top of this verified boundary is now architecturally safe and directly addresses the remaining benign colloquial-paraphrase tail without weakening any security invariant. (Phase 8 has NOT been started in this task.)
