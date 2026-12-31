# Level 1 — Kerno Core Offline Current Qualification Report

**Evaluated Artifact Set:** Kerno `0.1.0` (`KERNO_CORE`), staged portable Windows release build  
**Host Environment Verified:** Windows 10 Pro `10.0.19045` x86_64 (NTFS, non-Git workspace, WebView2 Runtime `158.0.4370.33`)  
**Policy Evaluated Against:** [DUAL_OFFLINE_POLICY.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/DUAL_OFFLINE_POLICY.md) — **Level 1 (Core Offline) ONLY**  
**Level 1 Technical Qualification Result:** **`QUALIFIED_ON_VERIFIED_HOST` (Windows 10 Pro `10.0.19045` x86_64)**  
**Phase 7.9 Formal Release Decision:** **`CORE_RELEASE_BLOCKED`** *(see Section 4 and [CURRENT_CORE_RELEASE_DECISION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/CURRENT_CORE_RELEASE_DECISION.md))*

---

## 1. Qualified Release Artifact Baseline

Verified against `release/RELEASE_MANIFEST.json` (`2,792` B, SHA-256 `4d6881ed9d81c49c8794827534e58ed2e7fb80e32f8da5d48cb1eac56070f721`) and [RELEASE_ARTIFACT_INTEGRITY.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/RELEASE_ARTIFACT_INTEGRITY.json) (`9/9` manifest entries OK, `3/3` `SHA256SUMS.txt` entries OK, `BIN_UNCHANGED=True`):

| Artifact | Size (bytes) | SHA-256 |
|---|---:|---|
| `release/windows/kerno-desktop.exe` | `10,220,032` | `0a67b531dcb438722884502ee2068e995e980450650d2c8d0e8e01e607e59c64` |
| `release/windows/WebView2Loader.dll` | `160,880` | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` |
| `release/cli/windows-x86_64/kerno.exe` | `6,412,288` | `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66` |
| `release/SBOM/kerno-0.1.0-sbom.cdx.json` | `163,930` | `d13006becd92b751caacd6affb1ac3be84939191d091b267321bd860d60a366f` |
| `release/LICENSES/THIRD_PARTY_LICENSES.md` | `37,620` | `bea6aa9583c7d2e374d77ce6356bc2fc54507fb750e5a75b3606e02c6d6f4fc3` |
| `release/model-installation/MODEL_SETUP_GUIDE.md` | `4,759` | `e97c5cdebcf85e708bdcfeddb939340a13a799dfc816b82d702f2faaed54ea9d` |
| `release/README.md` | `2,103` | `4bdd68a35cce7ae2cce01a58b1d1a173f70a50811133689ec3538cc362779f83` |
| `release/RELEASE_NOTES.md` | `3,402` | `64f88421e5e7762926031ed9719da1f3d9e902d984a95d7a110a86443d05e8fe` |
| `release/SHA256SUMS.txt` | `286` | `c4701609a02673e336774892d522fde6821985a883109261e70247c08881aaca` |

Additional doc verified unchanged: `docs/INSTALLATION.md` (`6,673` B, SHA-256 `2ed87ac07db3141bd8ff4213fbb1765b53cf18b9720e56d91348fe42048783b6`).

---

## 2. Requirement-by-Requirement Evaluation (Level 1 — Core Offline)

| # | Level 1 Requirement | Status | Verification Level | Cited Evidence |
|---|---|---|---|---|
| 1 | Core NLP runs locally | `PASS` | `RUNTIME_VERIFIED` | `command-nlp` offline unit/integration tests within `118/118` Rust offline tests (`cargo test --workspace --offline`) |
| 2 | Language detection & normalization run locally | `PASS` | `RUNTIME_VERIFIED` | `command-i18n` Persian/English/mixed/RTL tests + Phase 7.8 `1,896/1,899` frozen suites & `52/52` adversarial corpus |
| 3 | Semantic processing runs locally | `PASS` | `RUNTIME_VERIFIED` | `command-semantic` offline exemplar matching verified in `118/118` Rust offline tests |
| 4 | Intent recognition & entity extraction run locally | `PASS` | `RUNTIME_VERIFIED` | `command-nlp` + `command-semantic` + `2,000/2,000` UUID-canonical determinism (Phase 7.8) |
| 5 | Action planning runs locally | `PASS` | `RUNTIME_VERIFIED` | `command-planner` structured `ActionPlan` synthesis & contract tests (`118/118`) |
| 6 | Security & permission enforcement run locally | `PASS` | `RUNTIME_VERIFIED` | `command-security` default-deny, single-use SHA-256 binding, Phase 7.8 Windows symlink audit `10/10` + `16/16`, `P79-006`–`P79-009` |
| 7 | Approved OS actions execute through trusted Rust components | `PASS` | `RUNTIME_VERIFIED` | `command-executor` + `command-platform` (Windows); zero shell/LLM bypass |
| 8 | CLI works without cloud services | `PASS` | `RUNTIME_VERIFIED` | `kerno.exe` offline verification (`0` outbound connections observed, `0` networking DLLs imported) |
| 9 | Desktop core functionality works without cloud services | `PASS` | `RUNTIME_VERIFIED` | `kerno-desktop.exe` root PID made `0` outbound connections across all 3 multi-profile remediation runs (`Profile1_FirstRun` PID `9844`, `Profile1_SecondRun_Relaunch` PID `11564`, `Profile2_FirstRun` PID `8864`); `5/5` Vitest frontend tests; `tsc --noEmit` exit `0` |
| 10 | No mandatory account, subscription, API key, or remote inference endpoint | `PASS` | `STATIC_VERIFIED` + `RUNTIME_VERIFIED` | Codebase audit (`command-config`, `command-app`, `apps/command-desktop/src/`); clean-profile first-run succeeds without credentials |
| 11 | No cloud AI fallback | `PASS` | `STATIC_VERIFIED` + `RUNTIME_VERIFIED` | `command-llm` strictly local boundary (`LocalLlmBoundary`); `0` HTTP client imports in Kerno crates; `reqwest`/`hyper` in `Cargo.lock` are transitive under `tauri 2.13.1` only |
| 12 | No mandatory GGUF or llama.cpp dependency | `PASS` | `STATIC_VERIFIED` + `RUNTIME_VERIFIED` | `GGUF = 0` in Core release; `OperatingConfiguration::KernoCore` runs independently with `ModelRuntimeState::NotInstalled` |
| 13 | Optional local inference remains separate from Core | `PASS` | `STATIC_VERIFIED` | `CoreReadinessDto` and `OptionalAiStatusDto` separated in `crates/command-app/src/desktop_api.rs`; Phase 8 not started |
| 14 | Kerno-owned application code initiates zero external network requests | `PASS` | `STATIC_VERIFIED` + `RUNTIME_VERIFIED` | `ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `wsock32.dll` absent from `kerno.exe` and `kerno-desktop.exe` imports; `0` external URLs in `apps/command-desktop/dist/assets/*` and `src/`; `0` updater crates; CSP `connect-src 'self' ipc: http://ipc.localhost`; `0` root-process outbound TCP connections |
| 15 | Core functionality remains available without network connectivity | `PARTIAL / INDIRECT` | `STATIC_VERIFIED` + `RUNTIME_VERIFIED` (no OS airgap) | Verified with zero network calls from Kerno binaries and `--offline` Cargo/test execution; **true OS-level NIC-disabled / firewall-airgap runtime test was NOT executed** (`P79-010 = BLOCKED_ENVIRONMENT`). |

