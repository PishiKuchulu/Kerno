# Stage H — Compound Action Planning & Partial-Failure Execution Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`

## H1 — 50-Case Compound Planning Challenge (`COMPOUND_PLANNING_50.json`)

- **Overall:** **49 / 50 (98.0%)** (**PASS** — exceeds ≥95% gate)
- **By Language:** Persian `19/19 (100.00%)`, Mixed `7/7 (100.00%)`, English `23/24 (95.83%)`
- **Single Failure (`CMP-010`, P2 — same root cause as `P7-MST-002`):**
  - Input: `"Create an Archive folder and copy report.txt into it."`
  - Actual: `file.create_dir` with `1` step (`create_directory` only — dropped `copy_path` because `"an Archive folder"` lacked `"named"`/`"called"`).

## H2 — Partial-Failure & Cooperative Cancellation Execution Tests (Real OS Sandbox)

| ID | Scenario | Status | Verified Outcome |
|---|---|---|---|
| `PF-01` | `copy_missing_source_fails_honestly` | **PASS** | `outcome_err=false, status=Some(Failed)` |
| `PF-02` | `copy_conflict_preserves_existing_file` | **PASS** | `content_intact=true, outcome_err=false` |
| `PF-03` | `outside_allowed_root_rejected` | **PASS** | `blocked_at_policy_plan=execution/security error: security policy violation (ProtectedSystemPath): path `C:\Users\Farzad\AppData\Local\Temp\outside_kerno_forbidden_target.txt` is outside configured allowed_roots` |
| `PF-04` | `compound_step2_failure_honest_status` | **PASS** | `status=PartiallySucceeded, state=PartiallyCompleted, step1_created=true` |
| `PF-05` | `compound_step1_failure_aborts_step2` | **PASS** | `still_file=true, outcome_err=false` |
| `PF-06` | `cooperative_cancellation_prevents_mutation` | **PASS** | `dir_absent=true, outcome_err=false` |

- **Overall Partial-Failure Honesty:** **6 / 6 (100.0%) — PASS!**
- Verified: Missing source fails cleanly; existing-file copy conflict preserves original content byte-for-byte; out-of-root paths are rejected at policy time; Step-1 failure aborts Step 2; Step-2 failure reports `PartiallySucceeded` (never `Succeeded`); pre-set cancellation token aborts with zero filesystem mutation.
