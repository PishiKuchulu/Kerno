# R1 Software Bill of Materials (SBOM) Report

**Gate References:** `R1-009`, `R1-011`, `R1-012`  
**Generated Artifact:** [dist/releases/R1_SBOM.cdx.json](file:///C:/Users/Farzad/Desktop/Kerno/dist/releases/R1_SBOM.cdx.json) (packaged inside R1 ZIP as `SBOM/kerno-0.1.0-r1-windows-x64.cdx.json`)  
**Raw Generation Log:** [RAW_LOGS/r1_sbom_generation.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_sbom_generation.json)

---

## 1. Comparison: Original Phase 7.10 SBOM vs R1 Target-Specific SBOM

| Metric | Original Phase 7.10 SBOM | R1 Windows x64 SBOM |
|---|---:|---:|
| Format / Spec Version | CycloneDX `1.5` | CycloneDX `1.5` |
| Serial Number | Absent | `urn:uuid:41f90382-264b-43d0-aff1-dcdc1b3c3d5d` |
| Total Components | `684` *(included unused Linux/macOS crates)* | **`531`** *(exact `x86_64-pc-windows-gnu` graph + npm + `WebView2Loader.dll`)* |
| `scope: "required"` (runtime/workspace) | Not distinguished | **`256`** (`14` workspace + `235` Rust runtime-linked + `6` npm runtime + `1` `WebView2Loader.dll`) |
| `scope: "excluded"` (build-only / dev-only) | Not distinguished | **`275`** (`66` Rust build-only + `1` Rust dev-only + `208` npm devDependencies) |
| `dependencies` array entries | **`0` (empty!)** | **`532`** |
| Total dependency edges (`dependsOn`) | **`0`** | **`1,094`** |
| Referential integrity check | N/A | **`PASS` (`true` — 100% of edges resolve to valid `bom-ref`)** |
| Official CycloneDX 1.5 JSON Schema validation | Not performed | **`PASS` (`0` errors — see `R1_SBOM_VALIDATION.md`)** |

## 2. File Metadata & Generation Provenance
- **File Size:** `562,979` bytes
- **SHA-256:** `d4837f4e6d687377bf2f740c0378a7e9824f0d5ad5d45cafe025bbd8ab8d9fce`
- **Generated At:** `2026-12-29T11:34:40Z`
- **Inputs:**
  - `cargo metadata --offline --format-version 1 --filter-platform x86_64-pc-windows-gnu` (`cargo 1.100.1`)
  - `apps/command-desktop/package-lock.json` (`lockfileVersion 3`)
  - Official `Microsoft.Web.WebView2 1.0.3800.47` NuGet verification of `WebView2Loader.dll` (`86545b66...`)
- **Tool:** `kerno-r1-sbom-generator (Python 3.14.10)` — zero fabricated edges, authors, or licenses.

## 3. Documented Limitations
- Transitive C libraries statically bundled inside `libsqlite3-sys` (`sqlite3`) are represented by the `pkg:cargo/libsqlite3-sys@0.30.1` crate node rather than synthetic unverified sub-components.
- The separately installed OS **Microsoft Edge WebView2 Runtime** (`msedgewebview2.exe`) is **not** shipped in the ZIP and therefore is **not** listed as a bundled component; only the redistributed **`WebView2Loader.dll` `1.0.3800.47`** is included.
