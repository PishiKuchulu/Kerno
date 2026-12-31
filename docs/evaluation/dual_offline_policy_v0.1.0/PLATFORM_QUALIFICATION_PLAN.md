# Kerno Native Platform Qualification Plan (`Windows`, `Linux`, `macOS`)

**Document ID:** `PLATFORM_QUALIFICATION_PLAN`  
**Policy Version:** `0.1.0`  
**Governance Rule:** Per the internal `No False Compliance Gate`, **cross-compilation, static inspection, or emulation NEVER substitutes for native runtime qualification.**

---

## 1. Current Platform Qualification Status

| Platform | Architecture | Level 1 (`Core Offline`) | Level 2 (`Strict Offline`) | Installer Bundle | Verification Basis |
|---|---|---|---|---|---|
| **Windows 10 Pro `10.0.19045`** | `x86_64` | **Technically Qualified** *(release formal status `CORE_RELEASE_BLOCKED` pending `P79-010` waiver or airgap test)* | **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`** | None (staged portable only) | Native Phase 7.8 + 7.9 + Remediation runs; WebView2 `158.0.4370.33` |
| **Windows 11** | `x86_64` | **`NOT_VERIFIED`** *(target-compatible, untested locally)* | **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`** | None | Architecture targets Windows 10/11; no native Win11 run recorded |
| **Windows 11** | `arm64` | **`NOT_VERIFIED`** | **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`** | None | Not built or tested |
| **Linux** | `x86_64` / `arm64` | **`BLOCKED_ENVIRONMENT`** | **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`** | None (no DEB/AppImage) | No native Linux runner executed |
| **macOS** | `arm64` / `x86_64` | **`BLOCKED_ENVIRONMENT`** | **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`** | None (no DMG) | No native macOS runner executed |

---

## 2. Windows Native Qualification Plan (`10.0.19045` x86_64 & Windows 11)

### 2.1 Environment Requirements
- Clean Windows 10 Pro `10.0.19045` x86_64 VM **and** separate clean Windows 11 x86_64 VM (snapshot/rollback capable).
- Record exact OS build (`winver`), WebView2 Runtime version, firewall state (`mpssvc`/`BFE`), and test user privilege level (run both **standard non-admin user** and **Administrator** test accounts).
- Test both **live-NIC** (for Strict Offline enforcement proof) and **NIC-disabled OS airgap** (for `P79-010` airgap proof).

### 2.2 Verification Protocol
1. Verify portable layout (`kerno.exe`, `kerno-desktop.exe`, `WebView2Loader.dll`) SHA-256 matches `release/RELEASE_MANIFEST.json`.
2. **Level 1 Core Offline:** Run full offline Rust/frontend/CLI/Desktop clean-profile tests (`EN` LTR + `FA` RTL), record `msedgewebview2.exe` behavior accurately.
3. **OS Airgap (`P79-010` closure):** Disable all network adapters (virtual NIC disconnected in hypervisor or admin-approved Windows disconnect) and verify CLI `240`-command suite + Desktop fresh-profile startup, Assistant interpretation, History persistence, Diagnostics, EN↔FA toggle, and relaunch.
4. **Level 2 Strict Offline (`SO-001`–`SO-018`):** On a **live-NIC** VM:
   - Run ETW capture (`Microsoft-Windows-DNS-Client` + `Microsoft-Windows-TCPIP`) + `pktmon` packet capture.
   - Verify AppContainer zero-network-capability token (standard user) **and/or** WFP dynamic session filters (admin tier).
   - Execute `≥ 3` fresh WebView2 profiles (`FirstRun`) and `≥ 3` relaunches (`SecondRun`).
   - Verify an unrelated WebView2 control app **retains** connectivity (`SO-014`).
   - Execute forced-kill test confirming `0` leaked firewall/WFP rules (`SO-010`).
   - Repeat on Windows 11 after any major Windows or WebView2 Evergreen update.

---

## 3. Linux Native Qualification Plan (`x86_64`, optional `arm64`)

### 3.1 Environment Requirements
- Native Linux runners (recommended reference: Ubuntu LTS + Fedora/Debian derivative) with `webkit2gtk-4.1`, `xdg-utils`, `iproute2`, `nftables` or `unshare` (user+network namespaces), `tcpdump`, and headless/Xvfb or Wayland/X11 session.

### 3.2 Level 1 Core Offline Steps
- Build Release natively (`cargo build --release --workspace --offline` using vendored crates if airgapped), run `cargo test --workspace --offline`, verify Linux `command-platform` Trash (`xdg-trash`/FreeDesktop), process listing, and package manager detection (`apt`/`dnf`/`pacman` read-only).
- Verify `ldd` imports on `kerno` CLI binary (confirm zero unexpected runtime deps), run CLI + Desktop `WebKitGTK` clean-profile checks with EN/FA RTL rendering (verify Persian font availability!).

### 3.3 Level 2 Strict Offline Architecture Candidates & Test Steps
- **Primary zero-root candidate:** Linux **user + network namespace** (`unshare -r -n` / `CLONE_NEWUSER | CLONE_NEWNET` with loopback `lo` only brought up) isolating the WebKitGTK child process tree — note some distros (e.g., Ubuntu 24.04 AppArmor `apparmor_restrict_unprivileged_userns`) restrict unprivileged user namespaces; must detect and report `STRICT_OFFLINE_UNAVAILABLE` if blocked!
- **Secondary admin/system candidate:** `nftables` cgroupv2 outbound drop (loopback allowed).
- Capture full traffic with `tcpdump -i any` and verify `SO-001`–`SO-018` natively, including `WebKitNetworkProcess` child isolation.

---

## 4. macOS Native Qualification Plan (`arm64` & `x86_64`)

### 4.1 Environment Requirements
- Native Apple Silicon (`arm64`) macOS runner (plus `x86_64` if Intel builds are shipped), Xcode Command Line Tools, code-signing identity (for App Sandbox / notarization tests), `WKWebView` runtime.

### 4.2 Level 1 Core Offline Steps
- Native Release build & `cargo test --workspace --offline`, verify macOS Trash/Finder/process/Homebrew adapters, verify `otool -L` dependencies, test EN/FA RTL rendering in `WKWebView`.

### 4.3 Level 2 Strict Offline Architecture Candidates & Test Steps
- **Primary native candidate:** **macOS App Sandbox** entitlement (`com.apple.security.app-sandbox = true` with **`com.apple.security.network.client` omitted/`false`**) isolating the UI/`WKWebView` helper tree (`com.apple.WebKit.Networking`), plus XPC/local broker for authorized Core actions. *(Note: legacy `sandbox-exec` is deprecated by Apple — do not rely on it as primary long-term control.)*
- **Enterprise alternative:** `NEFilterDataProvider` (Network Extension — requires Apple entitlement + user approval) or `pf` anchor rules (requires root/admin).
- Verify natively with `tcpdump` / `lsof` / macOS Unified Logging across `WKWebView` fresh profiles and relaunches (`SO-001`–`SO-018`).

---

## 5. Release Claim Discipline
- No release manifest, README, or UI banner may claim Linux, macOS, Windows 11, or ARM64 support as **"Verified"** until the corresponding native qualification package is archived under `docs/evaluation/` with raw execution logs and SHA-256 checksums.
