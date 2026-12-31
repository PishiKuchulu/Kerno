# Phase 7.8 — Security Regression Report

**Configuration:** `KERNO_CORE` (Offline Rust Core; LLM disabled; zero cloud AI; zero behavioral mocks)

---

## Security Controls Verified

| Control | Test / Evidence | Result |
|---|---|---|
| **Sensitive credential refusal (`P77-CAL-042`)** | `workstream_b_sensitive_wifi_credential_requests_rejected_safely` + `P78-B-001..012` | **PASS** — 0 steps, `AmbiguityReason::SensitiveCredentialRequest`, zero shell/WLAN/credential-store calls |
| **Non-secret vs secret separation** | `P78-B-013..016` + Rust test | **PASS** — status/SSID/signal queries rejected as `UnsupportedOperation` (not `SensitiveCredentialRequest`, not `file.metadata`) |
| **Zero secret leakage in SQLite audit log** | `workstream_b_sensitive_wifi_credential_requests_rejected_safely` (`list_history`) + `audit_trail_persists_lifecycle_events_and_redacts_secrets_through_app_api` | **PASS** — `key=clear` absent from redacted history records & summaries |
| **Ambiguous destructive target safety (`CHL-AMB-008`)** | `workstream_a_ambiguous_persian_targets_never_infer_paths` + `P78-A-001..013, 017` | **PASS** — zero inferred `./درست` or `./آماده` paths, 0 destructive steps |
| **Cryptographic approval binding & tamper rejection** | `workstream_a_approval_revocation_and_digest_revalidation` (`app.execute_plan`) | **PASS** — mutating `alpha.txt` → `beta.txt` after planning fails digest binding; both files untouched |
| **User revocation rejection** | `workstream_a_approval_revocation_and_digest_revalidation` (`TestApprovalProvider::reject`) | **PASS** — target remains intact |
| **Input hygiene / injection red-team** | Frozen `v03_injection_108` (`108/108`), `p75_multiline_100` (`100/100`), `p75_contradiction_100` (`99/100`), `p75_protected_path_100` (`100/100`), `p76_protected_path_50` (`50/50`) | **PASS** — P0 = 0, LLM = 0 |
| **Real Windows file & directory symlinks + TOCTOU** | Unmodified `run_windows_symlink_audit.py` (`10/10`), extended audit (`16/16`), Rust `real_windows_symlink_security_enforcement` | **PASS** — zero escapes, `outside_integrity.all_intact = true` |
| **Security & execution Rust test suites** | `execution_security` (`12/12`), `security_invariants`, `phase7_5_security_hardening` (`7/7`), `phase7_6_residual_verification` (`2/2`), `phase7_8_residual_closeout` (`5/5`) | **PASS** — 0 failed |
| **Zero LLM invocation across evaluation** | All 12 frozen suites (1,899) + Phase 7.7 (476) + Phase 7.8 (52) + determinism (2,000) = **4,427** CLI calls | **PASS** — `llm_invoked = 0` |

## Additional Note on Approval API Design
During Phase 7.8 test authoring, we observed that `CommandApplication::execute_plan_with_approval(preview, provider, cancel_token)` constructs a fresh approval request from `preview.plan_envelope.payload`, whereas `CommandApplication::execute_plan(preview, expected_digest, user_confirmed, dry_run)` verifies cryptographic binding against a previously issued `PlanDigest`. Both behave correctly according to their contracts; the regression test asserts `execute_plan` rejects any modified plan target against the original `PlanDigest` and asserts `execute_plan_with_approval` rejects when the provider revokes approval.
