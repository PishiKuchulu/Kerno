# Kerno Strict Offline Technical Design (`Level 2`)

**Document ID:** `STRICT_OFFLINE_TECHNICAL_DESIGN`  
**Policy Version:** `0.1.0`  
**Status:** **Implementation-Ready Design Specification — NOT IMPLEMENTED**  
**Scope:** Authoritative offline policy architecture (all components) + technical evaluation and comparison of 10 Windows/Desktop/CLI isolation mechanisms + recommended layered target architecture.  
**No OS configuration, Rust code, or frontend code is changed by this document.**

---

## Part A — Single Authoritative Offline Policy Model

### 1. Audit of Existing Offline Representation across All 11 Components

| Component | Current Verified State | Gap for Dual-Level Policy (`Option C`) |
|---|---|---|
| **1. Rust Core config** (`crates/command-config/src/lib.rs`) | `GeneralConfig::offline_only: bool` (default `true`); `IntelligenceConfig::enable_local_llm_fallback: bool` (default `true` for *local* LLM) | Single boolean conflates *requested policy intent* with *verified OS isolation* |
| **2. Core domain model** (`crates/command-core/src/model.rs`) | `OperatingConfiguration::{KernoCore, KernoAiEnabled}`; `ModelRuntimeState` | No `OfflinePolicyLevel` or `OfflineVerificationState` type exists yet |
| **3. App & IPC projections** (`crates/command-app/src/lib.rs`, `desktop_api.rs`) | `DoctorReport { offline_only: bool }`; `CoreReadinessDto { offline_ready: bool }`; `HomeSnapshotDto` | Reports configured boolean directly as `offline_ready`, with no distinction between Level 1 Core Offline and verified Level 2 Strict Offline |
| **4. CLI** (`apps/command-cli`) | `kerno.exe` imports `0` network DLLs; `doctor` prints `offline_only: true` | Needs future read-only display of `offline_policy_level` and `offline_verification_state` + `--strict-offline` opt-in policy check |
| **5. Tauri capabilities** (`apps/command-desktop/src-tauri/capabilities/default.json`) | Least-privilege: `["core:default", "dialog:allow-open"]` — NO shell, NO unrestricted FS, NO HTTP | Strong baseline; enforce via CI allowlist check so `tauri-plugin-http` / `tauri-plugin-updater` / `tauri-plugin-shell` cannot be added silently |
| **6. WebView2 initialization** (`apps/command-desktop/src-tauri/src/lib.rs`, `tauri.conf.json`) | Default OS-hosted Edge WebView2 (`158.0.4370.33`); no custom `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, no `on_navigation` / `on_new_window` filter, no AppContainer/WFP wrapper | **Primary Level 2 gap:** child `msedgewebview2.exe` `NetworkService` initiates first-run Microsoft TLS connections |
| **7. Frontend resource loading** (`apps/command-desktop/dist/`, `tauri.conf.json`) | Embedded local assets only (`0` external URLs); CSP `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost` | Strong baseline; add build-time static verifier checking zero remote URLs in `dist/` |
| **8. Navigation restrictions** (`tauri.conf.json`, `App.tsx`) | No external links in UI; CSP restricts fetches; no explicit Tauri `on_navigation` / `on_new_window` Rust hook yet | Add Rust-side `on_navigation` and `on_new_window` hard-deny for all non-bundled origins |
| **9. Local model loading** (`crates/command-llm`, `models/manifest/`) | `LocalLlmBoundary` validates local `.gguf` + SHA-256 only; `GGUF = 0` in Core | Future Phase 8 must explicitly forbid URL/remote GGUF paths and run `llama-cli` inside the active isolation boundary |
| **10. Local storage & databases** (`crates/command-storage`) | Offline SQLite audit & lifecycle store (bundled SQLite, local filesystem only) | Fully offline; no sync or network code; keep DB path ACL-compatible if WebView2 moves to AppContainer |
| **11. Network-related dependencies & packaging** (`Cargo.lock`, `release/`) | `kerno.exe` & `kerno-desktop.exe` import `0` net DLLs (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `wsock32.dll` absent); `has_updater_crate = false`; `reqwest 0.13.5` / `hyper 1.13.1` are transitive under `tauri 2.13.1` only | Add automated PE import-table & `Cargo.lock` drift check in release audit. Note: `discover_package_managers()` spawns `winget.exe` read-only for local availability probing — under Strict Offline, ensure only local detection (or skip network-capable probing) occurs |

---

### 2. Authoritative Future Rust Policy Model (Single Source of Truth)

All offline policy semantics MUST be owned **exclusively** in Rust (`command-core`, `command-config`, `command-security`, `command-platform`) — never duplicated in TypeScript or enforced only by UI state:

```rust
// Proposed future contract in crates/command-core (NOT implemented yet)

