# Kerno v0.1.0 (`KERNO_CORE`, Windows x64 — R1) — Release Notes

**Revision:** `R1` (Release Artifact Hygiene, Privacy, SBOM, License & Documentation Remediation)  
**Distribution Form:** Portable Windows ZIP (**NOT** a conventional installer)  
**Qualified Platform:** **Windows 10 Pro `10.0.19045` (`x86_64`) ONLY** (verified with Microsoft Edge WebView2 Runtime `158.0.4370.33`)  
**Offline Policy Level:** Level 1 — Core Offline (`WAIVER-P79-010-CORE-L1-v0.1.0`)

---

## What Changed in R1 (No Runtime Feature Changes)

This revision makes **zero** runtime logic changes compared to Phase 7.10. It resolves release-hygiene and documentation findings:

1. **Self-consistent end-user documentation:** Removed broken references to absent `RELEASE_MANIFEST.json`, `SHA256SUMS.txt`, `MODEL_GUIDE.md`, and `release/` paths; removed unstarted Phase 8 local-LLM instructions from the end-user package; aligned platform scope strictly to **Windows 10 Pro `10.0.19045` (`x86_64`)**.
2. **Binary privacy & path remapping:** Rebuilt `kerno.exe` and `kerno-desktop.exe` using `--remap-path-prefix` (`RUSTFLAGS`) and `-ffile-prefix-map` (`CFLAGS`/`CXXFLAGS`), eliminating embedded Windows username, hostname, drive-letter developer paths, and workspace paths (`0` hits in ASCII/UTF-8/UTF-16LE/GNU `strings`/PE debug).
3. **Target-specific validated CycloneDX 1.5 SBOM:** Replaced the prior cross-platform empty-graph SBOM with `SBOM/kerno-0.1.0-r1-windows-x64.cdx.json` (`531` Windows x64 components, `532` `dependencies` entries, `1,094` edges, `required` vs `excluded` scope clearly separated, validated with `0` errors against the official CycloneDX 1.5 JSON Schema).
4. **Full third-party license texts & notices:** `LICENSES/THIRD_PARTY_LICENSES.md` plus `LICENSES/texts/` (`14` files including verbatim `NOTICES-AND-COPYRIGHTS.txt`, canonical SPDX license texts, MPL-2.0 source-availability repository notices, and Microsoft's official `LICENSE-WEBVIEW2-LOADER-MICROSOFT.txt` verified against `Microsoft.Web.WebView2 1.0.3800.47`).

---

## Included Executables (R1 Checksums)

| Relative Path | Size (bytes) | SHA-256 |
|---|---:|---|
| `cli/windows-x86_64/kerno.exe` | `6,409,728` | `a053c22ff6ead5bbadd726444eb8c0a2207554e52e5daacf86745e5b27d97f12` |
| `windows/kerno-desktop.exe` | `10,216,448` | `e6053b3f8a5e05866f5af65b46dc7605f91905436cbe81cecc5fd4e8f4c997c6` |
| `windows/WebView2Loader.dll` | `160,880` | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` |

Full checksums for every file inside this archive are in `R1_PACKAGE_SHA256SUMS.txt`.

---

## Core Offline Scope, WebView2 Notice & Boundaries

- **Core Offline (`Level 1`):** No cloud inference, external AI services, accounts, or API keys are required. Under tested conditions, `kerno.exe` and `kerno-desktop.exe` import zero Windows networking DLLs and initiated zero external requests.
- **WebView2 Runtime (separate OS component):** `windows/WebView2Loader.dll` (`1.0.3800.47`, BSD-3-Clause) is only the loader library; **Microsoft Edge WebView2 Runtime** must be installed separately on Windows. On a fresh profile, the WebView2 Runtime child process (`msedgewebview2.exe`) may initiate an external connection (`config.edge.skype.com:443` / `150.171.22.17:443` observed; an earlier first-run session also observed `login.live.com`). Encrypted TLS payloads were not inspected, so Kerno makes no claim about what data that third-party runtime transmitted or that the connection is harmless. A tested subsequent relaunch produced zero external connections.
- **Strict Offline (`Level 2`):** **`NOT_IMPLEMENTED`** and **`NOT_QUALIFIED`**. Gate `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline (`WAIVED_WITH_APPROVED_SCOPE_EXCEPTION` solely for Level 1 Core Offline portable release on Windows 10 Pro `10.0.19045` `x86_64`).
- **Excluded:** Windows 11, Linux, macOS, signed installers (MSI/NSIS/DEB/DMG), cloud AI services, automatic updaters, and any local LLM / GGUF runtime integration.
- **Data Storage Locations:** Desktop SQLite `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`, WebView2 profile `%LOCALAPPDATA%\local.kerno.desktop\EBWebView`, CLI SQLite `.\kerno_audit.sqlite` (no beside-executable portable-data mode).
