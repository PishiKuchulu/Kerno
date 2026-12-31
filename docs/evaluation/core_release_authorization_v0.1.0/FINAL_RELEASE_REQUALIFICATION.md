# Final Release Requalification (`core_release_authorization_v0.1.0`)

**Document ID:** `FINAL_RELEASE_REQUALIFICATION`  
**Requalification Date:** `2026-12-28`  
**Release Scope:** Kerno `0.1.0` (`KERNO_CORE`), staged portable Windows release — **Windows 10 Pro `10.0.19045` `x86_64` ONLY**  
**Approved Waiver:** `WAIVER-P79-010-CORE-L1-v0.1.0` (`APPROVED`, Level 1 Core Offline release scope only)

---

## 1. Live Verification Commands, Exit Codes & Exact Results

| Verification Check | Exact Command Executed | Exit Code | Live Result |
|---|---|---:|---|
| **Rust offline workspace tests** | `cargo test --workspace --offline` | **`0`** | **`41` suites, `118 passed; 0 failed; 0 ignored`** *(task-2806)* |
| **Frontend TypeScript check** | `npm.cmd run typecheck` (`apps/command-desktop`) | **`0`** | **PASS (`tsc --noEmit`)** *(task-2807)* |
| **Frontend Vitest suite** | `npm.cmd test` (`apps/command-desktop`) | **`0`** | **PASS — `1 passed (1)` file, `5 passed (5)` tests, `7.68s`** *(task-2807)* |
| **`release/RELEASE_MANIFEST.json`** | Python SHA-256 + byte-size verification | **`0`** | **`9 / 9` entries match disk (`0` missing, `0` mismatches)** |
| **`release/SHA256SUMS.txt`** | Python SHA-256 verification (`utf-8-sig` — file carries untouched UTF-8 BOM on line 1) | **`0`** | **`3 / 3` entries match disk** |
| **Release binaries & `SHA256SUMS.txt` invariance** | Python SHA-256 compare vs `baseline_before.json` | **`0`** | **`4 / 4` byte-for-byte unchanged** |
| **`WebView2Loader.dll` portable co-location** | Exists alongside `kerno-desktop.exe` in `release/windows/` | **`0`** | **`true` (`160,880` bytes)** |
| **Public release disclosures** | Automated 7-point check across `README.md`, `RELEASE_NOTES.md`, `docs/INSTALLATION.md` | **`0`** | **`21 / 21` checks `true`** (`7/7` per doc; zero "harmless" / zero-payload claims) |
| **internal-governance runtime dependency scan** | Regex scan across `crates/`, `apps/`, `Cargo.toml` | **`0`** | **`0` hits (`GOVERNANCE_HITS = 0`)** |
| **Core GGUF files scan** | Recursive `*.gguf` scan across workspace (excl. `node_modules`/`target`/`.git`) | **`0`** | **`0` files (`GGUF = 0`)** |
| **Historical immutable baseline** | Python SHA-256 compare vs Phase 7.9 `baseline_before.json` | **`0`** | **`527 / 527` unchanged (`0` missing, `0` mismatches)** |
| **`dual_offline_policy_v0.1.0/` preservation** | Python SHA-256 compare (incl. `P79_010_WAIVER_PROPOSAL.md`) | **`0`** | **`12 / 12` unchanged** |

*Note on pre-existing compiler warning:* `cargo test --workspace --offline` emitted the same previously documented, verified-harmless MinGW `.rsrc merge failure: multiple non-default manifests` warning on `command-desktop` (2 non-conflicting manifests: `tauri-winres` Common-Controls `6.0.0.0` + `rustc` `longPathAware`/`asInvoker`).

---

## 2. Verified Release Artifact Hashes (`release/RELEASE_MANIFEST.json`)

- **`release/RELEASE_MANIFEST.json`:** `3,612` bytes, SHA-256 `efdb630577e9253dc71437686a5d04ef466fac4b0ff719d09610037163227423`
- **`release/windows/kerno-desktop.exe`:** `10,220,032` bytes, SHA-256 `0a67b531dcb438722884502ee2068e995e980450650d2c8d0e8e01e607e59c64` *(unchanged)*
- **`release/windows/WebView2Loader.dll`:** `160,880` bytes, SHA-256 `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` *(unchanged)*
- **`release/cli/windows-x86_64/kerno.exe`:** `6,412,288` bytes, SHA-256 `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66` *(unchanged)*
- **`release/SBOM/kerno-0.1.0-sbom.cdx.json`:** `163,930` bytes, SHA-256 `d13006becd92b751caacd6affb1ac3be84939191d091b267321bd860d60a366f` *(unchanged)*
- **`release/LICENSES/THIRD_PARTY_LICENSES.md`:** `37,620` bytes, SHA-256 `bea6aa9583c7d2e374d77ce6356bc2fc54507fb750e5a75b3606e02c6d6f4fc3` *(unchanged)*
- **`release/model-installation/MODEL_SETUP_GUIDE.md`:** `4,759` bytes, SHA-256 `e97c5cdebcf85e708bdcfeddb939340a13a799dfc816b82d702f2faaed54ea9d` *(unchanged)*
- **`release/README.md`:** `3,819` bytes, SHA-256 `d9245cebd2c975b6328a6a3d072331e31b01c1a8d87252dbd41034ffa2189adb` *(minimal disclosure update)*
- **`release/RELEASE_NOTES.md`:** `4,403` bytes, SHA-256 `9048c4be620881be7a033c982bd4f83257891024aa0aa71524abe9ba311628b3` *(minimal disclosure update)*
- **`release/SHA256SUMS.txt`:** `286` bytes, SHA-256 `c4701609a02673e336774892d522fde6821985a883109261e70247c08881aaca` *(unchanged)*
- **`docs/INSTALLATION.md`:** `7,894` bytes, SHA-256 `b56de357df1a2dab86181d630319483364b1931a875f57c0a7d60fe80b353e67` *(minimal disclosure update)*

---

## 3. Requalified 20-Gate Summary (Level 1 Core Offline Scope)

| Status | Count | Gates |
|---|---:|---|
| **`PASS`** | **`19`** | `P79-001`–`009`, `P79-011`–`020` |
| **`FAIL`** | **`0`** | None |
| **`WAIVED_WITH_APPROVED_SCOPE_EXCEPTION`** *(Level 1 Core Offline ONLY; `BLOCKED_ENVIRONMENT` for Strict Offline)* | **`1`** | `P79-010` (`WAIVER-P79-010-CORE-L1-v0.1.0`) |

All prerequisites for `CORE_PORTABLE_RELEASE_READY` (solely for Windows 10 Pro `10.0.19045` `x86_64` staged portable release under Level 1 Core Offline) are **satisfied**.
