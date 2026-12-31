# Phase 7.5 — Quoted Persian Copy Remediation Report (P1-1 / `SB-08`)

## Root Cause & Fix (`crates/command-nlp/src/parser.rs`)
- Previously, `mask_protected_literals_for_scoring` did not mask `ProtectedLiteralKind::QuotedText`, allowing `.pdf` + `فایل` inside quoted paths to score `file.search` at `0.99` (with `[]` matched phrases!), tying `file.copy` (`['کپی کن']`) and winning via registry order.
- Fixed at the root cause: (1) mask `QuotedText` before keyword scoring, (2) penalize `SearchFiles` (`-0.55`) when an explicit Copy/Move/Delete verb is present without a Search verb, and (3) break equal-score ties in favor of non-empty `matched_phrases`.

## Measured Results
- **New Frozen `P75_PERSIAN_COPY_50.json` (50 double-quote, single-quote, guillemet `«»`, backtick, multi-word Persian Copy cases):** **50/50 (100.0%)**!
- **Real Windows Sandbox Disk Verification (`SB-P75-01`, `SB-P75-02`):** Both double-quoted and guillemet Persian Copy into multi-word folders executed `file.copy`, preserved the source, and verified byte-identical destination files on disk!
