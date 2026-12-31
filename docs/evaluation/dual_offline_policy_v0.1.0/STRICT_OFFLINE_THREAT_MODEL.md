# Kerno Strict Offline Threat Model (`Level 2`)

**Document ID:** `STRICT_OFFLINE_THREAT_MODEL`  
**Policy Version:** `0.1.0`  
**Scope:** Threat analysis for future **Level 2 — Kerno Strict Offline** (Desktop + CLI, with primary focus on Windows 10 `10.0.19045`+ and architectural notes for Linux/macOS).  
**Status:** Design-phase threat model — **controls listed as `FUTURE` are not yet implemented.**

---

## 1. Security Objective & Trust Boundaries

**Objective:** Under **Level 2 — Kerno Strict Offline**, prevent **all** external network egress (outbound initiation and covert/alternate-protocol exfiltration) from the complete Kerno application process tree — including Kerno-owned binaries, third-party WebView runtimes, utility/child processes, and optional local AI runtimes — while preserving local loopback IPC required by Tauri/WebView2.

### Trust Boundaries
1. **TB-1 — Frontend / WebView2 Renderer (Untrusted for Security Decisions):** React/TypeScript UI cannot grant network permissions, bypass `command-security`, or self-report `STRICT_OFFLINE_ACTIVE`.
2. **TB-2 — Third-Party WebView Runtime (`msedgewebview2.exe` & Subprocesses):** Outside Kerno's Rust binary; contains full Chromium network stack (`NetworkService`, Crashpad, GPU/Utility/Renderer). Capable of initiating unsolicited egress on first run or Evergreen updates.
3. **TB-3 — Rust Application Core (`kerno.exe`, `kerno-desktop.exe`, `command-security`):** Authoritative policy engine; currently imports zero Windows networking DLLs, but must remain protected against future dependency regressions and child-process spawning bypasses.
4. **TB-4 — Spawned Child OS Tools & Optional Local AI Runtime:** Trusted-action execution (e.g., `app.install` invoking `winget`/`choco`, `app.open` launching browsers, or future `llama-cli`) can reach the network unless explicitly gated by `command-security` or isolated at the OS level.
5. **TB-5 — OS Network & Name Resolution Services (`svchost.exe` `Dnscache`, WinHTTP, Proxy/WPAD):** On Windows, process-initiated DNS lookups (`getaddrinfo` / `DnsQuery`) can be delegated over RPC/ALPC to the system `Dnscache` service, causing traffic to originate from `svchost.exe` rather than `kerno-desktop.exe`.

---

## 2. Threat Surface & Attack Vectors

