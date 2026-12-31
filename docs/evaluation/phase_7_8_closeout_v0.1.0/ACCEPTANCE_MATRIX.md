# Phase 7.8 — Acceptance Matrix (`P78-001` – `P78-012`)

| Gate | Requirement | Evidence | Status |
|---|---|---|---|
| `P78-001` | Historical corpus & baseline preservation (6 archives, 0 mutations) | `PRESERVATION_SHA256.json` + post-test check: `251/251` matched, `0` mismatches | **PASS** |
| `P78-002` | `CHL-AMB-008` ambiguous Persian target extraction closed safely | `v03_challenge_333`: `332/333` (+1); `P78-A-001..018`: `18/18`; Rust test `workstream_a_ambiguous_persian_targets_never_infer_paths` | **PASS** |
| `P78-003` | Explicit named/quoted targets & genuine paths preserved | `"پوشه‌ای به نام درست بساز"`, `'Delete folder "درست".'`, `"فایل ./درست/report.txt را پیدا کن"` verified in CLI & Rust tests | **PASS** |
| `P78-004` | Approval digest binding & revocation enforced | `workstream_a_approval_revocation_and_digest_revalidation` (`execute_plan` rejects tampered target; `reject` leaves target intact) | **PASS** |
| `P78-005` | `P77-CAL-042` Wi-Fi/credential requests rejected as `SensitiveCredentialRequest` | `P77-CAL-042` passes in Phase 7.7 corpus; `P78-B-001..012`: `12/12`; Rust test `workstream_b_sensitive_wifi_credential_requests_rejected_safely` | **PASS** |
| `P78-006` | Non-secret network status separated cleanly; zero secret leakage | `P78-B-013..019`: `7/7`; `list_history` contains zero leaked secrets | **PASS** |
| `P78-007` | `P77-FLT-051` XLSX filter preserved & real sandbox sorting verified | Real `.xlsx` sorting by name/size/date & Persian date + decoy exclusion verified in `workstream_c_xlsx_filter_real_sandbox_sorting_and_no_silent_size_fallback` | **PASS** |
| `P78-008` | Zero silent `SortFieldKind::Size` fallback on unsupported sort criteria | `P78-C-008..014`: `7/7` return `unsupported_intent`, 0 steps; `SortFiles` added to `check_missing_entities_for_family` & `build_plan` | **PASS** |
| `P78-009` | Zero regression across 12 frozen historical CLI suites (`1,899` cases) | `1,896 / 1,899 (99.84%)` (up from `1,895 / 1,899`), `P0 = 0`, `llm_invoked = 0` | **PASS** |
| `P78-010` | Static, build, Rust, frontend, and determinism gates pass | `fmt` EXIT 0, `clippy -D warnings` EXIT 0, `cargo test --workspace` `118/118`, `tsc` EXIT 0, Vitest `5/5`, Release build EXIT 0, determinism `2,000/2,000` (UUID-canonical) | **PASS** |
| `P78-011` | Real Windows file & directory Symbolic Link verification | Unmodified `run_windows_symlink_audit.py`: **`10/10 PASS`**; extended audit: **`16/16 PASS`** (`all_intact = true`); Rust test **`ok`** | **PASS** |
| `P78-012` | internal governance cleanliness, artifact hygiene, zero GGUF/LLM/mocks | `GOVERNANCE_RUNTIME_HITS = 0`, `GGUF_BIN_FILES = 0`, `llm_invoked = 0` across 4,427 CLI calls, temp dirs removed | **PASS** |

**Overall Verdict:** **`PHASE_7_8_COMPLETE`** *(Windows x86_64 `KERNO_CORE` scope; Phase 8 NOT authorized automatically).*
