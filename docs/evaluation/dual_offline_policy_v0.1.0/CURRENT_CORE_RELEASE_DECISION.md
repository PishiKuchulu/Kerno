# Current Core Edition Release Decision (`Option C` Governance Review)

**Document ID:** `CURRENT_CORE_RELEASE_DECISION`  
**Policy Version:** `0.1.0`  
**Evaluated Product:** Kerno `0.1.0` (`KERNO_CORE`), staged portable Windows x86_64 release  
**Verified Host:** Windows 10 Pro `10.0.19045` x86_64 (`WebView2 Runtime 158.0.4370.33`)  
**Governing Authority:** the internal governance framework via [docs/internal-governance-matrix.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/internal-governance-matrix.md)

---

## 1. Exact Release Decision

# **`CORE_RELEASE_BLOCKED`**

*(Retained strictly under existing internal governance because `P79-010` remains **`BLOCKED_ENVIRONMENT`**, and a proposed waiver is **NOT** an approved waiver.)*

---

## 2. Evaluation of All 5 Possible Release Decisions

| Candidate Decision | Applicable Right Now? | Exact Rationale |
|---|---|---|
| `CORE_RELEASE_READY` | **NO** | No MSI/NSIS/DEB/DMG installer exists; Linux, macOS, and Windows 11 are not natively verified; `P79-010` is `BLOCKED_ENVIRONMENT`. |
| `CORE_PORTABLE_RELEASE_READY` | **NO *(conditionally eligible after owner action)*** | All 19 non-airgap Phase 7.9 gates **PASS** (`0 FAIL`) and Level 1 Core Offline technical criteria pass on Windows 10 Pro `10.0.19045` x86_64, **but** `P79-010` remains `BLOCKED_ENVIRONMENT` without an approved owner waiver or executed OS airgap test. |
| `CORE_RELEASE_READY_WITH_PLATFORM_LIMITATIONS` | **NO** | Cannot bypass an un-waived `BLOCKED_ENVIRONMENT` offline-isolation gate (`P79-010`) by labeling it only a platform limitation. |
| **`CORE_RELEASE_BLOCKED`** | **YES — CURRENT AUTHORITATIVE DECISION** | Conservative, honest internal-governance decision: `0` code/security/manifest/doc failures remain, **only** the un-waived / unexecuted `P79-010` gate prevents release authorization. |
| `CORE_RELEASE_FAILED` | **NO** | `0 FAIL` gates remain across Phase 7.9 Remediation (`P79-003` and `P79-016` are `PASS`; `118/118` Rust tests, `5/5` Vitest, `527/527` immutable files intact; `0` outbound connections from Kerno binaries). |

---

## 3. Independently Verified Evidence Summary

