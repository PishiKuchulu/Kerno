# R1 Checksum & Archive Integrity Verification Report

**Gate References:** `R1-015`, `R1-016`, `R1-017`, `R1-018`  
**Status:** **`PASS`**

---

## Verified R1 Distribution Artifacts (`dist/releases/`)

| File | Size (bytes) | SHA-256 |
|---|---:|---|
| `Kerno-0.1.0-KERNO_CORE-Windows-x64-R1.zip` | **`7,838,840`** (`7.48 MiB`) | **`58a8bede0ac443f3c7ed937a009e50fbc1eb8f07e0476ef2a98120edee660cef`** |
| `R1_SBOM.cdx.json` | `562,979` | `d4837f4e6d687377bf2f740c0378a7e9824f0d5ad5d45cafe025bbd8ab8d9fce` |
| `R1_THIRD_PARTY_LICENSES.md` | *(exact hash in `R1_SHA256SUMS.txt` & `R1_RELEASE_MANIFEST.json`)* | Verified in `R1_SHA256SUMS.txt` |
| `R1_RELEASE_MANIFEST.json` | Generated from final R1 ZIP | Verified (`24` internal entries + `3` external metadata refs) |
| `R1_SHA256SUMS.txt` | `3` checksum lines (ZIP + SBOM + Licenses) | Verified |
| `R1_PACKAGE_INVENTORY.md` | Exact per-file table | Aligned with manifest |

## Archive Integrity, Reproducibility & Clean Extraction Results
- **Uncompressed Size:** `19,723,565` bytes (`18.81 MiB`) | **Compression Ratio:** `0.3974` (`60.26%` savings, `ZIP_DEFLATED` level 9)
- **Dual-Build Reproducibility:** **`true`** (independent `Build #1 == Build #2` byte-for-byte; `%TEMP%\KernoR1ReproCheck` cleaned)
- **CRC32 Check (`ZipFile.testzip()`):** **`null`** (zero corrupt entries)
- **Path Safety Audit:** `sorted_ok = true`, `dups = []`, `bad_paths = []`, `symlinks = []`, `forbidden = []`
- **Clean Extraction (`%TEMP%\KernoR1Extracted\`):** **`24 / 24`** extracted files match manifest size & SHA-256 (`list_match = true`); internal **`R1_PACKAGE_SHA256SUMS.txt`** verified **`23 / 23`**.
