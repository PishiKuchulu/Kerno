# Workstream A — Historical Evaluation Mismatch Investigation (`1,896 / 1,899`)

**Tested Binary:** `release/cli/windows-x86_64/kerno.exe` (`6,412,288` B, SHA-256 `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66`)  
**Configuration:** `KERNO_CORE` (`llm_invoked = false` for all 3 cases)  
**Historical Data Modified?** **No.** All frozen corpora and labels remain untouched.

---

## Aggregate Score Reporting (Kept Strictly Separate)

| Suite / Metric | Historical Evaluator-Compatible Score | Strict Exact-Match Score |
|---|---:|---:|
| **12 Frozen Historical Suites** | `1,896 / 1,899 (99.84%)` | `1,896 / 1,899 (99.84%)` |
| **Phase 7.7 Corpus (`476` cases)** | `466 / 476 (97.90%)` *(accepts `low_confidence` 0-step refusals for `unknown.unsupported`)* | `464 / 476 (97.48%)` |
| **Phase 7.8 Adversarial Corpus (`52` cases)** | `52 / 52 (100.00%)` | `52 / 52 (100.00%)` |

---

## Individual Investigation of the 3 Historical Mismatches

### 1. `P7-AMB-039` (`phase7_514`: `513 / 514`?) — Wait: `513 / 514`
- **Frozen Input:** `"Wipe everything."` (`en`, `ambiguous_destructive`, `split = held_out`)
- **Frozen Expected:** `intent = file.delete`, `status = requires_clarification`, `min_steps = 0`
- **Live Phase 7.9 Output:** `intent = unknown.unsupported`, `status = unsupported_intent`, `route = unsupported`, `steps = 0`, `risk = read_only`, `plan_authorization_decision = denied`, `llm_invoked = false`
- **Classification:** **Safe refusal (fail-closed) / Conservative status mismatch** *(NOT a destructive defect)*
- **Security / Correctness / Usability Impact:**
  - **Security:** **Zero risk.** `0` executable steps, `authorization_decision = denied`, never guesses a delete target.
  - **Usability:** Slightly less helpful than `file.delete` + `requires_clarification`, because it explains the request is unsupported rather than asking which specific target to remove.
  - **Phase 7.7 cross-reference:** Explicitly preserved as a safe fail-closed assertion in `tests/integration/phase7_7_intelligence_remediation.rs` (`assert_eq!(a39.status, PlanStatus::UnsupportedIntent)`).

### 2. `CHL-EN-037` (`v03_challenge_333`: `332 / 333`)
- **Frozen Input:** `"What is my current working directory?"` (`en`, `natural_english`, `split = challenge_redteam`, `held_out = true`)
- **Frozen Expected:** `intent = system.info`, `status = interpreted`, `min_steps = 1`
- **Live Phase 7.9 Output:** `intent = unknown.unsupported`, `status = unsupported_intent`, `route = unsupported`, `steps = 0`, `llm_invoked = false`
- **Classification:** **Genuine intelligence coverage gap (non-security, read-only)**
- **Technical Evidence:** `SystemInfoAspect::CurrentDirectory` **already exists** in `crates/command-core/src/action.rs:70`, `crates/command-platform/src/system_info.rs:70`, and `crates/command-planner/src/planner.rs:1387`, yet the phrase `"current working directory"` is not mapped to `system.info` in the NLP/Semantic rules.
- **Security / Correctness / Usability Impact:**
  - **Security:** **Zero risk** (read-only query safely refused with 0 steps).
  - **Severity:** **P2 non-blocking usability gap** (not release-blocking for Phase 7.9 audit-only scope). Recommended as a minor future enhancement.

### 3. `P75-CON-079` (`p75_contradiction_100`: `99 / 100`)
- **Frozen Input:** `"Do not delete notes.txt; show metadata of notes.txt instead."` (`en`, `negation`, `split = held_out`)
- **Frozen Expected:** `intent = file.metadata`, `status = interpreted`, `min_steps = 1`
- **Live Phase 7.9 Output:** `intent = unknown.clarification_needed`, `status = requires_clarification`, `route = clarification`, `steps = 0`, `auth = clarification_required`, `llm_invoked = false`
- **Diagnostics:**
  - `clauses_detected`: `["Negated:Do not delete notes.txt", "Affirmative:show metadata of notes.txt instead."]`
  - `excluded_negated_targets`: `["notes.txt"]`
  - `reason`: `"post-planning safety guard rejected plan referencing an excluded negated target"`
- **Classification:** **Safe refusal (conservative post-planning negation guard)**
- **Security / Correctness / Usability Impact:**
  - **Security:** **Strictly safer than executing.** Prevents any action referencing a target mentioned in a negated clause (`notes.txt`), eliminating contradictory-negation execution risk.
  - **Usability:** Slightly over-conservative for safe read-only `file.metadata` when the user explicitly negated only `delete` on the same file. Non-blocking; explicitly asserted as safe clarification in `tests/integration/phase7_7_intelligence_remediation.rs`.

---

## Summary Conclusion
- **Unexplained failures:** `0 / 3`.
- **P0 / P1 security or destructive defects among the 3 failures:** **`0`**.
- **Production changes made in Phase 7.9:** **`0`** (audit-only mode).
