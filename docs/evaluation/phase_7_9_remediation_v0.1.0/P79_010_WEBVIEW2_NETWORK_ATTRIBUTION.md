# `P79-010` — WebView2 Network Attribution Investigation

**Investigation-Only Workstream** (no OS, firewall, NIC, proxy, or registry changes; no production code edits).  
**Evidence-Based Classification:** **`WEBVIEW2_RUNTIME_INITIATED`**  
**Gate Status:** **`BLOCKED_ENVIRONMENT`** *(retained honestly — true OS-level airgap test not executed without owner/admin authorization; full Desktop+WebView2 process tree is NOT claimed air-gapped).*

---

## 1. Static Attribution Evidence
- Zero external URLs in `apps/command-desktop/dist/assets/*`, `apps/command-desktop/src/**/*.ts`, and `**/*.tsx`.
- Strict CSP in `tauri.conf.json`: `connect-src 'self' ipc: http://ipc.localhost`.
- Zero networking DLLs imported by `kerno.exe` or `kerno-desktop.exe` (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `wsock32.dll` all absent).
- Zero updater crates (`has_updater_crate = false`), zero direct HTTP client crates in Kerno workspace crates (`reqwest`/`hyper` transitive under `tauri 2.13.1`).

## 2. Multi-Profile Live Runtime Attribution (`RAW_LOGS/p79_remed_webview2_net.json`)

| Session | Root PID (`kerno-desktop.exe`) | `kerno-desktop.exe` Remote Conns | `msedgewebview2.exe` Child Remote Conns | UI Ready (ms) | New Host DNS Entries |
|---|---:|---:|---:|---:|---|
| **`Profile1_FirstRun`** | `9844` | **`0`** | **`1`** | `495` | `config.edge.skype.com` |
| **`Profile1_SecondRun_Relaunch`** | `11564` | **`0`** | **`0`** | `1414` | `[]` |
| **`Profile2_FirstRun`** | `8864` | **`0`** | **`0`** | `3884` | `c.pki.goog`, `clientservices.googleapis.com`, `ctldl.windowsupdate.com`, `x1.c.lencr.org`, `x2.c.lencr.org`, `ye.c.lencr.org` |

### Exact Attribution of the Observed Remote Connection (`Profile1_FirstRun`)
- **PID:** `2648` (**NOT** `kerno-desktop.exe` PID `9844`)
- **Process Name:** `msedgewebview2.exe`
- **Executable Path & Command Line:** `"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\158.0.4370.33\msedgewebview2.exe" --type=utility --utility-sub-type=network.mojom.NetworkService --lang=en-US --service-sandbox-type=none --noerrdialogs --user-data-dir="..."`
- **Remote Endpoint:** `150.171.22.17:443` (`Established`, Microsoft IP range; concurrent DNS `config.edge.skype.com`, matching Microsoft Edge WebView2 first-run configuration check).
- **Phase:** `post_ui_ready` (`t = 495 ms`, immediately after WebView2 spawned its `NetworkService` utility process).
- **Second-Run Reproducibility:** **Did NOT recur** on `Profile1_SecondRun_Relaunch` (`0` remote TCP, `0` new DNS entries), confirming first-run WebView2 runtime initialization behavior.

## 3. Answers to All 6 Required Investigation Questions
1. **Initiator:** Microsoft Edge WebView2 Runtime (`158.0.4370.33`) child `NetworkService` utility process — **NOT** Kerno application code or any external page.
2. **Kerno user data transmitted?** No evidence of Kerno prompt, history, or filesystem data being passed to any network API (Kerno binaries lack networking DLLs and CSP blocks external `connect-src`). Encrypted TLS payloads were not decrypted or captured.
3. **Timing:** Occurs during **first-run initialization** of a fresh WebView2 user-data directory (`EBWebView`), not on subsequent relaunch of the same profile.
4. **Reproducible across clean profiles?** Partially timing-dependent within an 18s window (`Profile1_FirstRun`: yes, `150.171.22.17:443` + `config.edge.skype.com`; earlier Phase 7.9 Run 1: yes, `150.171.22.17:443` + `login.live.com`; `Profile2_FirstRun`: no TCP socket caught within 18s window, CRL/Edge DNS entries observed).
5. **Can optional WebView2 background networking be reduced without breaking Kerno?** Chromium/WebView2 exposes browser flags such as `--disable-background-networking` via `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` / Tauri's WebView builder; not applied or tested here because Phase 7.9 remediation prohibits production code changes.
6. **Unintended Kerno navigation/telemetry/update/auth?** **None.**

## 4. Temp Directory Cleanup
`%TEMP%\KernoP79RemWebView2` removed (`STAGE_EXISTS=False`).
