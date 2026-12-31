# Formal Governance Waiver Proposal — Gate `P79-010`

> **STATUS: `PROPOSED — NOT APPROVED`**  
> **This document is a formal waiver PROPOSAL only. A proposed waiver is NOT an approved waiver.**  
> **Approval Authority:** Explicit decision required from the **Project Owner / Internal Governance Authority**. No AI agent or implementation step may self-approve this waiver.

---

## 1. Waiver Identification

| Field | Value |
|---|---|
| **Waiver ID** | `WAIVER-P79-010-CORE-L1-v0.1.0` |
| **Target Gate** | `P79-010` — Offline behavior verified under actual network isolation *(unchanged original gate wording; NOT redefined)* |
| **Current Gate Status** | **`BLOCKED_ENVIRONMENT`** |
| **Proposed Scope** | **Kerno `0.1.0` (`KERNO_CORE`) staged portable release — Windows 10 Pro `10.0.19045` x86_64 ONLY — operating under Level 1 (`Core Offline`)** |
| **Excluded / Non-Waived Scope** | Level 2 (`Strict Offline`), airgap/classified deployments, Windows 11, Linux, macOS, MSI/NSIS/DEB/DMG installers, Phase 8 (`Optional Local AI`) |
| **Affected Release Artifacts** | `kerno-desktop.exe` (`10,220,032` B, `0a67b531...`), `WebView2Loader.dll` (`160,880` B, `86545b66...`), `kerno.exe` (`6,412,288` B, `ea772735...`) per `release/RELEASE_MANIFEST.json` |
| **Effective Upon** | Explicit Project Owner approval below |
| **Expiration / Sunset** | Expires upon qualification of **Level 2 (`Strict Offline`)** (`SO-001`–`SO-018`) **or** next minor/major release (`0.2.0` / `1.0.0`), whichever comes first |

---

## 2. Preserved Original Gate & Reason Waiver Is Required

- **Original `P79-010` Status:** `BLOCKED_ENVIRONMENT` because:
  1. True OS-level airgap testing (NIC disconnected / Windows Firewall outbound block) was **not** executed on the development host without explicit owner/admin authorization.
  2. When running on a live-internet host, Microsoft's OS-hosted **`msedgewebview2.exe`** (`158.0.4370.33`) child `NetworkService` process initiates first-run Microsoft TLS connections even when Kerno's own Rust binaries make zero network calls.
- **Why Required:** Under the internal governance matrix (`No False Compliance Gate`), `P79-010` may **not** be silently redefined, ignored, or marked `PASS` without either executing the airgap test or approving a scoped, time-bounded governance waiver.

---

## 3. Factual Technical Basis & Evidence

1. **Zero Kerno Application Networking (Static):**
   - `kerno.exe` and `kerno-desktop.exe` import **0** Windows networking DLLs (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `wsock32.dll` absent).
   - **0** external URLs in `apps/command-desktop/dist/assets/*` and `src/`.
   - **0** updater crates (`has_updater_crate = false`); `reqwest 0.13.5` / `hyper 1.13.1` in `Cargo.lock` are transitive under `tauri 2.13.1` only.
   - Strict CSP: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`.
   - Least-privilege Tauri capability manifest: `["core:default", "dialog:allow-open"]`.
2. **Zero Kerno Process Outbound Connections (Runtime):**
   - `kerno.exe`: `0` remote TCP connections and `0` new DNS entries across `240` EN/FA/mixed/credential commands (`RAW_LOGS/p79_cli_profile_offline.json`).
   - `kerno-desktop.exe` root PID: `0` remote TCP connections across Phase 7.9 Runs 1 & 2 and all 3 multi-profile Remediation sessions (PIDs `9844`, `11564`, `8864`).
3. **Attribution of Child WebView2 Connection (`WEBVIEW2_RUNTIME_INITIATED`):**
   - `Profile1_FirstRun`: child `msedgewebview2.exe` PID `2648` (`NetworkService`) → `150.171.22.17:443` / `config.edge.skype.com` (`t = 495 ms`).
   - `Profile1_SecondRun_Relaunch`: `0` remote TCP, `0` new DNS entries.
   - `Profile2_FirstRun`: `0` remote TCP within 18s window; CRL/Edge DNS entries observed.
   - Earlier Phase 7.9 Audit Run 1: `msedgewebview2.exe` PID `2164` → `150.171.22.17:443` / `login.live.com`.
4. **All Other Release Gates Pass:** `19/20` Phase 7.9 gates `PASS`, `0 FAIL`, `118/118` Rust offline tests, `5/5` Vitest frontend tests, `527/527` immutable files unchanged, `GOVERNANCE_HITS = 0`, `GGUF = 0`.

---

## 4. Risk Assessment & Compensating Controls

| Risk | Likelihood | Impact | Compensating Controls |
|---|---|---|---|
| WebView2 Runtime performs first-run Microsoft configuration/CRL requests on live-internet hosts | High (first run on fresh profile) | Low–Medium (privacy/strict-airgap expectation mismatch; **no evidence** of Kerno prompt/file egress, though TLS payloads were not decrypted) | Mandatory Level 1 disclosure; strict CSP; zero remote app URLs; zero Kerno network DLLs |
| User assumes `"Offline-First"` means total OS airgap isolation | Medium | Medium (trust/expectation risk) | Mandatory release notes & installation disclosure stating **Strict Offline is NOT qualified**; future UX spec replaces generic label with `OFFLINE_CORE_ACTIVE` |
| Unverified behavior when physical NIC is completely disconnected | Low (Kerno has zero network DLLs & local SQLite) | Low | Follow-up OS-airgap test scheduled in `PLATFORM_QUALIFICATION_PLAN.md` |

---

## 5. Conditions of Approval (Mandatory if Approved)

1. `P79-010` remains recorded as **`BLOCKED_ENVIRONMENT (Waived for Level 1 Core Offline Portable Windows 10 v0.1.0 ONLY)`** — **NOT** changed to `PASS`.
2. All original Phase 7.9 Audit and Remediation evidence remains immutable and unmodified.
3. Distribution artifacts and release notes MUST include the Level 1 disclosure (no claim of airgap or total process-tree isolation; WebView2 first-run behavior disclosed).
4. **Level 2 (`Strict Offline`)** MUST NOT be advertised or marked qualified until `SO-001`–`SO-018` pass with real OS-level isolation and packet/ETW verification.
5. **Phase 8 (`Optional Local AI`)** remains separately gated and NOT authorized by this waiver.

---

## 6. Project Owner / Internal Governance Authority Decision Block

*(Leave blank until explicitly executed by the authorized Project Owner.)*

- [ ] **APPROVED** — Approve `WAIVER-P79-010-CORE-L1-v0.1.0` strictly for Level 1 (`Core Offline`) staged portable Windows 10 Pro `10.0.19045` x86_64 release (`CORE_PORTABLE_RELEASE_READY`), retaining `P79-010` as `BLOCKED_ENVIRONMENT` for Level 2 (`Strict Offline`).
- [ ] **REJECTED** — Maintain `CORE_RELEASE_BLOCKED` until `P79-010` is closed by full OS-level testing.
- [ ] **DEFERRED — EXECUTE AIRGAP TEST** — Authorize an isolated VM/host OS-level airgap test (Path B) before issuing a release decision.

| Field | Entry |
|---|---|
| **Decision By (Name / Role)** | `___________________________` |
| **Date (UTC)** | `___________________________` |
| **Signature / Approval Reference** | `___________________________` |
| **Conditions / Notes** | `___________________________` |
