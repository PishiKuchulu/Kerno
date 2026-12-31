# Public Release Disclosure Verification

**Document ID:** `PUBLIC_RELEASE_DISCLOSURE_VERIFICATION`  
**Verification Date:** `2026-12-28`  
**Result:** **`PASS` (All 7 required disclosures verified across all 3 public release/installation documents + WebView2 policy doc)**

---

## 1. Seven-Point Disclosure Matrix

| # | Required User Disclosure | `release/README.md` | `release/RELEASE_NOTES.md` | `docs/INSTALLATION.md` | `WEBVIEW2_RUNTIME_POLICY.md` |
|---|---|---|---|---|---|
| 1 | Core Offline does not depend on cloud inference or external AI services | **PRESENT** | **PRESENT** | **PRESENT** | **PRESENT** |
| 2 | Kerno-owned core code does not initiate external requests under tested conditions | **PRESENT** | **PRESENT** | **PRESENT** | **PRESENT** |
| 3 | WebView2 Runtime may perform a first-run external connection | **PRESENT** | **PRESENT** | **PRESENT** | **PRESENT** |
| 4 | Observed destination was `config.edge.skype.com:443` *(plus earlier Run 1 `login.live.com`)* | **PRESENT** | **PRESENT** | **PRESENT** | **PRESENT** |
| 5 | Observed later relaunch produced zero external connections in the tested session | **PRESENT** | **PRESENT** | **PRESENT** | **PRESENT** |
| 6 | Strict Offline is not part of this release (`NOT_IMPLEMENTED` / `NOT_QUALIFIED`; `P79-010` `BLOCKED_ENVIRONMENT` for Strict Offline) | **PRESENT** | **PRESENT** | **PRESENT** | **PRESENT** |
| 7 | Qualified only for Windows 10 Pro `10.0.19045` `x86_64` staged portable release | **PRESENT** | **PRESENT** | **PRESENT** | **PRESENT** |

### Truthfulness Guard Check (Section 5)
- Does any updated document claim the WebView2 connection is **"harmless"** or **"transmits no data"**? **NO.** Each explicitly states that **encrypted TLS payloads were not decrypted or inspected**, so Kerno makes no claim about what data that third-party runtime transmitted or that the connection is harmless.
- Were any release binaries modified? **NO** (`kerno-desktop.exe`, `WebView2Loader.dll`, `kerno.exe`, and `release/SHA256SUMS.txt` are byte-for-byte unchanged).

---

## 2. Minimal Documentation & Manifest Edits Applied (Exact Before / After)

| File | Before Size | Before SHA-256 | After Size | After SHA-256 |
|---|---:|---|---:|---|
| `release/README.md` | `2,103` | `4bdd68a35cce7ae2cce01a58b1d1a173f70a50811133689ec3538cc362779f83` | `3,819` | `d9245cebd2c975b6328a6a3d072331e31b01c1a8d87252dbd41034ffa2189adb` |
| `release/RELEASE_NOTES.md` | `3,402` | `64f88421e5e7762926031ed9719da1f3d9e902d984a95d7a110a86443d05e8fe` | `4,403` | `9048c4be620881be7a033c982bd4f83257891024aa0aa71524abe9ba311628b3` |
| `docs/INSTALLATION.md` | `6,673` | `2ed87ac07db3141bd8ff4213fbb1765b53cf18b9720e56d91348fe42048783b6` | `7,894` | `b56de357df1a2dab86181d630319483364b1931a875f57c0a7d60fe80b353e67` |
| `release/RELEASE_MANIFEST.json` | `2,792` | `4d6881ed9d81c49c8794827534e58ed2e7fb80e32f8da5d48cb1eac56070f721` | `3,612` | `efdb630577e9253dc71437686a5d04ef466fac4b0ff719d09610037163227423` |

*Note:* `docs/evaluation/dual_offline_policy_v0.1.0/WEBVIEW2_RUNTIME_POLICY.md` (`8,180` B, SHA-256 `93ede3a4a2a0d7c330abb6cb662115334fa63e95eecb99f0fbda1ad779d570ae`) was **not modified** and already accurately documents all 7 disclosure points.
