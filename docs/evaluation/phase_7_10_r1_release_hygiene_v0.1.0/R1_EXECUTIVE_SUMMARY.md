# Kerno Phase 7.10-R1 — Executive Summary

**Final Release Decision:** **`R1_PORTABLE_PACKAGE_READY_WITH_DOCUMENTED_LIMITATIONS`**  
**Date:** `2026-12-29`  
**Product:** Kerno `0.1.0` (`KERNO_CORE`, Revision `R1`)  
**Qualified Scope:** **Windows 10 Pro `10.0.19045` (`x86_64`) ONLY** — Portable ZIP (`WAIVER-P79-010-CORE-L1-v0.1.0`)  
**Distribution Status:** Local staged archive only — **NOT** published or uploaded.

---

## Key Package Facts
- **R1 ZIP Path:** [dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64-R1.zip](file:///C:/Users/Farzad/Desktop/Kerno/dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64-R1.zip)
- **R1 ZIP Size:** **`7,838,840` bytes** (`7.48 MiB`; uncompressed `19,723,565` B, `60.26%` savings, `24` files)
- **R1 ZIP SHA-256:** **`58a8bede0ac443f3c7ed937a009e50fbc1eb8f07e0476ef2a98120edee660cef`**
- **Reproducibility:** **`true`** (independent dual-build byte-for-byte match)
- **Original Phase 7.10 ZIP:** **Preserved unchanged** (`7,695,026` B, `2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035`)

## Summary of All Remediations Closed (`8 / 8` Findings, `21 / 21` Gates `PASS`)
1. **Documentation & Platform Scope (`R1-F01`–`R1-F04`):** Self-consistent `README.md`, `INSTALLATION.md`, `RELEASE_NOTES.md`, `FIRST_RUN_EN_FA.md`; `0` broken package refs; Phase 8 `MODEL_SETUP_GUIDE.md` excluded from R1 ZIP; qualified strictly to Windows 10 Pro `10.0.19045` `x86_64`.
2. **Binary Privacy (`R1-F05`):** Legitimate path-remapped release rebuild eliminated all `Farzad` (`245`/`368` → **`0`**), `C:\Users\` (`245`/`368` → **`0`**), hostname `DESKTOP-3HQSD4E` (**`0`**), workspace, temp, and CodeView/PDB developer-path hits across `kerno.exe` and `kerno-desktop.exe`. Residual `/user\.cargo\...` & `/user\.rustup\...` strings contain zero PII, username, drive letter, or machine path.
3. **Target-Specific Validated SBOM (`R1-F06`):** CycloneDX 1.5 Windows x64 SBOM (`531` components, `256` `required` vs `275` `excluded`, `532` `dependencies` entries, `1,094` edges), validated with **`0` errors** against the official CycloneDX 1.5 JSON Schema (`jsonschema 0.67.0`, Draft-07, offline).
4. **Third-Party Licenses (`R1-F07`):** `242` runtime-shipped components audited (`0` GPL/AGPL/LGPL, `4` MPL-2.0 with source repo notices, `0` unknown); `232/242` verbatim upstream license files compiled into `LICENSES/texts/NOTICES-AND-COPYRIGHTS.txt`, `14` canonical license texts bundled including official Microsoft `WebView2Loader.dll` `1.0.3800.47` `LICENSE.txt` (`exact_binary_match = true`).
5. **Metadata, Verification & Runtime (`R1-F08`):** Deterministic R1 ZIP (`testzip() = null`, `0` bad/dup/symlink/forbidden entries), `24/24` extraction, `23/23` internal checksums, `13/13` CLI cmds (`integrity=ok`), Desktop FirstRun/EN↔FA/Close/Relaunch (`integrity=ok`, dev profile untouched, root TCP `0`, DNS `config.edge.skype.com` on first run only, `0` on relaunch), `fmt`/`clippy`/`118/118` Rust/`tsc`/`5/5` Vitest/`527/527` immutable baseline all passed.

## Unchanged Boundaries
- **Phase 8 (Optional Local AI / GGUF):** `NOT_STARTED`.
- **Strict Offline (`Level 2`):** `NOT_IMPLEMENTED` / `NOT_QUALIFIED`; `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline.
- **Waiver `WAIVER-P79-010-CORE-L1-v0.1.0`:** Scope unchanged (Windows 10 Pro `10.0.19045` `x86_64` Level 1 Core Offline portable release only).
