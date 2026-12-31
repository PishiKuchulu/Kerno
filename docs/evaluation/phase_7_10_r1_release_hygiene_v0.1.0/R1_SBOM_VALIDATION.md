# R1 SBOM Official Schema Validation Report

**Gate Reference:** `R1-010`  
**Status:** **`PASS`** (`valid: true`, `error_count: 0`)  
**Raw Log:** [RAW_LOGS/r1_sbom_validation.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_sbom_validation.json)

---

## 1. Official Schemas Fetched & Archived Locally

Source: `https://raw.githubusercontent.com/CycloneDX/specification/master/schema/` (recorded in [RAW_LOGS/r1_schema_sources.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_schema_sources.json)):

| Schema File | Size (bytes) | SHA-256 |
|---|---:|---|
| `schemas/bom-1.5.schema.json` | `164,708` | `2d956c1d05c092695457a91f3b5c57c749793c013ec224a0935807cfc8ae4480` |
| `schemas/spdx.schema.json` | `63,418` | `4b345e2329f209f34e960ae2a8e7cb46a166907e6a45e94978565925dc47b359` |
| `schemas/jsf-0.82.schema.json` | `8,058` | `8bae002c25e723db7ee1f26afde680ae1a2b1a8f6b4b4b0fd65dc3becb090aae` |

## 2. Validator & Result

- **Validator Tool:** Standalone offline Rust binary built with `jsonschema 0.67.0` (`rustc 1.100.1`, JSON Schema **Draft-07**) using a custom offline `Retrieve` implementation resolving `spdx.schema.json` and `jsf-0.82.schema.json` strictly from the archived files above.
- **Target File:** `dist/releases/R1_SBOM.cdx.json` (`562,979` B, SHA-256 `d4837f4e6d687377bf2f740c0378a7e9824f0d5ad5d45cafe025bbd8ab8d9fce`)
- **Command Exit Code:** **`0`**
- **Validation Output:**
  ```json
  {
    "error_count": 0,
    "errors_sample": [],
    "sbom_path": "dist/releases/R1_SBOM.cdx.json",
    "schema": "bom-1.5.schema.json + spdx.schema.json + jsf-0.82.schema.json",
    "valid": true,
    "validator": "jsonschema 0.67.0 (Rust, Draft-07, offline)"
  }
  ```
- Temporary validator build directory (`%TEMP%\KernoR1SbomValidator`) was removed after verification.
