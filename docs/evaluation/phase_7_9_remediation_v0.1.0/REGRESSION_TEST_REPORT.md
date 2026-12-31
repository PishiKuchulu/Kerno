# Regression Test Report (`phase_7_9_remediation_v0.1.0`)

| Check / Command | Working Dir | Exit Code | Result | Baseline Comparison |
|---|---|---:|---|---|
| `cargo fmt --all -- --check` | Repo root | `0` | **PASS** | Unchanged |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | Repo root | `0` | **PASS** ([RAW_LOGS/clippy.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/RAW_LOGS/clippy.txt)) | Unchanged |
| `cargo test --workspace --offline` | Repo root | `0` | **PASS** — **`41` suites, `118 passed; 0 failed; 0 ignored`** ([RAW_LOGS/cargo_test.txt](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_remediation_v0.1.0/RAW_LOGS/cargo_test.txt)) | Exact match (`118/118`) |
| `npm.cmd run typecheck` | `apps/command-desktop` | `0` | **PASS** | Unchanged |
| `npm.cmd test` | `apps/command-desktop` | `0` | **PASS** — Vitest **`5 / 5`** | Exact match (`5/5`) |
| `release/RELEASE_MANIFEST.json` verification | Repo root | `0` | **PASS** — **`9 / 9`** entries match disk, `0` missing | Fixed from Phase 7.9 FAIL |
| `release/SHA256SUMS.txt` verification | Repo root | `0` | **PASS** — **`3 / 3`** match disk; binaries unchanged | Unchanged |
| Documentation consistency checks | Repo root | `0` | **PASS** — zero stale Stage 5 sizes; `WebView2Loader.dll` & `10.0.19045` verified | Fixed from Phase 7.9 FAIL |
| internal-governance runtime dependency check | Repo root | `0` | **PASS** — `GOVERNANCE_HITS = 0` | Exact match (`0`) |
| Core Edition GGUF / model weights check | Repo root | `0` | **PASS** — `GGUF = 0` | Exact match (`0`) |
| Historical & immutable file preservation | Repo root | `0` | **PASS** — **`527 / 527`** immutable unchanged; pre-check vs Phase 7.9 **`501 / 501`** | Exact match (`0` mismatches) |
