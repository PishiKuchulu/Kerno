# Kerno Strict Offline Acceptance Matrix (`Level 2` — Future Qualification)

**Document ID:** `STRICT_OFFLINE_ACCEPTANCE_MATRIX`  
**Policy Version:** `0.1.0`  
**Status:** **Qualification Standard — NOT YET EXECUTED (`Strict Offline` is `NOT_IMPLEMENTED`).**  
**Mandatory Testing Rule:** Every behavioral and isolation criterion below MUST be verified through **real release binary execution and real OS-level network observation** (ETW, packet capture, socket enumeration, DNS logs, real clean profiles). **Mocks, stubs, and config-flag unit tests are strictly prohibited as substitutes for OS-level isolation tests.**

---

## 1. Core Acceptance Criteria (`SO-001` through `SO-018`)

| Gate ID | Criterion | Measurable Pass Threshold | Required Real-World Verification Method | Win | Linux | macOS |
|---|---|---|---|---|---|---|
| **`SO-001`** | No outbound TCP/IPv4 or TCP/IPv6 connections from Kerno-owned processes | `0` outbound remote TCP connections (`SYN` or `Established`) across CLI & Desktop sessions | Real Release binaries + ETW `Microsoft-Windows-TCPIP` / `Get-NetTCPConnection` (or `ss`/`netstat` on Linux, `lsof`/packet capture on macOS) + loopback-only check | Req | Req | Req |
| **`SO-002`** | No outbound TCP/IPv4 or TCP/IPv6 connections from WebView2 / WebView runtime or ANY child process | `0` outbound remote TCP connections across entire PID tree (including `NetworkService`, `crashpad_handler`, Utility, Renderer, GPU) | Full PID-tree snapshot + ETW/packet capture during fresh-profile first run (≥ 60s window covering post-UI-ready background checks) & relaunch | Req | Req | Req |
| **`SO-003`** | No outbound UDP, QUIC (`UDP/443`), WebRTC ICE, mDNS/LLMNR/SSDP, ICMP, or raw-socket egress | `0` non-loopback UDP/QUIC/ICMP/raw packets from PID tree | Packet capture (e.g., `pktmon` / Wireshark / `tcpdump`) + active test attempting UDP/QUIC/WebRTC inside test harness build | Req | Req | Req |
| **`SO-004`** | No new external DNS entries (including via Windows `Dnscache` / `svchost.exe`, DoH, DoT) | `0` new external DNS queries attributable to Kerno or WebView2 PID tree | Flush/snapshot DNS cache + ETW `Microsoft-Windows-DNS-Client` (captures `Dnscache` delegated lookups!) + packet capture on ports `53`/`853`/`443` | Req | Req | Req |
| **`SO-005`** | No external navigation (`http://`, `https://`, `ws://`, `wss://`, `window.open`, custom schemes) | `100%` of injected external navigation attempts blocked in both renderer & Rust handler (`0` external requests) | Real Tauri Release test harness injecting navigation, popup, `<a target="_blank">`, and redirect attempts | Req | Req | Req |
| **`SO-006`** | No remote frontend resources (`<script>`, `<img>`, `<link>`, `@font-face`, `fetch`, `EventSource`, `ServiceWorker`) | `0` remote URLs in `dist/` + `100%` of injected remote resource loads blocked by CSP & WebView hook & OS boundary | Static bundle scan + runtime injection verification + network capture | Req | Req | Req |
| **`SO-007`** | No cloud AI fallback or remote model download | `0` outbound calls under missing/invalid/corrupt GGUF and `KernoAiEnabled` tests; returns clear local error | Run CLI & Desktop in Strict Offline with missing/invalid model path & mock local endpoint check verifying `0` remote connection attempts | Req | Req | Req |
| **`SO-008`** | Network-independent startup & full Core functionality | Clean startup < defined timeout, `100%` of local Core commands pass both with **live NIC + Strict isolation** and with **NIC disconnected** | Execute Core test suite under live-NIC Strict Offline AND true OS-level airgap (NIC disabled / isolated VM) | Req | Req | Req |
| **`SO-009`** | No silent degradation from Strict Offline to Core Offline | `0` instances of falling back to `OFFLINE_CORE_ACTIVE` when `StrictOffline` was requested | Fault-injection tests: break AppContainer ACL / deny elevation / stop BFE → verify `STRICT_OFFLINE_FAILED`, never `OFFLINE_CORE_ACTIVE` | Req | Req | Req |
| **`SO-010`** | No unauthorized privilege escalation or orphaned OS rules | Zero silent UAC escalation; `0` persistent firewall/WFP rules remaining after clean exit **and** after forced `SIGKILL`/terminate | Inspect Windows Firewall & WFP filter table before launch, during active run, after clean exit, and after forced process kill | Req | Req | Req |
| **`SO-011`** | Correct fail-closed behavior when isolation is unavailable | Always reports `STRICT_OFFLINE_FAILED` or `STRICT_OFFLINE_UNAVAILABLE` with exact diagnostic code; refuses unprotected Strict execution | Test in unprivileged/unsupported/fault-injected environments | Req | Req | Req |
| **`SO-012`** | Parity across **fresh profiles** and **subsequent launches** | `0` external TCP/UDP/DNS across `>= 3` distinct fresh profiles (`FirstRun`) AND `>= 3` relaunches (`SecondRun`) | Multi-profile automated runner using isolated `%TEMP%` user-data dirs (like Phase 7.9 Remediation script, extended with packet/ETW capture) | Req | Req | Req |
| **`SO-013`** | CLI and Desktop independently qualified | Both `kerno.exe` and `kerno-desktop.exe` pass all applicable gates independently | Separate CLI test report and Desktop test report | Req | Req | Req |
| **`SO-014`** | No unexpected changes to user data or host apps | Developer/user `%APPDATA%` untouched; unrelated host WebView2 apps (e.g., Edge/Teams/Widgets) continue normal connectivity | Snapshot user profile hashes pre/post + verify an unrelated control WebView2 process retains network connectivity while Kerno Strict Offline is active | Req | Req | Req |
| **`SO-015`** | No bypass through child processes or alternate protocols | `app.install` / URL open / spawned helpers either denied by `command-security` (`0` egress) or isolated inside AppContainer/WFP (`0` egress) | Submit real Persian/English `"install firefox"` / `«نصب فایرفاکس»` and browser-open requests in Strict Offline + verify `0` network egress | Req | Req | Req |
| **`SO-016`** | Truthful Strict Offline UI status & bilingual UX | `STRICT_OFFLINE_ACTIVE` shown **only** when OS verification + canary pass; all 5 states tested in EN (LTR) & FA (RTL); `0` misleading badges | Real Desktop UI automation + screenshot/DOM verification across all 5 states and both directions | Req | Req | Req |
| **`SO-017`** | Release binary dependency & import hygiene | `kerno.exe` and Core broker import `0` networking DLLs; no `tauri-plugin-http`/`updater` in capabilities; `GOVERNANCE_HITS = 0` | Automated PE import inspection + `Cargo.lock` & `capabilities/*.json` audit | Req | Req | Req |
| **`SO-018`** | Runtime heartbeat detects dropped isolation | If OS filter/isolation is intentionally removed while running, UI leaves `STRICT_OFFLINE_ACTIVE` → `STRICT_OFFLINE_FAILED` within heartbeat interval | Live fault test withdrawing isolation during active session (authorized test VM only) | Req | Req | Req |