| Evidence Item | Verified Value | Source Artifact |
|---|---|---|
| `P79-003` (Release manifest metadata) | **`PASS`** (`9/9` manifest entries, `3/3` `SHA256SUMS.txt`, `BIN_UNCHANGED=True`) | [RELEASE_ARTIFACT_INTEGRITY.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/RELEASE_ARTIFACT_INTEGRITY.json) |
| `P79-016` (Documentation accuracy) | **`PASS`** (`README.md`, `RELEASE_NOTES.md`, `docs/INSTALLATION.md` aligned) | [FINAL_RELEASE_REQUALIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/FINAL_RELEASE_REQUALIFICATION.md) |
| `P79-010` (OS-level offline isolation) | **`BLOCKED_ENVIRONMENT`** *(OS airgap test not executed without owner/admin authorization)* | [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md) |
| Other 17 Phase 7.9 gates | **`PASS`** (`19 PASS | 0 FAIL | 1 BLOCKED_ENVIRONMENT`) | [FINAL_RELEASE_REQUALIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/FINAL_RELEASE_REQUALIFICATION.md) |
| Rust offline workspace tests | **`118 / 118`** (`41` suites, `cargo test --workspace --offline`) | [REGRESSION_TEST_REPORT.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/REGRESSION_TEST_REPORT.md) |
| Frontend tests & typecheck | **Vitest `5 / 5`**, `npm.cmd run typecheck` exit `0` | [REGRESSION_TEST_REPORT.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/REGRESSION_TEST_REPORT.md) |
| Historical / immutable preservation | **`527 / 527`** immutable files unchanged (`0` mismatches) | [HISTORICAL_PRESERVATION_REPORT.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/HISTORICAL_PRESERVATION_REPORT.md) |
| internal-governance runtime contamination | **`0`** (`GOVERNANCE_HITS = 0`) | [REGRESSION_TEST_REPORT.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/REGRESSION_TEST_REPORT.md) |
| Core GGUF files | **`0`** (`GGUF = 0`) | [REGRESSION_TEST_REPORT.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/REGRESSION_TEST_REPORT.md) |
| Kerno CLI & Desktop root outbound TCP | **`0`** across `240` CLI cmds + `3` Desktop remediation runs + `2` Phase 7.9 runs | [OFFLINE_OPERATION_VERIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/OFFLINE_OPERATION_VERIFICATION.md), [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md) |
| WebView2 child first-run observation | **`1`** TLS conn `150.171.22.17:443` / `config.edge.skype.com` (PID `2648`, `Profile1_FirstRun`); earlier Audit Run 1 saw `login.live.com` (PID `2164`) | [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md) |
| Subsequent tested relaunch | **`0`** remote TCP, **`0`** new DNS entries (`Profile1_SecondRun_Relaunch`, PID `11564`) | [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md) |
| OS-level airgap test | **Not executed** | [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md) |

---

## 4. Why Internal Governance Does Not Permit Unilateral Self-Release Here

Under [docs/internal-governance-matrix.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/internal-governance-matrix.md) (`No False Compliance Gate` & `Security Compliance Gate`):
1. `P79-010` is an authoritative Phase 7.9 gate whose current verified status is `BLOCKED_ENVIRONMENT`.
2. Reclassifying `P79-010` as "Level 2 only" *without* explicit project-owner approval would silently weaken an active gate and violate internal governance authority rules.
3. The engineering agent MUST prepare a formal waiver proposal — **never approve its own waiver**.

---

## 5. Exact Owner Paths to `CORE_PORTABLE_RELEASE_READY` (Windows 10 Pro `10.0.19045` x86_64 Only)

The project owner has two governance-compliant options to move Kerno `0.1.0` (`KERNO_CORE`) from `CORE_RELEASE_BLOCKED` to **`CORE_PORTABLE_RELEASE_READY`** (staged portable Windows 10 Pro `10.0.19045` x86_64 build only):

- **Path A — Formal Level 1 Waiver Approval:** Explicitly approve [P79_010_WAIVER_PROPOSAL.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/P79_010_WAIVER_PROPOSAL.md), scoping `P79-010` OS process-tree airgap isolation strictly to **Level 2 (Strict Offline)** and authorizing **Level 1 (Core Offline)** portable Windows 10 release with mandatory disclosures.
- **Path B — Execute OS-Level Airgap Test:** Authorize and execute a real OS-level airgap test (virtual NIC disconnected or Windows Firewall outbound block on an isolated test machine/VM) verifying `kerno.exe` and `kerno-desktop.exe` operate cleanly without network connectivity, then re-evaluate `P79-010`.

### Mandatory Disclosures Required for Any Level 1 Portable Release
1. Explicitly state **Level 2 — Strict Offline is `NOT_IMPLEMENTED` / `NOT_QUALIFIED`**.
2. Disclose observed **Microsoft Edge WebView2 (`158.0.4370.33`) first-run background Microsoft connection** (`150.171.22.17:443` / `config.edge.skype.com`, and `login.live.com` in earlier Phase 7.9 Run 1).
3. Avoid any claim of total process-tree network isolation or airgap compliance.
4. Preserve all original `P79-010` evidence untouched.
5. State platform & packaging boundaries honestly (Windows 10 Pro `10.0.19045` x86_64 verified only; Windows 11, Linux, macOS unverified; no MSI/NSIS/DEB/DMG installer; Phase 8 Optional Local AI not started).
