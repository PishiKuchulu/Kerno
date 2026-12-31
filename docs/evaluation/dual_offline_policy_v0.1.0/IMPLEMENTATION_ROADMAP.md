# Kerno Dual Offline & Strict Offline Implementation Roadmap

**Document ID:** `IMPLEMENTATION_ROADMAP`  
**Policy Version:** `0.1.0`  
**Status:** **Roadmap Only — ZERO implementation steps have started.**  
**Separation Rule:** **Track S (Strict Offline)** and **Track AI (Phase 8 Optional Local AI)** are decoupled tracks and each requires **separate explicit project-owner authorization** before code changes begin.

---

## 1. Track Sequencing & Approval Gates

```text
[Gate 0 — Owner Decision (Current)]
   ├── Ratify Option C Policy (DUAL_OFFLINE_POLICY.md)
   ├── Decide on Kerno 0.1.0 Core Portable Release:
   │     ├── Path A: Approve P79_010_WAIVER_PROPOSAL.md  ──► CORE_PORTABLE_RELEASE_READY (Win10 portable)
   │     └── Path B: Run OS-level Airgap Test on VM/host ──► Re-evaluate P79-010
   │
   ├──► [Track S — Future Strict Offline Implementation] (Separately Approved Phase)
   │       S1 (Rust Policy Contract)
   │         ──► S2 (Tauri/WebView2 Hardening)
   │               ──► S3 (Windows OS Isolation + Canary Verifier)
   │                     ──► S4 (Bilingual EN/FA UI & CLI Integration)
   │                           ──► S5 (Windows 10/11 SO-001..SO-018 Qualification & P79-010 Closure)
   │                                 ──► S6 (Native Linux & macOS Qualification)
   │
   └──► [Track AI — Phase 8 Optional Local AI] (NOT Started; Separately Approved Phase)
           Local GGUF / llama.cpp integration MUST obey active OfflinePolicyLevel
           (zero remote downloads / zero cloud fallback under both Level 1 & Level 2)
```

---

## 2. Detailed Work Packages

### Gate 0 — Policy Ratification & `0.1.0` Release Decision *(Prerequisite to everything)*
- **Owner Inputs:** Formal decision on [P79_010_WAIVER_PROPOSAL.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/P79_010_WAIVER_PROPOSAL.md) (Approve / Reject / Defer for airgap test).
- **Optional Small Sync (if Path A approved):** Update `release/RELEASE_MANIFEST.json` `release_decision` & `release/README.md`/`RELEASE_NOTES.md` to reference the approved waiver ID (requires separate authorization; untouched in this task).
- **Exit Criteria:** Recorded owner decision; zero unauthorized edits to historical Phase 7.9 archives.

### Track S1 — Authoritative Rust Offline Policy & Security Gate
- **Scope:** `crates/command-core`, `crates/command-config`, `crates/command-security`, `crates/command-app`.
- **Deliverables:** Add `OfflinePolicyLevel`, `OfflineVerificationState`, `OfflineStatusReport`; map backward-compatible `GeneralConfig::offline_only: bool`; enforce `command-security` denial of network-requiring actions (`app.install`, external URL open) under Strict Offline; update `discover_package_managers()` to avoid side-effecting probes in Strict Offline.
- **Entry Gate:** Explicit owner authorization to start Track S.
- **Exit Criteria:** `cargo fmt`, `cargo clippy -D warnings`, offline unit/contract tests passing, schema JSON updated, zero duplicate flags.

### Track S2 — Tauri & WebView2 Defense-in-Depth Hardening
- **Scope:** `apps/command-desktop/src-tauri/`, build scripts.
- **Deliverables:** Rust-side `on_navigation` & `on_new_window` hard-deny handlers; `WebResourceRequested` origin allowlist; override `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (`--disable-background-networking`, `--disable-component-update`, `--disable-domain-reliability`, `--disable-sync`, `--metrics-recording-only`, `--disable-quic`, `--host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE localhost"`); build-time CI static verifier confirming `0` remote URLs in `dist/`, `0` forbidden Tauri capabilities, `0` net DLL imports in Core.
- **Important Gate Note:** Passing S2 does **NOT** authorize displaying `STRICT_OFFLINE_ACTIVE` — OS isolation (S3) is mandatory!

