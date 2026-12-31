# Release Artifact Integrity Report (`cleanup_v0.1.0`)

## Staged Qualified Release Artifacts (`release/SHA256SUMS.txt`)

| Artifact | Exists? | Size (Bytes) | Expected & Actual SHA-256 | Match? |
|---|---|---:|---|---|
| `release/cli/windows-x86_64/kerno.exe` | `true` | `6,412,288` | `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66` | **PASS** |
| `release/windows/kerno-desktop.exe` | `true` | `10,220,032` | `0a67b531dcb438722884502ee2068e995e980450650d2c8d0e8e01e607e59c64` | **PASS** |
| `release/windows/WebView2Loader.dll` | `true` | `160,880` | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` | **PASS** |

- `release/RELEASE_MANIFEST.json`: **Preserved untouched** (historical Stage 5 manifest).
- `release/SHA256SUMS.txt`: **Preserved untouched** — `3 / 3` hashes verified after every cleanup batch.

## Clean-Slate Rebuild Comparison (Preserved vs. Rebuilt)

Staged release binaries were **NOT** overwritten by the validation rebuild.

| Binary | Staged Size | Rebuilt Size | Staged SHA-256 | Rebuilt SHA-256 (`%TEMP%\KernoCleanupVerifyTarget`) |
|---|---:|---:|---|---|
| `kerno.exe` | `6,412,288` B | `6,412,288` B | `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66` | `9d0f7b952571beb70fbecbd1de5fb37238216c73fd33e60f1f9d314315e3e81e` |
| `kerno-desktop.exe` | `10,220,032` B | `10,220,032` B | `0a67b531dcb438722884502ee2068e995e980450650d2c8d0e8e01e607e59c64` | `527619b0dd049c0b22f407b5cd759ccbfdd0940cd2c558cd57152098a5b311d3` |

Exact byte sizes match (`+0` B diff). Different SHA-256 digests are expected because `CARGO_TARGET_DIR` differed (`%TEMP%\KernoCleanupVerifyTarget` vs `target/`) and PE/COFF binaries linked with MinGW-w64 embed build timestamps/paths.

## Core-Only & Internal-Governance Runtime Hygiene
- `doctor`: `product_name = "Kerno"`, `operating_configuration = "kerno_core"`, `core_ready = true`, `model_status.state = "not_installed"`.
- `interpret "Show system information."`: `route = "fast_nlp"`, `status = "interpreted"`, `intent = "system.info"`, `llm_invoked = false`.
- `GOVERNANCE_RUNTIME_HITS = 0` across `crates/`, `apps/`, and `Cargo.toml`.
- Zero `.gguf` / model weight files present anywhere in the workspace.
