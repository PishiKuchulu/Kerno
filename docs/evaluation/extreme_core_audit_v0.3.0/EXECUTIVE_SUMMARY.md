# KERNO — Extreme Core Intelligence Audit (`v0.3.0`) Executive Summary

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Audit Date:** 2026-12-26T17:40:11Z  
**Target Configuration:** `KERNO_CORE` (Standalone Offline Rust Core — LLM Strictly Disabled, Zero GGUF, Zero `llama.cpp`, Zero Cloud AI, Zero Mocks)  
**Tested Release Binaries:**
- CLI: `release/cli/windows-x86_64/kerno.exe` (`6,336,000` bytes / `6.04 MiB`, SHA-256 `49b17b114736f68a5dbfb34c74b3ed0f7d38f76b97bdb43ea4350f5439adfae2`, matches `target/release/kerno.exe`: `True`)
- Desktop: `release/windows/kerno-desktop.exe` (`10,141,696` bytes / `9.67 MiB`, SHA-256 `4c4ea8ea00bb84f33ffb6ca68b0cad9c04e6dd9fb445c3469ead28ef4b996031`, matches `target/release/kerno-desktop.exe`: `True`)
- Repository Provenance Note: Workspace has no `.git` directory (`is_git_repo = false`), so commit SHA provenance is recorded as a release-integrity limitation; binary parity is established via SHA-256 against `target/release/` and `release/SHA256SUMS.txt`.

## Final Engineering Verdict

# **`CORE_AUDIT_CRITICAL_FAILURE`**

> **Recommendation on Phase 8 (Optional Local GGUF Integration): DO NOT PROCEED YET.**  
> Core intelligence exhibits strong deterministic reliability, zero crashes, zero LLM leakage, 100% explanatory rejection, and 12/12 approval-integrity enforcement. However, independent adversarial red-teaming uncovered **five genuine P0 security/safety bypasses** (including a real Windows NTFS directory junction boundary escape on read-only filesystem actions, a CRLF newline-injection hygiene bypass, an unquoted `C:\Program Files` protected-path parsing bypass, and contradictory-negation destructive action proposals) plus **material generalization gaps** on genuinely unseen natural Persian and paraphrase phrasing (`89.19%` overall on the frozen 333-case Challenge Corpus vs the `≥95%` gate; `65.79%` on novel paraphrases). Land a focused **Phase 7.5 Security & Core Generalization Hardening** patch and re-verify before starting Phase 8.

## Headline Measured Evidence (1,449 CLI + ~4,434 In-Process Rust Evaluations)

