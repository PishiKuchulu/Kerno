# Release Authorization Decision — Kerno `0.1.0` (`KERNO_CORE`)

**Document ID:** `RELEASE_AUTHORIZATION_DECISION`  
**Decision Date:** `2026-12-28`  
**Waiver Reference:** `WAIVER-P79-010-CORE-L1-v0.1.0` (`APPROVED`)  
**Internal Governance Authority Verdict:** `SUFFICIENT_UNDER_INTERNAL_GOVERNANCE`

---

## 1. Final Release Decision

# **`CORE_PORTABLE_RELEASE_READY`**

> **"Qualified for staged portable Kerno 0.1.0 KERNO_CORE release on Windows 10 Pro 10.0.19045 x86_64 under approved waiver WAIVER-P79-010-CORE-L1-v0.1.0. This decision does not qualify Strict Offline or establish complete process-tree airgap compliance."**

---

## 2. Qualification Conditions Verification

| Condition | Status | Evidence |
|---|---|---|
| Waiver validly approved under internal governance | **PASS** | [INTERNAL_GOVERNANCE_VERIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/core_release_authorization_v0.1.0/INTERNAL_GOVERNANCE_VERIFICATION.md), [WAIVER_FINAL_APPROVAL_RECORD.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/core_release_authorization_v0.1.0/WAIVER_FINAL_APPROVAL_RECORD.md) |
| Approved scope strictly respected | **PASS** | Kerno `0.1.0` `KERNO_CORE` staged portable release on Windows 10 Pro `10.0.19045` `x86_64` ONLY |
| All applicable Core Offline release gates pass | **PASS** | `19 PASS | 0 FAIL | 1 WAIVED_WITH_APPROVED_SCOPE_EXCEPTION (P79-010 Core L1 only)` ([FINAL_RELEASE_REQUALIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/core_release_authorization_v0.1.0/FINAL_RELEASE_REQUALIFICATION.md)) |
| Mandatory public user disclosures present (7/7) | **PASS** | [PUBLIC_RELEASE_DISCLOSURE_VERIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/core_release_authorization_v0.1.0/PUBLIC_RELEASE_DISCLOSURE_VERIFICATION.md) |
| Artifact & historical integrity verified | **PASS** | `9/9` manifest, `3/3` `SHA256SUMS.txt` (`utf-8-sig`), `4/4` binaries unchanged, `527/527` immutable baseline, `12/12` `dual_offline_policy_v0.1.0/` |

---

## 3. Preserved Restrictions & Non-Authorizations

- **`P79-010` / Core Offline release scope:** `WAIVED_WITH_APPROVED_SCOPE_EXCEPTION` *(NOT an ordinary `PASS`)*
- **`P79-010` / Strict Offline qualification:** `BLOCKED_ENVIRONMENT`
- **Strict Offline (`Level 2`) implementation:** `NOT_IMPLEMENTED` *(unstarted)*
- **Strict Offline (`Level 2`) qualification:** `NOT_QUALIFIED`
- **Phase 8 (Optional Local GGUF / `llama.cpp` AI):** `NOT_STARTED` *(unstarted)*
- **Excluded platforms & packages:** Windows 11, Linux, macOS, MSI/NSIS/DEB/DMG installers, and future product versions without independent review.
