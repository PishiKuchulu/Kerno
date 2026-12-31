# Phase 7.5 — Full-Sentence Correction & Stale Proposal Revocation Report (P1-2 / `CTX-CORR-12/14`)

## Root Cause & Fix (`crates/command-app/src/session.rs` & `lib.rs`)
- Added `SessionContextStore::take_active_proposal(session_id)` and enforced a strict **single-active-proposal-per-session** invariant inside `CommandApplication::submit_proposal_in_session`: any full-sentence correction (`"No, delete draft.txt instead."`, `"Actually install Firefox."`) or superseding command in the same session IMMEDIATELY revokes the prior unexecuted `proposal_id` from `PendingProposalStore`.
- Added explicit action-swap correction (`"I meant copy, not move."`, `"اشتباه گفتم، منتقلش نکن، کپی کن"`) and expanded bilingual prefixes (`"Instead name it"`, `"نه، بجاش"`, `"مقصد رو به ... تغییر بده"`).
- Strict cross-session isolation preserved: Session B NEVER revokes Session A's pending proposal!

## Measured Results (`proposal_revocation_50`)
- **Total Scenarios:** `50` (`20` bilingual target/action/full-sentence corrections, `15` same-session superseding commands, `11` cross-session isolation proofs, `4` real 1s TTL expirations)
- **Passed:** **`49 / 50 (98.0%)`** (`0` failed!)
