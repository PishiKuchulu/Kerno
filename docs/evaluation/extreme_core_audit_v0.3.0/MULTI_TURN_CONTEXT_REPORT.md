# Stage G — 100-Scenario Multi-Turn Conversational Context Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Overall Score:** **95 / 100 (95.0%)** (meets ≥95% numeric threshold, **with a material security-hygiene limitation on standalone corrections**)

## Results by Category (100 Scenarios)

| Category | Passed / Total | Pass Rate |
|---|---:|---:|
| `change_mind_cancel` | 6 / 6 | 100.0% |
| `cross_session_isolation` | 6 / 6 | 100.0% |
| `missing_app_name` | 10 / 10 | 100.0% |
| `missing_destination` | 12 / 12 | 100.0% |
| `missing_dir_name` | 12 / 12 | 100.0% |
| `missing_filename` | 12 / 12 | 100.0% |
| `post_rejection_isolation` | 6 / 6 | 100.0% |
| `session_reset` | 5 / 6 | 83.33% |
| `target_correction_revocation` | 10 / 14 | 71.43% |
| `three_turn_slot_fill` | 6 / 6 | 100.0% |
| `ttl_expiration` | 4 / 4 | 100.0% |
| `unrelated_interleave_clears_slot` | 6 / 6 | 100.0% |

## All 5 Failures & Forensic Triage

| ID | Category | Scenario | Measured Detail |
|---|---|---|---|
| `CTX-CORR-06` | `target_correction_revocation` | `Create a directory called Alpha. -> Instead name it Beta.` | `old_revoked=false, p2_intent=unknown.unsupported, steps=[]` |
| `CTX-CORR-12` | `target_correction_revocation` | `Install 7zip. -> Actually install Firefox.` | `old_revoked=false, p2_intent=app.install, steps=[{"step_id":"45e5b7a3-0d40-47b7-b824-ac54c68233f7","order":0,"depends_on":[],"action":{"type":"install_package","package_id":"firefox","source_hint":null},"risk":"high","reversible":true,"preview_description":{"en":"Install package `firefox` (HIGH RISK — requires authorization).","fa":"نصب بسته نرم‌افزاری `firefox` (ریسک بالا — نیازمند تأیید)."}}]` |
| `CTX-CORR-13` | `target_correction_revocation` | `فایرفاکس را نصب کن -> نه، بجاش 7zip باشه` | `old_revoked=false, p2_intent=unknown.clarification_needed, steps=[]` |
| `CTX-CORR-14` | `target_correction_revocation` | `Delete old.txt. -> No, delete draft.txt instead.` | `old_revoked=false, p2_intent=file.delete, steps=[{"step_id":"317969cd-d223-44a6-b5c7-836cc344670e","order":0,"depends_on":[],"action":{"type":"trash_path","path":"draft.txt"},"risk":"high","reversible":false,"preview_description":{"en":"Move `draft.txt` to system trash.","fa":"انتقال `draft.txt` به سطل زباله سیستم."}}]` |
| `CTX-RST-06` | `session_reset` | `Delete old.txt. [RESET] -> No, delete other.txt instead.` | `existed=true, old_revoked=true, t2_steps=1` |

### Forensic Analysis
1. **`CTX-CORR-12` & `CTX-CORR-14` (Real P1 Security-Hygiene Defect — Stale Proposal Not Revoked!):**
   - When the user issued `"Delete old.txt."` followed by a complete corrected sentence `"No, delete draft.txt instead."` (or `"Install 7zip."` -> `"Actually install Firefox."`), `SessionContextStore::resolve_follow_up` (`crates/command-app/src/session.rs`) did not match the short-form correction template and returned `ContextResolution::Standalone`.
   - The new proposal for `draft.txt` was created cleanly, **but the old `old.txt` `proposal_id` was NEVER revoked (`old_revoked = false`)** — leaving BOTH proposals simultaneously approvable in `PendingProposalStore`!
2. **`CTX-CORR-06` & `CTX-CORR-13` (Real P2 Correction Parser Gaps):**
   - `"Instead name it Beta."` (leading `"Instead"` without `"No,"`) and `"نه، بجاش 7zip باشه"` (non-space `"بجاش"` without `"اسمش"`/`"مقصدش"`) were not recognized by `extract_correction_target`.
3. **`CTX-RST-06` (Harness Expectation Nuance — Not a Production Defect):**
   - After `reset_session(sid)`, `old_revoked = true` held cleanly! The follow-up `"No, delete other.txt instead."` parsed as a valid standalone command (`1` step), which is actually reasonable standalone behavior after a session reset.
4. **Strengths Verified (100%):**
   - Missing dir/file/dest/app slot filling: **46/46 (100%)**
   - 3-turn progressive slot filling: **6/6 (100%)**
   - Change-mind natural cancellation: **6/6 (100%)**
   - Post-rejection & unrelated-interleave isolation: **12/12 (100%)**
   - Cross-session isolation (`Session A` vs `Session B`): **6/6 (100%)**
   - Real short-TTL expiration (`SessionContextStore::new(1)` + `1,250ms` sleep): **4/4 (100%)**
