# Final Cleanup Report & Remaining Opportunities (`cleanup_v0.1.0`)

## Acceptance Gate Matrix (`CLN-001` – `CLN-018`)

| Gate | Requirement | Status |
|---|---|---|
| `CLN-001` | Workspace size measured before and after | **PASS** (`31.4283 GiB` → `0.4028 GiB` immediate / `1.5467 GiB` incl. IDE auto-regen) |
| `CLN-002` | Largest files and directories identified | **PASS** (`baseline_snapshot.json`) |
| `CLN-003` | All deleted files classified as safe | **PASS** (`SAFE_REGENERABLE`, `SAFE_TEMPORARY`, `DUPLICATE_CONFIRMED`) |
| `CLN-004` | No protected source files deleted | **PASS** (`485/485` verified) |
| `CLN-005` | No internal governance files deleted | **PASS** (`internal-governance-archive.zip` & `docs/internal-governance-matrix.md` intact) |
| `CLN-006` | No historical evaluation evidence deleted | **PASS** (all 7 prior evaluation dirs intact) |
| `CLN-007` | No frozen dataset or test labels modified | **PASS** (`485/485` SHA-256 unchanged) |
| `CLN-008` | Release binaries preserved | **PASS** (`release/` untouched, `3/3` hashes matched) |
| `CLN-009` | Protected SHA-256 hashes unchanged | **PASS** (`485/485`, `0` mismatches, `0` missing) |
| `CLN-010` | No global developer environment damage | **PASS** (zero global caches/settings modified) |
| `CLN-011` | Rust dependency resolution remains valid | **PASS** (`cargo metadata --locked --offline` EXIT 0) |
| `CLN-012` | Frontend dependency resolution remains valid | **PASS** (`package-lock.json` intact, `tsc` + Vitest EXIT 0) |
| `CLN-013` | Applicable Rust tests pass | **PASS** (`41` suites, `118/118`, EXIT 0) |
| `CLN-014` | Applicable frontend tests pass | **PASS** (`5/5` Vitest, EXIT 0) |
| `CLN-015` | Core remains operational without local AI | **PASS** (`kerno_core`, `core_ready=true`, `llm_invoked=false`) |
| `CLN-016` | internal-governance runtime contamination remains zero | **PASS** (`GOVERNANCE_RUNTIME_HITS=0`) |
| `CLN-017` | Actual recovered space is reported | **PASS** (`33,313,375,756` B / `31.0255 GiB`) |
| `CLN-018` | Cleanup manifest is complete | **PASS** ([DELETED_FILES_MANIFEST.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/cleanup_v0.1.0/DELETED_FILES_MANIFEST.json)) |

## Intentionally Preserved Items
- **All source, tests, schemas, configs, lockfiles (`Cargo.lock`, `package-lock.json`), `apps/command-desktop/dist/`** (`0.32 MiB`, required by Tauri `frontendDist`).
- **All internal governance artifacts** (`internal-governance-archive.zip`, `docs/internal-governance-matrix.md`, ADRs, security docs).
- **All historical evaluation & security archives** (`docs/evaluation/core_intelligence_v0.1.0/` through `phase_7_8_closeout_v0.1.0/`).
- **All qualified Release artifacts** (`release/`).
- **`apps/command-desktop/node_modules/`** (`117.75 MiB`) — preserved so frontend tests & typecheck remain 100% reproducible offline without network access.
- **Tauri-generated capability schemas** (`desktop-schema.json`, `windows-schema.json`).

## Model Files Inventory
- Zero `.gguf` or model weight `.bin` files exist anywhere inside the Kerno workspace.

## Remaining Optional Cleanup Opportunities (Require Owner Action / Approval)
1. **`target/debug/`** (`1.3910 GiB` currently after IDE `rust-analyzer` reload; `253.73 MiB` of 22 proc-macro DLLs were locked during cleanup) — closing the IDE and running `Remove-Item -Recurse -Force target\debug` recovers this temporarily, though `rust-analyzer` will regenerate it whenever the workspace is reopened in an IDE.
2. **`apps/command-desktop/node_modules/`** (`117.75 MiB`) — safe to delete ONLY if you are willing to run `npm ci` online before future frontend builds/tests.
3. **`internal-governance-archive.zip`** (`475,487` B) — preserved untouched as an authorized governance archive; do not delete unless separately archived and authorized by the project owner.
