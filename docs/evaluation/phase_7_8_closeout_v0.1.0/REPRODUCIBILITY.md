# Phase 7.8 — Reproducibility Guide

## Environment & Provenance
- **Host OS:** Windows 10 Pro `10.0.19045` (x86_64, NTFS)
- **Developer Mode:** `AllowDevelopmentWithoutDevLicense = 1` (pre-existing host configuration; not modified)
- **Admin Elevation:** `False`
- **Git Status:** Non-Git workspace (`is_git_repo = false`); artifact correspondence established via SHA-256 checksums.
- **Configuration:** `KERNO_CORE` (`enable_local_llm_fallback = false`, no GGUF, no `llama.cpp`, no cloud AI).

## Staged Release Artifacts (`release/SHA256SUMS.txt`)

| Artifact | Size (bytes) | SHA-256 |
|---|---:|---|
| `release/cli/windows-x86_64/kerno.exe` | `6,412,288` | `ea7727358cadf575da15bf2831c5bae671c149bd03f75c52b4cb72d61061eb66` |
| `release/windows/kerno-desktop.exe` | `10,220,032` | `0a67b531dcb438722884502ee2068e995e980450650d2c8d0e8e01e607e59c64` |
| `release/windows/WebView2Loader.dll` | `160,880` | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` |

## Exact Verification Commands (PowerShell 5.1)

```powershell
# 1. Static & unit/integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
Set-Location 'apps\command-desktop'; npm.cmd run typecheck; npm.cmd test; Set-Location '..\..'

# 2. Release build
cargo build --release -p command-cli -p command-desktop

# 3. Real Windows Symbolic Link Audits (requires Developer Mode or SeCreateSymbolicLinkPrivilege)
python docs/evaluation/phase7_6_final_core_verification_v0.3.2/run_windows_symlink_audit.py
python docs/evaluation/phase_7_8_closeout_v0.1.0/run_extended_symlink_audit.py

# 4. Frozen CLI regression suites, Phase 7.7 corpus, Phase 7.8 adversarial corpus, preservation check
python docs/evaluation/phase_7_8_closeout_v0.1.0/run_phase7_8_eval.py
```

## Notes on Determinism Check
`run_phase7_8_eval.py` initially compared raw `steps[i].action` JSON including ephemeral `$step:<uuid>` / `from_step_id` identifiers generated on each invocation of the 5-step `file.sort` pipeline (`199` raw UUID diffs out of 2,000 runs). Canonicalizing UUIDs (`RAW_LOGS/determinism_canonical_2000.json`) verified **`2,000 / 2,000`** identical structural/semantic results with `0` mismatches and `0` LLM invocations.
