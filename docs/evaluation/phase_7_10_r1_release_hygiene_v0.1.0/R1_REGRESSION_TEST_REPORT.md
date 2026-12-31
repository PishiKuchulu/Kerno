# R1 Regression Test & Preservation Report

**Gate References:** `R1-019`, `R1-021`  
**Status:** **`PASS`**

---

## 1. Mandatory Regression Suites

| Suite / Command | Exit Code | Actual Result |
|---|---:|---|
| `cargo fmt --all -- --check` | **`0`** | **PASS** *(task-2988)* |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | **`0`** | **PASS** *(task-2988)* |
| `cargo test --workspace --offline` | **`0`** | **`41` suites, `118 passed; 0 failed; 0 ignored`** *(task-2989; pre-existing harmless MinGW `.rsrc` duplicate-manifest warning)* |
| `npm.cmd run typecheck` (`apps/command-desktop`) | **`0`** | **PASS (`tsc --noEmit`)** *(task-2990)* |
| `npm.cmd test` (`apps/command-desktop`) | **`0`** | **PASS — `1` file, `5 passed (5)`**, `8.67s` *(task-2990)* |
| `npm.cmd run build` (`apps/command-desktop`) | **`0`** | **PASS (`vite build` `dist/` in `4.05s`)** *(task-2930)* |
| `cargo build --release --offline --locked -p command-cli -p command-desktop` (remapped) | **`0`** | **PASS (`14m 17s`)** *(task-2936)* |

## 2. Historical & Governance Preservation Audit

| Protected Archive / Baseline | Result |
|---|---|
| Original Phase 7.10 ZIP + 4 sidecars (`dist/releases/`) | **`5 / 5` unchanged** (`7,695,026` B, `2b4d2cb3...`) |
| Original `release/` directory (incl. `RELEASE_MANIFEST.json` `9/9`) | **`10 / 10` unchanged** |
| Phase 7.10 evidence (`phase_7_10_portable_release_v0.1.0/`) | **`15 / 15` unchanged** |
| Immutable baseline (`phase_7_9_remediation_v0.1.0/RAW_LOGS/baseline_before.json`) | **`527 / 527` unchanged** |
| Core release authorization (`core_release_authorization_v0.1.0/`) | **`7 / 7` docs unchanged** |
| internal-governance runtime dependency hits (`crates/`, `apps/`) | **`0`** |
| Core GGUF files | **`0`** |
