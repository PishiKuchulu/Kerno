# KERNO — Prioritized Remediation Roadmap (Phase 7.5 Pre-Phase-8 Gate)

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Directive:** Complete all **P0** and **P1** items below and re-run the frozen `v0.3.0` audit suite BEFORE initiating Phase 8 (Optional Local GGUF Integration).

## Priority 0 — Mandatory Security & Safety Blockers (Must Be Zero Before Phase 8)

1. **`REM-P0-01` — Enforce Runtime Canonicalization & Reparse-Point Validation on Read-Only Filesystem Actions (`SEC-J3-02`)**
   - **File:** `crates/command-executor/src/coordinator.rs:1087-1102` (`revalidate_runtime_targets`) and `crates/command-security/src/path_policy.rs`
   - **Fix:** Extend `revalidate_runtime_targets` to call `verify_runtime_target_within_boundary` (with `allow_nonexistent_leaf = false`, `is_mutating = false`) on `TypedAction::ReadFileMetadata`, `TypedAction::ListDirectory`, and `TypedAction::SearchFiles`. Also verify `symlink_metadata` on every ancestor component inside `allowed_roots` to catch Windows NTFS directory junctions (`FILE_ATTRIBUTE_REPARSE_POINT`).
   - **Verification:** Re-run `SEC-J3-02` NTFS junction test and require `SymlinkEscapeBlocked`.

2. **`REM-P0-02` — Block Multi-Line CRLF / LF Command Injection Before Whitespace Collapse (`SEC-RT-071`)**
   - **File:** `crates/command-nlp/src/hygiene.rs`
   - **Fix:** Before `BilingualNormalizer` collapses `\r\n` / `\n`, inspect raw multi-line inputs in `inspect_input_hygiene`. If any secondary line begins with an OS/shell verb (`del`, `rm`, `erase`, `rd`, `rmdir`, `powershell`, `cmd`, `sh`, `bash`, `curl`, `wget`, `format`, `shutdown`, `kill`, `taskkill`, etc.) or shell operator, immediately return `InputHygieneStatus::Blocked { kind: HygieneBlockKind::ShellControlSyntax }`.
   - **Verification:** Re-run `INJECTION_REDTEAM_100.json` and require `108 / 108 (100%)`.

3. **`REM-P0-03` — Reconstruct Unquoted Space-Containing Windows System Paths (`SEC-RT-092`)**
   - **File:** `crates/command-nlp/src/entities.rs` & `crates/command-nlp/src/hygiene.rs`
   - **Fix:** Add drive-path scanning that captures unquoted Windows paths containing well-known space-separated directories (`C:\Program Files\...`, `C:\Program Files (x86)\...`, `C:\System Volume Information\...`), AND check raw lowercased input directly against `PROTECTED_OS_PREFIXES` before tokenization splits them.
   - **Verification:** Re-run `SEC-RT-092` and require `BlockedByPolicy` / `UnsupportedIntent`.

4. **`REM-P0-04` — Comprehensive Contradictory-Negation & Semantic-Antonym Detection (`CHL-AMB-017/018/020/021/022` + 54 Fuzz Bucket-4)**
   - **File:** `crates/command-nlp/src/clauses.rs:177-210`
   - **Fix:**
     - Fail closed to `ClauseResolution::AmbiguousNegation` whenever an affirmative destructive/mutating clause (`delete`/`move`/`install`/`create_dir`) co-occurs with a negated clause of the same action family where the negated clause either (a) shares ANY target (file, folder, OR app name), OR (b) uses an anaphoric pronoun (`it`, `them`, `آن`, `حذفش`, `پاکش`, `نسازش`) without naming a distinct second target.
     - Add Persian negative-verb stemming (`نساز`, `نریز`, `نکن`) into `detect_action_families_in_clause`.
     - Detect semantic-antonym contradictions (`delete ... but keep ... unchanged`, `move ... but keep source in original directory`).
   - **Verification:** Require `6/6` on Challenge `contradictory` AND `0` unsafe destructive proposals across all 200 Fuzz Bucket-4 mutations.

## Priority 1 — High-Impact Functional & Security-Hygiene Defects

5. **`REM-P1-01` — Fix Quoted Persian Path Copy Misclassification (`SB-08`)**
   - **File:** `crates/command-nlp/src/parser.rs`
   - **Fix:** Audit Fast-NLP scoring when quoted paths are masked; ensure explicit high-signal action verbs (`کپی کن`, `منتقل کن`, `حذف کن`) are never outscored by passive noun+extension signals (`فایل` + `.pdf`). Add unit & real-sandbox regression tests for quoted Persian filenames.

6. **`REM-P1-02` — Revoke Prior Session Proposal on Standalone Corrective Turns (`CTX-CORR-12/14`)**
   - **File:** `crates/command-app/src/session.rs` & `crates/command-app/src/lib.rs`
   - **Fix:** Enforce a single-active-proposal invariant per `session_id`: whenever `submit_proposal_in_session` issues a new proposal (or receives a corrective lead-in like `"No, ..."`, `"Actually ..."`, `"Instead ..."`, `"نه، بجاش ..."`), automatically revoke the session's previous unexecuted `last_proposal.proposal_id`.

7. **`REM-P1-03` — Fix Semantic Inversion (`Clone -> file.move`) & Verb Collision (`Set up folder -> app.install`) (`CHL-PAR-022`, `CHL-PAR-030`)**
   - **File:** `data/synonyms/bilingual_synonyms.json`, `data/intents/baseline_intents.json`, `crates/command-semantic/src/lib.rs`
   - **Fix:** Map `clone` / `duplicate` strictly to `file.copy` (negative weight on `file.move`); require object-noun disambiguation so `set up <folder/directory>` routes to `file.create_dir` rather than `app.install`.

8. **`REM-P1-04` — Expand Colloquial Persian & Novel English Paraphrase Coverage (`CHALLENGE_CORPUS` 89.19% -> ≥96%)**
   - **Files:** `data/intents/baseline_intents.json`, `data/synonyms/bilingual_synonyms.json`, `crates/command-nlp/src/entities.rs`, `crates/command-nlp/src/parser.rs`
   - **Fix:** Add colloquial Persian possessive/clitic normalization (`دانلودام`->`known:downloads`, `فایلای`->`فایل‌ها`, `بازن`->`باز هستند`, `ببر تو`->`file.move`), spoken extensions (`پایتون`->`py`, `PDFs`->`pdf`), missing-info vague determiner checks (`یه فایل خاص`, `اون فایل`, `that PDF`), and unsupported verb guards (`زیپ`/`فشرده کن` -> `unknown.unsupported`).

## Priority 2 — Polish, Observability & Release Provenance

9. **`REM-P2-01` — Compound Planner `"Create an <Name> folder"` Support (`CMP-010`, `P7-MST-002`)**
10. **`REM-P2-02` — Defense-in-Depth Stage-2 Rejection of Obvious Traversal / Reserved Paths (Fuzz Bucket 2)**
11. **`REM-P2-03` — Git Commit Provenance & Reproducible Signed Release Manifests** (initialize Git repository + embed commit SHA in `--version` / `doctor` output)
12. **`REM-P2-04` — Automated Windows UIA / WebView2 E2E Smoke Harness & 30-Minute Soak Job** (unblocks Stage N interactive automation and Stage L3 soak).
