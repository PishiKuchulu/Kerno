# R1 Third-Party License Inventory Report

**Gate Reference:** `R1-013`  
**Generated Inventory Artifact:** [dist/releases/R1_THIRD_PARTY_LICENSES.md](file:///C:/Users/Farzad/Desktop/Kerno/dist/releases/R1_THIRD_PARTY_LICENSES.md) (packaged inside R1 ZIP as `LICENSES/THIRD_PARTY_LICENSES.md`)  
**Raw Audit Data:** [RAW_LOGS/r1_license_audit.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_r1_release_hygiene_v0.1.0/RAW_LOGS/r1_license_audit.json)  
**Status:** **`PASS`**

---

## Verified Component Counts (Runtime-Shipped vs Build/Dev)

| Category | Count |
|---|---:|
| Runtime-linked Rust crates (`x86_64-pc-windows-gnu` normal non-proc-macro closure) | **`235`** |
| Runtime-bundled npm packages (`@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `lucide-react`, `react`, `react-dom`, `scheduler`) | **`6`** |
| Runtime-redistributable native DLL (`WebView2Loader.dll` `1.0.3800.47`, Microsoft) | **`1`** |
| **Total Runtime-Shipped Third-Party Components** | **`242`** |
| Build-only Rust crates (build scripts & proc-macros; not runtime-linked) | `66` |
| Dev-only Rust crates (not shipped) | `1` |
| Dev-only npm packages (not bundled into Vite `dist/`) | `208` |
| GPL / AGPL / LGPL runtime components | **`0`** |
| MPL-2.0 runtime components (weak copyleft; source-availability notices included) | **`4`** (`cssparser`, `dtoa-short`, `option-ext`, `selectors`) |
| Unknown-license runtime components | **`0`** |

*Legal note: Technical provenance inventory only; not formal legal advice.*
