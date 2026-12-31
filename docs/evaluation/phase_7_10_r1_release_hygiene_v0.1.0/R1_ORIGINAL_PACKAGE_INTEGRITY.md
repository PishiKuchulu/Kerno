# R1 Original Package Integrity Report

**Gate References:** `R1-001`, `R1-002`  
**Verified At:** `2026-12-29`  
**Status:** **`PASS`** — Original Phase 7.10 ZIP and all sidecar metadata verified before remediation and preserved byte-for-byte.

---

## Original Phase 7.10 Package Baseline

| Artifact | Expected Size | Actual Size | Expected / Actual SHA-256 | Match? |
|---|---:|---:|---|---|
| `dist/releases/Kerno-0.1.0-KERNO_CORE-Windows-x64.zip` | `7,695,026` | `7,695,026` | `2b4d2cb3a15ef25ea1b82818e0875fc68842b2a941db6ac7d7adea6f81d52035` | **YES** |
| `dist/releases/PACKAGE_MANIFEST.json` | *(baseline)* | *(snapshotted)* | Recorded in `RAW_LOGS/r1_original_baseline.json` | **YES** |
| `dist/releases/PACKAGE_SHA256SUMS.txt` | *(baseline)* | *(snapshotted)* | Recorded in `RAW_LOGS/r1_original_baseline.json` | **YES** |
| `dist/releases/PACKAGE_CONTENTS.md` | *(baseline)* | *(snapshotted)* | Recorded in `RAW_LOGS/r1_original_baseline.json` | **YES** |
| `dist/releases/PACKAGE_BUILD_PROVENANCE.md` | *(baseline)* | *(snapshotted)* | Recorded in `RAW_LOGS/r1_original_baseline.json` | **YES** |

All original `release/` files (`10` files including `RELEASE_MANIFEST.json` `9/9`) and all `phase_7_10_portable_release_v0.1.0/` evidence files (`15` files including `RAW_LOGS/`) were snapshotted into [RAW_LOGS/r1_original_baseline.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_original_baseline.json) prior to remediation and re-verified unmodified after R1 completion.
