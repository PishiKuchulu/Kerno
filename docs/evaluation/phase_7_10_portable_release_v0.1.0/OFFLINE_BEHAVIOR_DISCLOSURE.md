# Offline Behavior Disclosure — Phase 7.10

**Result:** **`PASS`** (`P710-015` — truthful disclosure verified; **NO** airgap claim made)  
**Governing Policy:** **Level 1 — Kerno Core Offline** under approved waiver `WAIVER-P79-010-CORE-L1-v0.1.0`

---

## 1. Live Core Offline Observation During Phase 7.10 Extracted-ZIP Testing

Tested with **zero** modifications to Windows Firewall, NIC, system proxy, or registry:

| Binary / Session | Root Process Remote TCP | Child Process Remote TCP | New Host DNS Entries |
|---|---:|---|---|
| **Extracted CLI (`kerno.exe`, 13 cmds)** | **`0`** | None | None |
| **Extracted Desktop First Run (`kerno-desktop.exe` PID `12000`)** | **`0` (`[]`)** | **`7064:150.171.22.17:443:Established`** (`msedgewebview2.exe`) | **`["config.edge.skype.com"]`** |
| **Extracted Desktop Relaunch (`kerno-desktop.exe` PID `8096`)** | **`0` (`[]`)** | **`0` (`[]`)** | **`[]`** |

---

## 2. Mandatory Disclosure Alignment

- Core Offline (`Level 1`) does **not** depend on cloud inference or external AI services (`0` GGUF, `0` cloud fallback).
- Under tested conditions, Kerno-owned binaries (`kerno.exe`, `kerno-desktop.exe`) import zero Windows networking DLLs and initiated **`0`** external requests.
- Microsoft Edge WebView2 Runtime (`158.0.4370.33`) initiated a first-run external TLS connection from child `msedgewebview2.exe` PID `7064` to **`150.171.22.17:443`** (`config.edge.skype.com`) — reproducing the exact behavior previously disclosed and accepted under `WAIVER-P79-010-CORE-L1-v0.1.0` (earlier Phase 7.9 Audit Run 1 also observed `login.live.com`).
- Encrypted TLS payloads were **not** decrypted or inspected; Kerno makes no claim regarding the payload contents or harmlessness of that third-party runtime connection.
- On the tested subsequent relaunch (`PID 8096`), **`0`** external connections and **`0`** new DNS entries occurred.
- **Strict Offline (`Level 2`)** is **`NOT_IMPLEMENTED`** and **`NOT_QUALIFIED`**. Gate `P79-010` remains **`BLOCKED_ENVIRONMENT`** for Strict Offline (`WAIVED_WITH_APPROVED_SCOPE_EXCEPTION` for Level 1 Core Offline portable Windows 10 release only).
- This package does **not** claim complete process-tree airgap compliance.