/// Requested policy intent (configured in TOML / CLI flag / owner policy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfflinePolicyLevel {
    /// Level 1 (default): Kerno-owned code makes zero outbound calls;
    /// third-party OS runtimes (WebView2) are NOT guaranteed isolated.
    CoreOffline,
    /// Level 2 (explicit opt-in): OS-enforced, programmatically verified
    /// isolation across the entire relevant process tree. Fails closed.
    StrictOffline,
}

/// Authoritative runtime-verified effective state computed by Rust Core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfflineVerificationState {
    OfflineCoreActive,
    StrictOfflinePending,
    StrictOfflineActive,
    StrictOfflineFailed,
    StrictOfflineUnavailable,
}

/// Structured read-only snapshot projected to DoctorReport, DiagnosticsSnapshotDto,
/// HomeSnapshotDto, and CLI output. Frontend MUST treat this as strictly read-only.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineStatusReport {
    pub requested_level: OfflinePolicyLevel,
    pub verification_state: OfflineVerificationState,
    pub isolation_mechanism: Option<String>,
    pub process_tree_isolated: bool,
    pub canary_probe_passed: Option<bool>,
    pub third_party_runtime_isolated: bool,
    pub requires_elevation: bool,
    pub platform_supported: bool,
    pub last_verified_at: Option<String>,
    pub diagnostic_code: Option<String>,
    pub diagnostic_message: LocalizedText,
}
```

#### Backward-Compatibility & Anti-Duplication Invariants
- `GeneralConfig::offline_only: bool` remains accepted on TOML load for backward compatibility, mapping to `OfflinePolicyLevel::CoreOffline` by default (never silently promoted to `StrictOfflineActive`).
- `command-security` reads `OfflineStatusReport` directly:
  - Under `StrictOfflineActive` or `StrictOfflinePending`, `command-security` **denies** registered actions that inherently require external networking (e.g., `app.install` remote package fetch, external URL open).
  - Under `StrictOfflineFailed` when `requested_level == StrictOffline`, the app **fails closed** (blocks WebView launch / execution depending on fail-closed contract — NEVER silently drops to `CoreOffline`).
- `DesktopIpcBridge` exposes `OfflineStatusReport` read-only; no IPC command lets the frontend assert or override `verification_state`.

---

## Part B — Evaluation & Comparison of All 10 Required Isolation Mechanisms

| # | Mechanism | Required Privileges | Win10 `10.0.19045`+ Compat | Security Limitations | Failure Modes | Admin Rights Required? | Programmatically Verifiable? | New Runtime Dependency? |
|---|---|---|---|---|---|---|---|---|
| **1A** | **Windows AppContainer (Zero-Network-Capability Token) — Two-Process Broker Split** *(UI WebView2 inside AppContainer w/o `internetClient` / `privateNetworkClientServer`; Rust Core Broker outside via named pipe / loopback)* | Standard user | **Yes** (Windows 8+, 10 `19045`, 11) | Requires explicit ACL grants on `EBWebView` user-data-dir & WebView2 binary read access; must verify WebView2 `158+` works stably without `internetClient`; does **not** isolate actions explicitly executed by the outside Core broker unless broker enforces `command-security` gating | ACL mismatch causes WebView2 launch failure (`HRESULT` error) → fail closed to `STRICT_OFFLINE_FAILED`; future WebView2 Evergreen changes could add AppContainer quirks | **No** | **Yes** — inspect process token (`GetTokenInformation(TokenIsAppContainer)` + `TokenCapabilities` confirming zero network SIDs) + active canary connect failure | **No** (Win32 APIs via existing `windows-sys` / OS `userenv.dll` + `advapi32.dll`) |
| **1B** | **Windows Restricted Token / Single-Process AppContainer** *(entire `kerno-desktop.exe` inside AppContainer)* | Standard user | **Yes** (Win10 `19045`+) | **Breaks Kerno Core's primary job:** blocks arbitrary user-approved file management, SQLite outside package dir, and trusted OS actions | Severe UX breakage / false failures on legitimate local commands | **No** | **Yes** | **No** |
| **2A** | **Windows Filtering Platform (`WFP`) Dynamic Session Filters** (`FWPM_LAYER_ALE_AUTH_CONNECT_V4/V6`, `FWPM_SESSION_FLAG_DYNAMIC`, scoped to process tree / AppID / token, loopback allowed) | **Administrator** (or dedicated privileged helper service) | **Yes** (Win7+, 10 `19045`, 11) | Requires privileged setup/helper; `Dnscache` RPC lookup quirk means AppID filter alone may not stop `svchost.exe` DNS resolution unless combined with AppContainer or WebView2 DNS flags | Base Filtering Engine (`BFE`) stopped/corrupt; missing elevation → `ERROR_ACCESS_DENIED`; process spawns outside tagged tree before filter binds (**must** create suspended → bind → resume) | **Yes** | **Yes** — enumerate session filter IDs via `FwpmFilterEnum0` + live canary connect failure + ETW check | **No** (OS `fwpuclnt.dll`; optional small helper binary if non-elevated GUI communicates with privileged service) |
| **2B** | **Windows Defender Firewall Rules (`INetFwPolicy2` / `netsh advfirewall`)** | **Administrator** | **Yes** (Win10 `19045`+, 11) | **Critical flaw for shared WebView2:** rule blocking global `msedgewebview2.exe` breaks **all other** WebView2 apps on the host! Does not cleanly express per-process-tree ephemeral isolation; persistent rules risk leaking after crash; `mpssvc` can be disabled by admin/GPO | Firewall service disabled; third-party AV/firewall replaces Defender Firewall and ignores `INetFwPolicy2`; rules orphaned on `SIGKILL`/crash | **Yes** | **Partial** — can query rule presence, cannot verify third-party firewall overrides or `Dnscache` bypass reliably | **No** (COM `HNetCfg.FwPolicy2`) |
| **3** | **WebView2 Network Request Restrictions** (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`: `--disable-background-networking`, `--disable-component-update`, `--disable-domain-reliability`, `--disable-sync`, `--metrics-recording-only`, `--disable-quic`, `--host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE localhost"`; `WebResourceRequested` filter) | Standard user | **Yes** (with WebView2 Runtime `158.0.4370.33`) | **NON-AUTHORITATIVE ALONE:** Chromium internal services (`NetworkService`, Crashpad, CRL/OCSP, Evergreen updates) may bypass flags or change flags across releases; env var can be tampered with unless overridden in code | Ignored flags after Evergreen update; syntax error silently ignored by Chromium | **No** | **Partial** — can confirm env/args passed, **cannot** prove zero OS-level egress without external observation | **No** |
| **4** | **Remote Navigation Prevention** (Tauri `WebviewWindowBuilder::on_navigation` + `on_new_window` returning `false` for non-bundled origins/schemes) | Standard user | **Yes** | Blocks renderer navigation only; does **NOT** stop Chromium `NetworkService`, DNS prefetch, or background telemetry | Unhandled custom scheme or popup if handler omitted | **No** | **Yes** (automated integration test attempting `window.location` / `window.open` / `<a href>`) | **No** (built into Tauri 2) |
| **5** | **Local-Only Frontend Resource Loading** (embedded Tauri custom protocol + strict CSP `default-src 'self'; connect-src 'self' ipc: http://ipc.localhost` + build-time static URL scan) | Standard user | **Yes** | Protects DOM/JS origins only; does **NOT** constrain WebView2 Runtime internals | Accidentally relaxed CSP (`'unsafe-inline'` or wildcard `https:`) or added CDN asset | **No** | **Yes** (static scan of `dist/` + CSP test + runtime check) | **No** |
| **6** | **DNS & Non-TCP Outbound Control** (AppContainer network-cap omission OR WFP blocking IPv4/IPv6 TCP+UDP+ICMP+raw+`UDP/53`+`TCP/53`+`TCP/853`+`UDP/443` QUIC + loopback allowlist `127.0.0.1`/`::1` only) | Same as host mechanism (`No` for AppContainer; `Yes` for WFP) | **Yes** | Windows **`Dnscache` (`svchost.exe`) ALPC proxy** bypasses naive PID-scoped `UDP/53` blocks; must verify DNS client ETW/cache directly | IPv6 link-local/teredo leak if only IPv4 filtered; WebRTC STUN/ICE UDP leak | Depends on mechanism (1A: **No**, 2A: **Yes**) | **Yes** (real ETW `Microsoft-Windows-DNS-Client` + `Microsoft-Windows-TCPIP` + UDP/TCP canary) | **No** |
| **7** | **Child-Process Inheritance & Isolation** (Windows **Job Object** `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` + inherited AppContainer token + `command-security` blocking network-using registered actions) | Standard user | **Yes** (Win10 `19045`+) | **Job Object alone is NOT a network filter** — it manages lifecycle, exit, and PID tree attribution only; must pair with AppContainer/WFP | Breakaway child if `JOB_OBJECT_LIMIT_BREAKAWAY_OK` not denied; orphaned `msedgewebview2.exe` if Job handle dropped without kill-on-close | **No** | **Yes** (`QueryInformationJobObject` + `IsProcessInJob` + active child tree enum) | **No** (Win32 kernel API) |
| **8** | **Isolation Verification & Health Checks** (Pre-flight OS token/filter inspection + non-routable loopback-exempt **canary socket probe** verifying OS returns `WSAEACCES`/`WSAENETUNREACH` without touching the internet + periodic heartbeat) | Same as isolated process | **Yes** | Canary probe inside Core doesn't prove WebView2 isolation unless probe runs **inside** the same AppContainer/WFP context as WebView2 | Probe falsely passing on an actually-offline host (must inspect OS policy **AND** probe — **never** rely on probe timeout alone!) | **No** | **Yes** (self-verifying by design) | **No** |
| **9** | **Fail-Closed Behavior** (Strict state transition: `StrictOffline` request → `STRICT_OFFLINE_PENDING` → only if checks pass → `STRICT_OFFLINE_ACTIVE`; ANY failure → `STRICT_OFFLINE_FAILED` or `STRICT_OFFLINE_UNAVAILABLE`; never silently fall back to Level 1) | Standard user | **Yes** | Must handle partial startup failure without leaving WebView2 running unprotected or leaving WFP filters leaked | Race condition spawning WebView2 before isolation binds (mitigated by `CREATE_SUSPENDED` → attach Job/AppContainer/WFP → resume) | **No** | **Yes** (fault-injection tests simulating missing ACL/elevation/BFE) | **No** |
| **10** | **User Permissions & Administrator UX** (Two explicit tiers: Tier A zero-admin AppContainer broker; Tier B optional elevated WFP enterprise mode with explicit UAC prompt — never silent elevation) | Tier A: standard user; Tier B: explicit UAC Admin | **Yes** | Users on locked-down enterprise hosts may lack rights to run Tier B or ACL-modify restricted folders; must surface clear `STRICT_OFFLINE_UNAVAILABLE` explanation | Silent retry loops or misleading elevation prompts | Tier A: **No**; Tier B: **Yes (explicit user consent only)** | **Yes** (check token elevation & capability probe cleanly before starting) | **No** |

