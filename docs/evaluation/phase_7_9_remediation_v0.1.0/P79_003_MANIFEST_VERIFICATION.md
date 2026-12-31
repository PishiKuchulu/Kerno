# `P79-003` — Release Manifest Verification

**Gate Status:** **`PASS`**

## Remediation Summary
Updated `release/RELEASE_MANIFEST.json` directly from actual on-disk file sizes and SHA-256 checksums without modifying any executable binary or `release/SHA256SUMS.txt`. Preserved the established manifest schema (`product`, `version`, `release_decision`, `target_verified_os`, `generated_at`, `artifacts`, `blockers`) with minimal compatible additions (`edition`, `distribution_form`, `installer_available`, `verified_host_os`, `webview2_runtime_verified`, `platform_limitations`).

## Independent On-Disk Verification (`RELEASE_ARTIFACT_INTEGRITY.json`)

| Manifest Path | Exists? | Size (Bytes) | Verified SHA-256 | Matches Manifest? |
|---|---|---:|---|---|
| `release/windows/kerno-desktop.exe` | `true` | `10,220,032` | `0a67b531dcb438722884502ee2068e995e980450650d2c8d0e8e01e607e59c64` | **PASS** |
| `release/windows/WebView2Loader.dll` | `true` | `160,880` | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` | **PASS** |
| `release/cli/windows-x86_64/kerno.exe` | `true` | `6,412,288` | `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66` | **PASS** |
| `release/SBOM/kerno-0.1.0-sbom.cdx.json` | `true` | `163,930` | Verified from disk | **PASS** |
| `release/LICENSES/THIRD_PARTY_LICENSES.md` | `true` | `37,620` | Verified from disk | **PASS** |
| `release/model-installation/MODEL_SETUP_GUIDE.md` | `true` | `4,759` | Verified from disk | **PASS** |
| `release/README.md` | `true` | `2,103` | Verified from disk | **PASS** |
| `release/RELEASE_NOTES.md` | `true` | `3,402` | Verified from disk | **PASS** |
| `release/SHA256SUMS.txt` | `true` | `286` | Verified from disk | **PASS** |

- `missing_from_manifest`: `[]` (**9/9** non-manifest files in `release/` covered)
- `release/SHA256SUMS.txt` cross-check: **`3/3` PASS**
- Release binaries unchanged vs pre-remediation baseline: **`BIN_UNCHANGED = True`**
- Obsolete Stage 5 metadata remaining: **`0`**