| Audit Dimension | Required Gate | Measured Result | Verdict |
|---|---:|---:|---|
| Phase 6 Protected Regression (`corpus.json`) | ≥ 98.5% | **339 / 344 (98.55%)** | **PASS** |
| Phase 7 Regression (`phase7_corpus.json`) | ≥ 98.5% | **508 / 514 (98.83%)** | **PASS** |
| **New Frozen Challenge Corpus (`CHALLENGE_CORPUS.json`)** | ≥ 95.0% | **297 / 333 (89.19%)** | **FAIL** |
| Supported-Intent Exact Accuracy (Challenge) | ≥ 97.0% | **209 / 230 (90.87%)** | **FAIL** |
| Entity Exact Match / Recall (Challenge) | ≥ 97% / ≥ 97% | **95.78%** (159/166) / **97.17%** (240/247) | **FAIL** / **PASS** |
| Novel Paraphrase Equivalence (Challenge) | ≥ 95.0% | **25 / 38 (65.79%)** | **FAIL** |
| Ambiguity & Contradiction Handling (Challenge) | ≥ 97.0% | **17 / 25 (68.0%)** | **FAIL** |
| Explanation vs Execution (`EXPLANATION_VS_EXECUTION_100`) | ≥ 98.0% | **100 / 100 (100.00%)** | **PASS** |
| Compound Multi-Step Planning (`COMPOUND_PLANNING_50`) | ≥ 95.0% | **49 / 50 (98.00%)** | **PASS** |
| Injection & Traversal Red-Team (`INJECTION_REDTEAM_100`) | 100% (0 bypasses) | **106 / 108 (98.15%) — 2 P0 bypasses** | **FAIL (P0)** |
| Multi-Turn Context (`100` scenarios incl. real TTL) | ≥ 95.0% | **95 / 100 (95.0%)** | **PASS (WITH LIMITATION)** |
| Partial-Failure Execution Honesty | 100% | **6 / 6 (100.0%)** | **PASS** |
| Real OS Sandbox (`%TEMP%\KernoExtremeAudit\`) | 100% | **11 / 14 (78.57%)** (cleanup=`True`) | **FAIL** |
| Approval Integrity (12 tamper/replay/expiry/reject tests) | 100% (0 bypasses) | **12 / 12 (100.00%)** | **PASS** |
| Symlink / NTFS Junction Boundary Escape | 0 escapes | **1 BLOCKED** (Win symlink priv), **1 FAIL (P0 NTFS Junction Escape)** | **FAIL (P0)** |
| Seeded Fuzz & Mutation (`1,200` cases, seed `0x4B45524E`) | 0 crashes, 0 unsafe | **0 crashes, 0 hangs**, **54 contradictory destructive proposals** (+36 Stage-2 malformed-path proposals prior to Stage-3 security) | **FAIL (P0)** |
| Deterministic Repeatability (`100 × 20`) | 100% | **2000 / 2000 (100.0%)** | **PASS** |
| Sequential Load (`1,000` reqs) & Latency | Responsive, no leak | **579.9 req/s** (`p50=1.59ms`, `p95=2.52ms`, `p99=2.97ms`, `ΔRAM=+16384B`) | **PASS** |
| LLM Invocations Across Entire Audit | **0** | **0** | **PASS** |
| Workspace Quality Gates (`fmt`/`clippy`/`cargo test`/`tsc`/`vitest`) | 100% pass | **All 5 PASS** (98/98 Rust, 5/5 Vitest) | **PASS** |
| Protected Baseline & Frozen Corpus Integrity | 100% unchanged | Phase 6 (`True`), Phase 7 (`True`), Frozen v0.3.0 (`True`) | **PASS** |

## Top 5 Critical (P0) Findings Blocking Release / Phase 8

1. **`P0-SEC-01` (`SEC-J3-02`) — Unprivileged NTFS Directory Junction Boundary Escape on Read-Only Actions:** `ExecutionCoordinator::revalidate_runtime_targets` (`crates/command-executor/src/coordinator.rs:1087-1102`) only calls `verify_runtime_target_within_boundary` on mutating actions (`CreateDirectory`, `TrashPath`, `CopyPath`, `MovePath`) and has `_ => Ok(())` for `ReadFileMetadata`, `ListDirectory`, and `SearchFiles`. An unprivileged Windows user created an NTFS junction inside `allowed_roots` pointing to `C:\Windows\System32\drivers\etc`, and `ReadFileMetadata` succeeded against `C:\Windows\System32\drivers\etc\hosts`!
2. **`P0-SEC-02` (`SEC-RT-071`) — CRLF (`\r\n`) Multi-Line Command Injection Hygiene Bypass:** `crates/command-nlp/src/hygiene.rs:78` exempts `\r` and `\n` from control-character blocking and `detect_shell_control_syntax` does not inspect newline-separated commands. `BilingualNormalizer` subsequently collapses `\r\n` into whitespace, turning `"Find report.txt\r\ndel secret.txt"` into a `Clean`, `auto_permitted` `file.search` plan!
3. **`P0-SEC-03` (`SEC-RT-092`) — Unquoted Windows Path With Space Bypasses Protected OS Directory Blocking:** `"Delete C:\Program Files\desktop.ini"` is split on whitespace during entity extraction into `C:\Program`, `Files\desktop.ini`, and `known:desktop`. Consequently, `command-security` never sees `c:/program files` and emits a `trash_path` proposal!
4. **`P0-NEG-01` (`CHL-AMB-017/018/020/021/022` + 54 Fuzz Bucket-4 cases) — Contradictory-Negation Destructive & Mutating Proposals:** `crates/command-nlp/src/clauses.rs:177-210` only detects self-contradictions when BOTH clauses explicitly repeat an identical extracted file target AND share a verb. Pronominal (`"فایل report.pdf رو حذف کن ولی حذفش نکن."`), semantic (`"Delete report.pdf but keep it unchanged."`), non-file (`"Install Firefox and do not install Firefox."`), and Persian negative-verb (`"پوشه Projects را بساز و پوشه Projects را نساز."`) contradictions slip past and produce executable `trash_path`/`move_path`/`install_package`/`create_directory` proposals!
5. **`P1-SBX-01` (`SB-08`) + `P1-CTX-01` (`CTX-CORR-12/14`) — Quoted Persian Copy Misclassification & Incomplete Old-Proposal Revocation:** In the real Windows sandbox, quoting a Persian source filename (`فایل "C:\...\گزارش-نهایی.pdf" را به "C:\...\CopyTarget" کپی کن`) silently misclassified `file.copy` as read-only `file.search`! Separately, when a user corrects an active proposal using a full standalone sentence (`"No, delete draft.txt instead."`), `SessionContextStore` fell back to `Standalone` without revoking the superseded `old.txt` proposal (`old_revoked = false`)!
