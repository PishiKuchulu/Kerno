# Regression & Historical Preservation Report — Phase 7.10

**Result:** **`PASS`** (`P710-016`, `P710-017`)

---

## 1. Mandatory Regression Suite Results

| Check / Command | Exit Code | Live Result | Baseline Match? |
|---|---:|---|---|
| `cargo fmt --all -- --check` | **`0`** | **PASS** *(task-2863)* | Exact match |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | **`0`** | **PASS** *(task-2863)* | Exact match |
| `cargo test --workspace --offline` | **`0`** | **`41` suites, `118 passed; 0 failed; 0 ignored`** *(task-2864; pre-existing harmless MinGW `.rsrc` duplicate-manifest warning)* | Exact match (`118/118`) |
| `npm.cmd run typecheck` (`apps/command-desktop`) | **`0`** | **PASS (`tsc --noEmit`)** *(task-2865)* | Exact match |
| `npm.cmd test` (`apps/command-desktop`) | **`0`** | **PASS — `1` file, `5 passed (5)`**, `9.45s` *(task-2865)* | Exact match (`5/5`) |
| internal-governance runtime dependency scan (`release/`, `crates/`, `apps/`, `Cargo.toml`) | **`0`** | **`0` hits (`GOVERNANCE_HITS = 0`)** | Exact match (`0`) |
| Core GGUF files scan | **`0`** | **`0` files (`GGUF = 0`)** | Exact match (`0`) |
| Release binary hash verification | **`0`** | **`4/4` unchanged** (`kerno.exe`, `kerno-desktop.exe`, `WebView2Loader.dll`, `SHA256SUMS.txt`) | Exact match |
| `release/RELEASE_MANIFEST.json` | **`0`** | **`9/9` match disk** | Exact match |
| ZIP content & path safety audit | **`0`** | **`PASS`** (`0` bad paths, `0` dups, `0` symlinks, `0` forbidden, `crc=null`, dual-build `true`) | New gate PASS |
| Extracted-package hash verification | **`0`** | **`11/11`** files + **`10/10`** internal `PACKAGE_SHA256SUMS.txt` | New gate PASS |
| Extracted CLI & Desktop first-run | **`0`** | **`13/13` CLI cmds + Desktop FirstRun/EN↔FA/Close/Relaunch PASS** | New gate PASS |

---

## 2. Historical Preservation Audit (Zero Modifications)

| Protected Archive / Baseline | Verified Result |
|---|---|
| `phase_7_9_remediation_v0.1.0/RAW_LOGS/baseline_before.json` (covers Phase 6, 7, 7.5, 7.6, 7.7, 7.8, cleanup, 7.9 Audit, source, lockfiles) | **`527 / 527` unchanged** |
| `release_binaries_before` (3 binaries + `SHA256SUMS.txt`) | **`4 / 4` unchanged** |
| `docs/evaluation/dual_offline_policy_v0.1.0/` (incl. untouched `P79_010_WAIVER_PROPOSAL.md`) | **`12 / 12` unchanged** |
| `docs/evaluation/core_release_authorization_v0.1.0/` (incl. `RELEASE_EVIDENCE_MANIFEST.json`) | **`7 / 7` docs verified (`8 / 8` total files)** |
| `release/RELEASE_MANIFEST.json` artifacts | **`9 / 9` match disk** |
