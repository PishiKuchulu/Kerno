# Microsoft Edge WebView2 Runtime Policy (`Level 1` vs `Level 2`)

**Document ID:** `WEBVIEW2_RUNTIME_POLICY`  
**Policy Version:** `0.1.0`  
**Verified Host Runtime Version:** Microsoft Edge WebView2 Runtime `158.0.4370.33` on Windows 10 Pro `10.0.19045` x86_64  
**Primary Evidence:** [P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/P79_010_WEBVIEW2_NETWORK_ATTRIBUTION.md) & `RAW_LOGS/p79_remed_webview2_net.json`

---

## 1. Critical Component Distinction

Kerno Desktop on Windows relies on two distinct components that must **never** be conflated in documentation, security audits, or firewall policies:

| Component | Location / Distribution | Size / Version | Owner | Network Capability |
|---|---|---|---|---|
| **`WebView2Loader.dll`** | Bundled alongside `kerno-desktop.exe` in `release/windows/` (`160,880` B, SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5`) | Application-side loader library | Microsoft (redistributed stub used by Tauri/`wry`) | **Not** the browser engine; locates and loads the OS-installed WebView2 Runtime |
| **Microsoft Edge WebView2 Runtime** (`msedgewebview2.exe`) | Installed separately by OS/Microsoft at `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.33\msedgewebview2.exe` | OS-managed Chromium Evergreen Runtime (`158.0.4370.33`) | Microsoft (third-party OS component outside Kerno's build) | **Full Chromium `NetworkService` stack** (TCP/TLS, UDP/QUIC, DNS/DoH, CRL/OCSP, Microsoft first-run config endpoints) |

**Consequence:** Even when `kerno.exe` and `kerno-desktop.exe` import **zero** Windows networking DLLs (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `wsock32.dll` all absent) and enforce a strict CSP (`connect-src 'self' ipc: http://ipc.localhost`), spawning `msedgewebview2.exe` introduces an external OS-hosted Chromium process tree capable of initiating background network requests unless constrained by OS-level isolation.

---

## 2. Verified Phase 7.9 Attribution Evidence

Evidence-based classification from Phase 7.9 Remediation: **`WEBVIEW2_RUNTIME_INITIATED`**.

### 2.1 Multi-Profile Runtime Observations (`RAW_LOGS/p79_remed_webview2_net.json`)

| Session | Root `kerno-desktop.exe` PID | Root Remote TCP Conns | Child `msedgewebview2.exe` Remote TCP Conns | UI Ready (ms) | New Host DNS Cache Entries |
|---|---:|---:|---:|---:|---|
| **`Profile1_FirstRun`** | `9844` | **`0`** | **`1`** | `495` | `config.edge.skype.com` |
| **`Profile1_SecondRun_Relaunch`** | `11564` | **`0`** | **`0`** | `1414` | `[]` |
| **`Profile2_FirstRun`** | `8864` | **`0`** | **`0`** *(within 18s window)* | `3884` | `c.pki.goog`, `clientservices.googleapis.com`, `ctldl.windowsupdate.com`, `x1.c.lencr.org`, `x2.c.lencr.org`, `ye.c.lencr.org` |

### 2.2 Exact Attribution of Observed Remote Connections
1. **Phase 7.9 Remediation (`Profile1_FirstRun`):**
   - **Initiating Process:** `msedgewebview2.exe` PID `2648` (**NOT** `kerno-desktop.exe` PID `9844`)
   - **Command Line:** `"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.33\msedgewebview2.exe" --type=utility --utility-sub-type=network.mojom.NetworkService --lang=en-US --service-sandbox-type=none --noerrdialogs --user-data-dir="..."`
   - **Remote Endpoint:** `150.171.22.17:443` (`Established`, Microsoft IP range; concurrent DNS `config.edge.skype.com`, `t = 495 ms`, `post_ui_ready`).
   - **Recurrence on Relaunch:** Did **not** recur on `Profile1_SecondRun_Relaunch` (`0` remote TCP, `0` new DNS entries).
2. **Earlier Phase 7.9 Audit Run 1 (`docs/evaluation/phase_7_9_release_readiness_v0.1.0/`):**
   - **Initiating Process:** `msedgewebview2.exe` PID `2164` → `150.171.22.17:443` (concurrent DNS `login.live.com`).

### 2.3 Static Attribution Proof (Kerno Application Layer)
- **Zero** external URLs in `apps/command-desktop/dist/assets/*`, `apps/command-desktop/src/**/*.ts`, and `**/*.tsx`.
- Strict CSP in `apps/command-desktop/src-tauri/tauri.conf.json`: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`.
- **Zero** updater crates (`has_updater_crate = false`).
- **Zero** direct HTTP client crates in Kerno workspace crates (`reqwest 0.13.5` / `hyper 1.13.1` exist in `Cargo.lock` solely as transitive dependencies of `tauri 2.13.1`).
- **Data Transmission Caveat:** No evidence indicates Kerno prompts, SQLite history, or user files were transmitted; however, **encrypted TLS payloads were not decrypted or captured** — so audits must report this accurately rather than asserting cryptographic payload inspection occurred.

---

## 3. Policy by Offline Level

### 3.1 Level 1 — Kerno Core Offline (Disclosure Policy)
- **Accepted boundary (subject to owner waiver for `P79-010`):** Kerno does **not** alter host OS networking or wrap `msedgewebview2.exe` in an OS firewall/AppContainer at Level 1.
- **Mandatory user-facing disclosure** (in `README.md`, `RELEASE_NOTES.md`, `docs/INSTALLATION.md`, and future UI Settings/Diagnostics):
  - Kerno-owned code makes zero external network calls and requires no cloud services.
  - On Windows, the OS-installed Microsoft Edge WebView2 Runtime may initiate background first-run Microsoft network checks (such as `config.edge.skype.com` or `login.live.com`) when a fresh WebView2 profile starts on an internet-connected machine.
  - Kerno Core Offline does **not** guarantee full process-tree network isolation.
- **Forbidden action:** Never block global `msedgewebview2.exe` system-wide on a user's machine in documentation or install instructions as a "quick fix" without warning that it breaks unrelated WebView2 applications.

### 3.2 Level 2 — Kerno Strict Offline (Containment Policy, Future)
To satisfy **Level 2 (Strict Offline)**, WebView2 **MUST** be contained by layered controls:

1. **Non-Authoritative Defense-in-Depth (Chromium Flags & Hooks):**
   - `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` hardening (`--disable-background-networking`, `--disable-component-update`, `--disable-domain-reliability`, `--disable-sync`, `--metrics-recording-only`, `--host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE localhost"`).
   - `WebResourceRequested` interception denying all non-bundled origins.
   - Tauri `on_navigation` and `on_new_window` returning `false` for all external origins/schemes.
   - Strict CSP + zero remote resources.
   - **Governance Rule:** These browser-layer flags **MUST NOT** be accepted alone as proof of Strict Offline compliance, because Chromium internal services (`NetworkService`, Crashpad, CRL/OCSP, QUIC/UDP, WebRTC, or future Evergreen updates) can change behavior or bypass DOM hooks.
2. **Authoritative OS-Level Containment (Required):**
   - Zero-network-capability Windows **AppContainer** isolating the WebView2 process tree (preferred non-admin two-process architecture), **and/or**
   - **Windows Filtering Platform (WFP)** dynamic session filters blocking outbound TCP/UDP/DNS/QUIC for the scoped Kerno + WebView2 process tree (enterprise/admin tier).
   - Verified programmatically at runtime via canary probe + OS state inspection before `STRICT_OFFLINE_ACTIVE` may be emitted.
3. **Evergreen Update Drift Risk:**
   - Because Microsoft Edge WebView2 Runtime is an Evergreen auto-updating OS component, Chromium flags and background endpoint behavior can change across runtime versions (e.g., after `158.0.4370.33`). OS-level enforcement mitigates version drift; Strict Offline qualification tests must record the exact WebView2 Runtime version tested and re-verify on major runtime changes.

---

## 4. Non-Windows WebView Analogues (Future Qualification Note)
- **Linux (`WebKitGTK`):** Separate OS package with its own networking stack; requires native Linux namespace/firewall qualification (see [PLATFORM_QUALIFICATION_PLAN.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/PLATFORM_QUALIFICATION_PLAN.md)).
- **macOS (`WKWebView`):** Separate OS framework with `WebKit.Networking` helper process; requires native macOS sandbox/network filter qualification.