| Threat ID | Vector / Surface | Affected Process(es) | Level 1 (`Core Offline`) Exposure | Level 2 (`Strict Offline`) Mitigation Required |
|---|---|---|---|---|
| **TH-NET-01** | Direct outbound TCP/TLS (IPv4 & IPv6) | `msedgewebview2.exe` `NetworkService`, future regressions in Rust/npm | **EXPOSED** — observed `150.171.22.17:443` (`config.edge.skype.com`, `login.live.com`) | OS-enforced outbound block (AppContainer w/o `internetClient` & `privateNetworkClientServer`, or WFP `FWPM_LAYER_ALE_AUTH_CONNECT_V4/V6`) allowing loopback only |
| **TH-NET-02** | Non-TCP egress: UDP, QUIC / HTTP/3 (`UDP/443`), WebRTC ICE/STUN/TURN, mDNS (`UDP/5353`), LLMNR (`UDP/5355`), SSDP (`UDP/1900`), raw sockets, ICMP | `msedgewebview2.exe` & children | **EXPOSED** — Chromium supports QUIC/UDP and WebRTC natively | OS-enforced protocol-agnostic outbound denial (AppContainer blocks TCP+UDP+raw; WFP blocks all IP protocols except loopback) + `--disable-quic` / WebRTC policy defense-in-depth |
| **TH-DNS-01** | DNS resolution via **Windows `Dnscache` RPC proxy** (`svchost.exe`) | `msedgewebview2.exe` → ALPC → `Dnscache` | **EXPOSED** — observed DNS cache additions (`config.edge.skype.com`, `c.pki.goog`, `clientservices.googleapis.com`, `ctldl.windowsupdate.com`, `x1.c.lencr.org`, `x2.c.lencr.org`, `ye.c.lencr.org`) | AppContainer zero-network token blocks DNS client resolution at OS boundary, **OR** WFP + `--host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE localhost"`. **Must verify via DNS ETW / cache observation** (blocking UDP/53 on process PID alone is insufficient!) |
| **TH-DNS-02** | Encrypted / alternate DNS: DoH (`TCP/443`, `UDP/443`), DoT (`TCP/853`), hardcoded DNS servers | `msedgewebview2.exe` | **EXPOSED** | OS-enforced outbound TCP/UDP block + disable Chromium built-in async DNS/DoH |
| **TH-WV2-01** | Background Chromium services: Crashpad uploads, component/CRL/OCSP updates, Safe Browsing, metrics, sign-in/edge config checks | `msedgewebview2.exe` (`NetworkService`, `crashpad_handler`) | **EXPOSED** — confirmed `WEBVIEW2_RUNTIME_INITIATED` | OS-enforced process-tree isolation **plus** Chromium hardening flags (`--disable-background-networking`, `--disable-component-update`, `--disable-sync`, `--disable-domain-reliability`) |
| **TH-WV2-02** | Evergreen WebView2 Runtime update introducing new endpoints or deprecating CLI flags | `msedgewebview2.exe` (future versions > `158.0.4370.33`) | **EXPOSED** | OS-level enforcement (not flag-dependent) + recording WebView2 version in qualification reports |
| **TH-DOM-01** | Remote navigation (`http://`, `https://`, `ws://`, `wss://`, custom URI schemes, `<a target="_blank">`, `window.open`, `meta refresh`) | WebView2 renderer | Partially mitigated (no external links in app UI, strict CSP) | Explicit Tauri `on_navigation` + `on_new_window` handlers denying all non-bundled origins + OS isolation |
| **TH-DOM-02** | Remote frontend resource loading (`<script>`, `<img>`, `<link>`, `@font-face`, `fetch`, `EventSource`, `ServiceWorker`, WebRTC) | WebView2 renderer | Mitigated by static CSP (`default-src 'self'`, `connect-src 'self' ipc: http://ipc.localhost`) + `0` external URLs | Keep CSP + add `WebResourceRequested` blocking + build-time static bundle verifier + OS isolation |
| **TH-IP-01** | Loopback vs LAN / link-local / `0.0.0.0` confusion (`localhost` bypass, RFC1918 `10.0.0.0/8`, `192.168.0.0/16`, `172.16.0.0/12`, `169.254.0.0/16`, IPv6 `::`, `fe80::`, `fc00::`) | Any process | Mitigated for Kerno (no net DLLs); **not** for WebView2 | Allowlist strictly `127.0.0.1` / `::1` loopback only where required for Tauri IPC (`http://ipc.localhost` / broker pipe); block LAN, link-local, multicast, and public ranges |
| **TH-CHD-01** | Child-process escape via WebView2 spawning helper processes outside isolation | `msedgewebview2.exe` children | **EXPOSED** | Process-tree inheritance via AppContainer security capabilities + Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) / WFP subtree enforcement |
| **TH-CHD-02** | Registered Kerno actions triggering indirect network access (e.g., `app.install` via `winget`/`choco`, `url.open`, `app.open` launching a browser) | `command-executor` child spawns | Allowed under Core Offline subject to normal user approval | **`command-security` Strict Offline policy gate:** explicitly **deny** network-requiring registered actions (e.g., package downloads, external URL opens) when `StrictOffline` is requested/active, with clear bilingual explanation |
| **TH-LLM-01** | Optional Local AI (`Phase 8`) downloading models, calling remote inference APIs, or falling back to cloud LLM | `command-llm` / future `llama-cli` | Blocked by architecture (`LocalLlmBoundary`, no cloud fallback) | Require local-file-only verified `.gguf` inside Strict Offline boundary; spawn `llama-cli` without network capability (AppContainer/WFP) |
| **TH-DEP-01** | Transitive network crate regression (note: `reqwest 0.13.5` and `hyper 1.13.1` are currently transitive under `tauri 2.13.1`) or accidental `tauri-plugin-updater` / `tauri-plugin-http` addition | Build / `kerno-desktop.exe` | Audited (`0` direct imports, `0` net DLLs imported) | Automated CI/audit check verifying PE import table (`ws2_32.dll`, `winhttp.dll`, `wininet.dll` absent from Core) + `Cargo.lock` & Tauri capability allowlist check |
| **TH-UI-01** | Misleading UI indicator claiming `STRICT_OFFLINE_ACTIVE` when isolation failed, is unverified, or degraded to Level 1 | React UI / IPC | Mitigated minimally (only says `"Offline-First"`, never `"Strict"`) | Authoritative Rust-computed `OfflineVerificationState` enum; fail-closed UI never renders active badge unless Rust verification passes |
| **TH-FAIL-01** | Silent degradation from Strict Offline to Core Offline when admin rights, WFP service (`mpssvc`), or AppContainer setup fail | Startup / `command-app` | N/A (`StrictOffline` not implemented) | **Mandatory fail-closed:** enter `STRICT_OFFLINE_FAILED` or `STRICT_OFFLINE_UNAVAILABLE`; never silently drop to `OFFLINE_CORE_ACTIVE` when user requested `StrictOffline` |
| **TH-PRIV-01** | Unauthorized privilege escalation or leaving persistent system-wide firewall rules behind on crash/exit | Future Windows WFP / Firewall helper | N/A | Zero-admin preferred (AppContainer); if WFP helper used, require `FWPM_SESSION_FLAG_DYNAMIC` (kernel auto-removes filters on process crash/close) and never modify global `msedgewebview2.exe` rules |
| **TH-DEV-01** | Debug/DevTools remote debugging ports (`--remote-debugging-port`, `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` env var tampering) | `kerno-desktop.exe` | Production release uses embedded `dist/`, not `localhost:1420` | In Strict Offline, sanitize/override `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` and verify no external DevTools listener is bound |

---

## 3. Residual Risk Principles

1. **No Single-Endpoint Blocklist:** Blocking only `config.edge.skype.com` or `login.live.com` fails this threat model immediately and is **prohibited**.
2. **Encrypted Payload Caveat:** Strict Offline prevents *connections* and *DNS lookups* at the OS boundary; it does not rely on TLS decryption.
3. **Physical / Kernel Compromise Out of Scope:** Local Administrator/SYSTEM malware, compromised OS kernels, or hardware DMA attacks are outside application-level Strict Offline threat boundaries.
4. **Separate OS Qualification Required:** Threat mitigations designed for Windows 10 `10.0.19045`+ do **not** transfer automatically to Linux or macOS.