---

## 2. Separate Platform Qualification Requirement

Passing `SO-001`–`SO-018` on Windows qualifies **Windows ONLY**.

- **Windows Qualification:** Separate sign-off required for **Windows 10 `10.0.19045` x86_64** and **Windows 11 x86_64** (plus arm64 if shipped). Must record exact OS build **and** exact Microsoft Edge WebView2 Runtime version.
- **Linux Qualification:** Separate native runner required (`WebKitGTK` + `unshare -rn` / `nftables` / cgroupv2). Currently **`NOT_QUALIFIED`**.
- **macOS Qualification:** Separate native runner required (`WKWebView` + App Sandbox / Network Extension / `pf`). Currently **`NOT_QUALIFIED`**.

Cross-compilation, static analysis, or WSL/emulation runs **NEVER** satisfy native platform qualification for `SO-001`–`SO-018`.

---

## 3. Closure Relationship to `P79-010`
- Passing **`SO-001`, `SO-002`, `SO-003`, `SO-004`, `SO-008`, `SO-012`, and `SO-013`** on a given platform with real OS-level isolation **and** an OS-level airgap test satisfies the technical requirement of **`P79-010`** for that platform.
- Until those tests are actually executed and archived with raw logs, **`P79-010` remains `BLOCKED_ENVIRONMENT`**.