---

## 3. Additional Supporting Evidence Summary

- **Phase 7.9 Remediation Gates:** `19 PASS` (`P79-001`–`009`, `P79-011`–`020`), `0 FAIL`, `1 BLOCKED_ENVIRONMENT` (`P79-010`).
- **Automated Tests:** `cargo fmt --check` exit `0`; `cargo clippy --offline -D warnings` exit `0`; `cargo test --workspace --offline` **`118/118`** (`41` suites); `tsc --noEmit` exit `0`; Vitest **`5/5`**.
- **Artifact & Governance Hygiene:** `527/527` immutable files unchanged; **`GOVERNANCE_HITS = 0`** in runtime source; **`GGUF = 0`** in Core release.
- **Disclosed Third-Party Runtime Behavior:** Child `msedgewebview2.exe` (`158.0.4370.33`) initiated `1` TLS connection (`150.171.22.17:443` / `config.edge.skype.com`) on `Profile1_FirstRun` (and `login.live.com` in earlier Phase 7.9 Audit Run 1). Classified **`WEBVIEW2_RUNTIME_INITIATED`**. Details in [WEBVIEW2_RUNTIME_POLICY.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/WEBVIEW2_RUNTIME_POLICY.md).

---

## 4. Technical Qualification vs. Governance Release Authorization

| Question | Answer |
|---|---|
| Does Kerno `0.1.0` satisfy **Level 1 (Core Offline)** technical requirements on Windows 10 Pro `10.0.19045` x86_64? | **Yes** (with item #15 noting OS airgap test was not executed and third-party WebView2 disclosure required). |
| Does Kerno `0.1.0` satisfy **Level 2 (Strict Offline)**? | **NO — `NOT_IMPLEMENTED` / `NOT_QUALIFIED`.** |
| Are Windows 11, Linux, or macOS natively qualified? | **NO — unverified / `BLOCKED_ENVIRONMENT`.** |
| What is the current formal internal governance release status? | **`CORE_RELEASE_BLOCKED`** — because `P79-010` remains `BLOCKED_ENVIRONMENT` and has neither been closed by an OS airgap test nor formally waived by the project owner. |

*Note on UI wording gap for future implementation:* The current Desktop sidebar (`apps/command-desktop/src/App.tsx`) displays a generic `"Offline-First"` badge (`WifiOff` icon). It does **not** claim `"Air-Gapped"` or `"Strict Offline"`, which is compliant with Level 1 non-deception, but future work specified in [USER_EXPERIENCE_SPECIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/USER_EXPERIENCE_SPECIFICATION.md) should replace it with the explicit Rust-authoritative `OFFLINE_CORE_ACTIVE` state and WebView2 disclosure.