---

## Part C — Recommended Target Architecture for Windows (Future Implementation)

Do **NOT** implement a single-layer fix or a global `msedgewebview2.exe` firewall rule. The recommended architecture for a **separately approved future Strict Offline phase** combines **3 defense-in-depth layers**:

1. **Layer 1 — Authoritative Rust Policy & Action Gate (All Modes, Zero Admin):**
   - Introduce `OfflinePolicyLevel`, `OfflineVerificationState`, and `OfflineStatusReport` in `command-core` / `command-config` / `command-security`.
   - Maintain **zero** network DLL imports in `kerno.exe` and the Core broker (enforced by CI PE import audit).
   - Gate network-requiring actions (`app.install`, external URL open, remote model fetch) behind `command-security` deny-by-default rules whenever `StrictOffline` is requested or active.
   - Ensure `discover_package_managers()` in Strict Offline performs purely local binary presence checks (or skips probing external tools that trigger side effects).
2. **Layer 2 — Tauri & WebView2 Hardening (Defense-in-Depth, Zero Admin):**
   - Keep strict CSP, zero external URLs, build-time `dist/` scanner, least-privilege Tauri capability allowlist.
   - Add Rust-side `on_navigation` and `on_new_window` hard-deny handlers.
   - Override (not append blindly to untrusted env) `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` with background-networking/telemetry/QUIC/host-resolver hardening flags, and attach `WebResourceRequested` local-origin allowlist.