### Track S3 — Windows OS-Enforced Process-Tree Isolation & Verifier
- **Scope:** `crates/command-platform` (Windows), Desktop process launcher / broker.
- **Deliverables:**
  - **Primary (Zero-Admin):** Two-process **AppContainer** zero-network-capability isolation for WebView2 UI + ACL-scoped local named pipe / loopback IPC to non-network-importing Rust Core broker + **Job Object** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).
  - **Optional Enterprise Tier (Admin/UAC consent):** **WFP dynamic session filter (`FWPM_SESSION_FLAG_DYNAMIC`)** with `CREATE_SUSPENDED` → attach → resume lifecycle (never global `msedgewebview2.exe` Firewall rules).
  - **Verifier:** OS token/capability/filter inspection + in-sandbox non-routable canary socket probe + periodic heartbeat + strict fail-closed transition to `STRICT_OFFLINE_FAILED`.
- **Entry Gate:** S1 & S2 verified; Windows 10 `10.0.19045` test VM available.
- **Exit Criteria:** Fault-injection tests prove fail-closed behavior; zero leaked OS rules on crash/forced kill.

### Track S4 — Bilingual Desktop UI & CLI Integration
- **Scope:** `apps/command-desktop/src/`, `apps/command-cli/`.
- **Deliverables:** Implement exact 5 states (`OFFLINE_CORE_ACTIVE`, `STRICT_OFFLINE_PENDING`, `STRICT_OFFLINE_ACTIVE`, `STRICT_OFFLINE_FAILED`, `STRICT_OFFLINE_UNAVAILABLE`) per [USER_EXPERIENCE_SPECIFICATION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/USER_EXPERIENCE_SPECIFICATION.md); replace generic `"Offline-First"` sidebar badge in `App.tsx:254-259`; add `EN` (LTR) & `FA` (RTL) disclosures, privilege explanations, and `kerno doctor` fields; keep `OperatingConfiguration` separate.
- **Exit Criteria:** `tsc --noEmit`, Vitest tests, real Desktop UI verification across all 5 states in both `EN` and `FA`.

### Track S5 — Windows Real-Network Qualification & `P79-010` Closure
- **Scope:** Independent audit against [STRICT_OFFLINE_ACCEPTANCE_MATRIX.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/STRICT_OFFLINE_ACCEPTANCE_MATRIX.md) (`SO-001`–`SO-018`).
- **Deliverables:** Real ETW (`DNS-Client`, `TCPIP`), `pktmon`/packet capture, ≥ 3 fresh profiles + ≥ 3 relaunches, standard-user + admin tests, unrelated WebView2 control app test, forced-kill cleanup test, **and** NIC-disabled OS airgap test on both **Windows 10 `10.0.19045`** and **Windows 11 x86_64**.
- **Exit Criteria:** `18/18` passing with archived raw logs and SHA-256 manifest → closes `P79-010` for Windows and sunsets `WAIVER-P79-010-CORE-L1-v0.1.0` on Windows.

### Track S6 — Native Linux & macOS Qualification *(Separate Native Environments)*
- **Linux:** Native `WebKitGTK` + `unshare -r -n` / cgroupv2 `nftables` (`STRICT_OFFLINE_UNAVAILABLE` if restricted by AppArmor/kernel).
- **macOS:** Native `WKWebView` + App Sandbox (`com.apple.security.network.client` omitted) / `NEFilterDataProvider`.
- **Exit Criteria:** Separate archived `SO-001`–`SO-018` qualification package per OS.

### Track AI — Phase 8 Optional Local AI *(Separate Authorization — NOT Started)*
- Local-only GGUF / `llama.cpp` runtime integration.
- **Mandatory Interaction Rule:** Must never fetch models over the network, must never fall back to cloud AI, and when `StrictOffline` is active, any spawned `llama-cli` worker MUST run inside the active OS isolation boundary (or with `0` network capability).

---

## 3. Prerequisites Before Starting Future Strict Offline Implementation

1. Explicit owner ratification of **Option C (`DUAL_OFFLINE_POLICY.md`)**.
2. Explicit owner decision on `0.1.0` Core release (`P79_010_WAIVER_PROPOSAL.md` or airgap test).
3. Dedicated owner authorization for **Track S** implementation phase (confirming whether to build Zero-Admin AppContainer Broker alone first, or AppContainer + optional Admin WFP helper).
4. Access to a **snapshot-capable Windows 10 `10.0.19045` (and ideally Windows 11) test VM** for safe real-network, ETW, airgap, and forced-kill testing without modifying the developer's daily OS networking state.
5. Explicit decision confirming **Phase 8 (Optional Local AI)** remains separate and deferred until authorized.
