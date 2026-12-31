# R1 Remediation Traceability Matrix

| Finding ID | Affected Gates | Remediation Performed | Verification Evidence | Final Status |
|---|---|---|---|---|
| `R1-F01` | `R1-003` | Replaced broken `README.md` refs with exact R1 ZIP tree & `R1_PACKAGE_SHA256SUMS.txt` | `R1_DOCUMENTATION_AUDIT.md`, `RAW_LOGS/r1_doc_audit.json` (`0` broken refs) | **CLOSED** |
| `R1-F02` | `R1-003` | Updated `INSTALLATION.md` paths strictly to extracted R1 layout | `R1_DOCUMENTATION_AUDIT.md` (`0` broken refs, `0` forbidden phrases) | **CLOSED** |
| `R1-F03` | `R1-005` | Removed `MODEL_SETUP_GUIDE.md` & Phase 8 Model Manager/GGUF/Tier-3 claims from R1 ZIP | `R1_PLATFORM_SCOPE_AUDIT.md`, `R1_DOCUMENTATION_AUDIT.md` | **CLOSED** |
| `R1-F04` | `R1-004` | Aligned all 4 R1 end-user docs strictly to Windows 10 Pro `10.0.19045` `x86_64` | `R1_PLATFORM_SCOPE_AUDIT.md` | **CLOSED** |
| `R1-F05` | `R1-006`, `R1-007`, `R1-008` | Rebuilt `kerno.exe` & `kerno-desktop.exe` with `--remap-path-prefix` / `-ffile-prefix-map` (`0` username/hostname/drive/workspace hits) | `R1_BINARY_PRIVACY_SCAN.md`, `R1_BUILD_CONFIGURATION.md`, `RAW_LOGS/r1_binary_privacy_scan.json` | **CLOSED** |
| `R1-F06` | `R1-009`, `R1-010`, `R1-011`, `R1-012` | Generated Windows x64 CycloneDX 1.5 SBOM (`531` components, `532` dep entries, `1,094` edges, `required` vs `excluded`); validated against official CycloneDX 1.5 schema (`0` errors) | `R1_SBOM_REPORT.md`, `R1_SBOM_VALIDATION.md`, `RAW_LOGS/r1_sbom_validation.json` | **CLOSED** |
| `R1-F07` | `R1-013`, `R1-014` | Harvested `232/242` verbatim upstream license files + `14` canonical texts + official Microsoft `WebView2Loader.dll` `1.0.3800.47` `LICENSE.txt` + MPL-2.0 source notices | `R1_LICENSE_INVENTORY.md`, `R1_LICENSE_EVIDENCE.md`, `RAW_LOGS/r1_license_audit.json` | **CLOSED** |
| `R1-F08` | `R1-015`, `R1-016`, `R1-017`, `R1-018` | Generated R1 manifest, checksums, inventory, deterministic dual-build R1 ZIP (`repro_ok = true`), verified `24/24` extraction & `23/23` internal checksums | `R1_CHECKSUM_VERIFICATION.md`, `R1_PACKAGE_INVENTORY.md`, `RAW_LOGS/r1_package_build.json` | **CLOSED** |