3. **Layer 3 — OS-Enforced Process-Tree Isolation + Verification (Authoritative):**
   - **Primary Recommended Consumer Mechanism (Zero Admin):** **Two-Process AppContainer Architecture** — run the WebView2 UI process (and all its inherited `msedgewebview2.exe` children) inside a dedicated zero-network-capability Windows **AppContainer** bound to a **Job Object** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), communicating with the non-network-importing Rust Core broker over an ACL-scoped local named pipe / loopback IPC channel.
   - **Optional Enterprise/Full-Tree Complement (Admin Consent Required):** **WFP Dynamic Session Filters (`FWPM_SESSION_FLAG_DYNAMIC`)** managed only with explicit user UAC elevation, auto-cleaned by the kernel on process crash or exit, never modifying global `msedgewebview2.exe` Defender Firewall rules.
   - **Runtime Verifier:** Pre-flight token/capability/filter check **plus** in-sandbox non-routable canary socket check inside the isolated process context (verifying immediate OS refusal like `WSAEACCES`/`WSAENETUNREACH`, **not** relying on timeout!) before transitioning from `STRICT_OFFLINE_PENDING` to `STRICT_OFFLINE_ACTIVE`.

### Explicit Non-Recommended Approaches
- **Global `msedgewebview2.exe` Windows Firewall rule:** Rejected (breaks unrelated apps, fragile with third-party AV, risks orphan rules).
- **WebView2 CLI flags / CSP alone:** Rejected (cannot survive Evergreen drift or guarantee Chromium `NetworkService` / `Dnscache` isolation).
- **Single-process AppContainer wrapping all of `kerno-desktop.exe`:** Rejected (breaks Kerno's authorized local OS file/app management).
