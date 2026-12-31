# R1 Binary Privacy & Path Leakage Scan Report

**Gate References:** `R1-006`, `R1-007`  
**Raw Scan Data:** [RAW_LOGS/r1_binary_privacy_scan.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_binary_privacy_scan.json)  
**Tools & Versions:** Python `3.14.10` (ASCII/UTF-8/UTF-16LE + PE debug/CodeView parser), GNU `strings` (`mingw64/bin/strings.EXE`), GNU `objdump` (`mingw64/bin/objdump.EXE`)  
**Status:** **`PASS` (with documented non-identifying remapped prefix note below)**

---

## Before (Original Phase 7.10) vs After (Rebuilt R1) Scan Comparison

| Binary | Metric | Original Phase 7.10 | Rebuilt R1 |
|---|---|---:|---:|
| **`kerno.exe`** | File size (bytes) | `6,412,288` | `6,409,728` |
| | SHA-256 | `ea7727358cadf575...` | `a053c22ff6ead5bbadd726444eb8c0a2207554e52e5daacf86745e5b27d97f12` |
| | `Farzad` (username) | **`245`** | **`0`** |
| | `Users\Farzad` / `C:\Users\` | **`245`** | **`0`** |
| | `DESKTOP-3HQSD4E` (hostname) | *(present/unscanned)* | **`0`** |
| | `Desktop\Kerno` / `AppData\Local\Temp` / `tools\mingw64` | `0` | **`0`** |
| | UTF-16LE keyword hits | `0` | **`0`** |
| | PE debug directory / CodeView `.pdb` | `rva=0x0` (`[]`) | **`rva=0x0` (`[]`)** |
| | GNU `objdump -h` `.debug`/`.stab`/`.pdb` sections | `[]` | **`[]`** |
| | Non-identifying remapped `/user\.cargo\...` & `/user\.rustup\...` | `219` / `26` *(as `C:\Users\Farzad\...`)* | `219` / `26` *(as `/user\...` — **no username, drive letter, or machine path**)* |
| **`kerno-desktop.exe`** | File size (bytes) | `10,220,032` | `10,216,448` |
| | SHA-256 | `0a67b531dcb43872...` | `e6053b3f8a5e05866f5af65b46dc7605f91905436cbe81cecc5fd4e8f4c997c6` |
| | `Farzad` (username) | **`368`** | **`0`** |
| | `Users\Farzad` / `C:\Users\` | **`368`** | **`0`** |
| | `DESKTOP-3HQSD4E` (hostname) | *(unscanned)* | **`0`** |
| | `Desktop\Kerno` / `AppData\Local\Temp` / `tools\mingw64` | `0` | **`0`** |
| | UTF-16LE keyword hits | `0` | **`0`** |
| | PE debug directory / CodeView `.pdb` | `rva=0x0` (`[]`) | **`rva=0x0` (`[]`)** |
| | GNU `objdump -h` `.debug`/`.stab`/`.pdb` sections | `[]` | **`[]`** |
| | Non-identifying remapped `/user\.cargo\...` & `/user\.rustup\...` | `334` / `35` *(as `C:\Users\Farzad\...`)* | `334` / `35` *(as `/user\...` — **no username, drive letter, or machine path**)* |
| **`WebView2Loader.dll`** | Size / SHA-256 | `160,880` / `86545b66...` | `160,880` / `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` *(untouched Microsoft-signed)* |
| | `Farzad` / `Users\` / `DESKTOP-3HQSD4E` / `.cargo` / `.rustup` | **`0`** | **`0`** |
| | PE debug CodeView PDB | `'WebView2Loader.dll.pdb'` | `'WebView2Loader.dll.pdb'` *(Microsoft's relative filename only; zero developer path)* |

## Residual Findings & Exact Explanation
1. **Hardcoded Runtime Security Constants (`3` matches):** `C:\Program Files`, `C:\Program Files (x86)`, `C:\Windows` — legitimate Windows protected-root strings used by `command-security` (not developer paths).
2. **Remapped Generic Prefixes (`/user\.cargo\...`, `/user\.rustup\...`):** Zero PII, zero username, zero drive letter, zero hostname, zero workspace path, and zero temp directory path remain. Because `rustc` evaluates `--remap-path-prefix` in reverse order (last matching flag wins), the generic `C:\Users\Farzad=/user` flag took precedence over the more specific `\.cargo\registry\src=/cargo-registry` flag. Future CI builds should order generic prefixes first so those strings normalize further to `/cargo-registry/...` and `/rustc/...`.
3. **No Manual Binary Patching:** Binaries were rebuilt legitimately via `cargo build --release --offline --locked`.
