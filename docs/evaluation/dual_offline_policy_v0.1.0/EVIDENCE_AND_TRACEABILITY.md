# Evidence & Traceability Index (`dual_offline_policy_v0.1.0`)

**Document ID:** `EVIDENCE_AND_TRACEABILITY`  
**Policy Version:** `0.1.0`  
**Task Scope Guarantee:** **Read-only policy, architecture, audit, and release-decision package.** Zero edits made to production Rust/TypeScript source, `release/` binaries/manifests/docs, `docs/INSTALLATION.md`, `docs/internal-governance-matrix.md`, or any historical evaluation archive.

---

## 1. Master Evidence-to-Document Traceability Table

| Claim / Data Point | Exact Verified Value | Authoritative Source File |
|---|---|---|
| Governance authority, gates, `No False Compliance Gate`, `NFR-001` | internal governance-only mapping | [docs/internal-governance-matrix.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/internal-governance-matrix.md) |
| Release manifest `9/9`, `SHA256SUMS.txt` `3/3`, `BIN_UNCHANGED=True` | `kerno-desktop.exe` `10,220,032` B (`0a67b531...`), `WebView2Loader.dll` `160,880` B (`86545b66...`), `kerno.exe` `6,412,288` B (`ea772735...`), `RELEASE_MANIFEST.json` `2,792` B (`4d6881ed...`) | [release/RELEASE_MANIFEST.json](file:///C:/Users/Farzad/Desktop/Kerno/release/RELEASE_MANIFEST.json), [RELEASE_ARTIFACT_INTEGRITY.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/RELEASE_ARTIFACT_INTEGRITY.json) |
| `docs/INSTALLATION.md` unchanged | `6,673` B, SHA-256 `2ed87ac07db3141bd8ff4213fbb1765b53cf18b9720e56d91348fe42048783b6` | [MODIFIED_FILES_MANIFEST.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/MODIFIED_FILES_MANIFEST.json) |
| Phase 7.9 Remediation gate totals | `19 PASS | 0 FAIL | 1 BLOCKED_ENVIRONMENT (P79-010)` | [FINAL_RELEASE_REQUALIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/FINAL_RELEASE_REQUALIFICATION.md) |
| Phase 7.9 Audit summary & Run 1 WebView2 observation | `17 PASS | 2 FAIL | 1 BLOCKED_ENVIRONMENT`; PID `2164` → `150.171.22.17:443` / `login.live.com`; `winget.exe` via `discover_package_managers()` | [PHASE_7_9_SUMMARY.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/PHASE_7_9_SUMMARY.md), [OFFLINE_OPERATION_VERIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/OFFLINE_OPERATION_VERIFICATION.md) |
| Multi-profile WebView2 attribution | `WEBVIEW2_RUNTIME_INITIATED`: `Profile1_FirstRun` root PID `9844` (`0`), child PID `2648` (`1` → `150.171.22.17:443` / `config.edge.skype.com`, `t=495 ms`); `Profile1_SecondRun_Relaunch` PID `11564` (`0`, DNS `[]`); `Profile2_FirstRun` PID `8864` (`0` TCP in 18s, CRL/Edge DNS) | [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md), [RAW_LOGS/p79_remed_webview2_net.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/RAW_LOGS/p79_remed_webview2_net.json) |
| CLI offline run (`240` commands) | `0` remote TCP, `0` new DNS entries, `24.79s` | [OFFLINE_OPERATION_VERIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/OFFLINE_OPERATION_VERIFICATION.md) |
| Static binary & dependency inspection | `0` network DLLs (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `wsock32.dll`), `0` external URLs in `dist/` & `src/`, `has_updater_crate = false`, `reqwest 0.13.5` / `hyper 1.13.1` transitive under `tauri 2.13.1` only | [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md), [OFFLINE_OPERATION_VERIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/OFFLINE_OPERATION_VERIFICATION.md) |
| Rust, clippy, fmt, Vitest, typecheck, `GOVERNANCE_HITS`, `GGUF` | `cargo fmt` `0`, `clippy -D warnings` `0`, `118/118` Rust (`41` suites), `tsc` `0`, Vitest `5/5`, `GOVERNANCE_HITS=0`, `GGUF=0` | [REGRESSION_TEST_REPORT.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/REGRESSION_TEST_REPORT.md) |
| Historical / immutable file preservation | `527/527` immutable unchanged (`501/501` vs Phase 7.9 baseline) | [HISTORICAL_PRESERVATION_REPORT.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/HISTORICAL_PRESERVATION_REPORT.md), [RAW_LOGS/baseline_before.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/RAW_LOGS/baseline_before.json) |
| Phase 7.8 security/symlink/determinism baseline | `10/10` + `16/16` Windows symlinks, `1,896/1,899` frozen suites, `52/52` adversarial, `2,000/2,000` determinism | [PHASE_7_8_SUMMARY.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_8_closeout_v0.1.0/PHASE_7_8_SUMMARY.md) |
| Existing config & domain symbols | `GeneralConfig::offline_only: bool`, `OperatingConfiguration::{KernoCore, KernoAiEnabled}`, `DoctorReport { offline_only }`, `CoreReadinessDto { offline_ready }` | [crates/command-config/src/lib.rs](file:///C:/Users/Farzad/Desktop/Kerno/crates/command-config/src/lib.rs#L75-L90), [crates/command-core/src/model.rs](file:///C:/Users/Farzad/Desktop/Kerno/crates/command-core/src/model.rs#L99-L106), [crates/command-app/src/lib.rs](file:///C:/Users/Farzad/Desktop/Kerno/crates/command-app/src/lib.rs#L80-L100), [crates/command-app/src/desktop_api.rs](file:///C:/Users/Farzad/Desktop/Kerno/crates/command-app/src/desktop_api.rs#L188-L198) |
| Tauri config, CSP, capabilities, UI badge | `withGlobalTauri: false`, CSP `connect-src 'self' ipc: http://ipc.localhost`, capabilities `["core:default", "dialog:allow-open"]`, sidebar badge `t.statusBar.offlineFirst` | [tauri.conf.json](file:///C:/Users/Farzad/Desktop/Kerno/apps/command-desktop/src-tauri/tauri.conf.json), [capabilities/default.json](file:///C:/Users/Farzad/Desktop/Kerno/apps/command-desktop/src-tauri/capabilities/default.json), [apps/command-desktop/src/App.tsx](file:///C:/Users/Farzad/Desktop/Kerno/apps/command-desktop/src/App.tsx#L254-L259) |

---

## 2. Deliverable Inventory (`docs/evaluation/dual_offline_policy_v0.1.0/`)

1. [DUAL_OFFLINE_POLICY.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/DUAL_OFFLINE_POLICY.md)
2. [CORE_OFFLINE_CURRENT_QUALIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/CORE_OFFLINE_CURRENT_QUALIFICATION.md)
3. [STRICT_OFFLINE_THREAT_MODEL.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/STRICT_OFFLINE_THREAT_MODEL.md)
4. [STRICT_OFFLINE_TECHNICAL_DESIGN.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/STRICT_OFFLINE_TECHNICAL_DESIGN.md)
5. [STRICT_OFFLINE_ACCEPTANCE_MATRIX.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/STRICT_OFFLINE_ACCEPTANCE_MATRIX.md)
6. [WEBVIEW2_RUNTIME_POLICY.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/WEBVIEW2_RUNTIME_POLICY.md)
7. [USER_EXPERIENCE_SPECIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/USER_EXPERIENCE_SPECIFICATION.md)
8. [PLATFORM_QUALIFICATION_PLAN.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/PLATFORM_QUALIFICATION_PLAN.md)
9. [CURRENT_CORE_RELEASE_DECISION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/CURRENT_CORE_RELEASE_DECISION.md)
10. [P79_010_WAIVER_PROPOSAL.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/P79_010_WAIVER_PROPOSAL.md)
11. [IMPLEMENTATION_ROADMAP.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/IMPLEMENTATION_ROADMAP.md)
12. [EVIDENCE_AND_TRACEABILITY.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/EVIDENCE_AND_TRACEABILITY.md)

---

## 3. Non-Modification & Preservation Verification

All pre-existing files remain untouched (verified via post-write SHA-256 check against `release/RELEASE_MANIFEST.json`, `docs/evaluation/phase_7_9_remediation_v0.1.0/MODIFIED_FILES_MANIFEST.json`, and `docs/evaluation/phase_7_9_remediation_v0.1.0/RAW_LOGS/baseline_before.json`). No Rust/TypeScript source edits, no OS/firewall/registry/proxy modifications, no Phase 8 work, no Strict Offline implementation, and no self-approved waiver were performed.
