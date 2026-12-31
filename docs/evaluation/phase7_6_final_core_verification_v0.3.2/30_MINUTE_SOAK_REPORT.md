# Phase 7.6 — Genuine 30-Minute Extended Runtime Soak Report (`P76-SOAK-001..010`)

**Started:** `2026-12-27T08:52:28Z` | **Ended:** `2026-12-27T09:22:32Z`  
**Measured Wall Duration:** **`1803.6 s` (30.06 min)** | **Samples Recorded:** **`61`** (every 30s)  
**Raw Time Series:** `RAW_LOGS/soak_30min_timeseries.csv` | **Summary:** `RAW_LOGS/soak_30min_summary.json`  
**Temp Directory Cleaned:** `soak_temp_cleaned = True`

## 1. Concurrent Real Workloads Executed

1. **Staged Release Desktop (`release/windows/kerno-desktop.exe`):** Kept continuously alive for the full 30 minutes, then closed gracefully via `CloseMainWindow()` (`True|True`).
2. **Staged Release CLI (`release/cli/windows-x86_64/kerno.exe`):** **`1,050`** interleaved requests (`300` fa, `300` en, `150` mixed, `100` ambiguity, `100` explanation-vs-exec, `100` negation/contradiction) + **`50`** `doctor` calls (`1,100` total invocations).
3. **Long-Lived Release Rust Core SQLite Worker:** **`179`** cycles over `1800.0 s` with real SQLite audit DB (`soak_audit.db`), performing `1,790` `interpret_request` calls, `179` session create/correction/reset cycles, and `60` controlled sandbox file copy/verify/cleanup ops.

## 2. Measured Stability & Resource Summary

| Metric | Measured Value | Verdict |
|---|---|---|
| Desktop Alive All 61 Samples | **`True`** | **PASS** |
| Desktop Working Set (Start -> End / Peak) | `27,521,024` B -> `27,742,208` B (`+221,184` B / `+0.80%`), Peak `27,906,048` B | **PASS (Stable)** |
| Desktop Handles (Start -> End) | `338` -> `327` (`-11`) | **PASS (No leak)** |
| Desktop Network Sockets (Max TCP / UDP) | **`0` / `0`** | **PASS (Offline)** |
| Desktop Graceful Shutdown | **`True|True`** (`CloseMainWindow` -> exited) | **PASS** |
| CLI Requests / Doctor / Errors | `1,050` / `50` / **`0`** | **PASS** |
| CLI Round-Trip Latency (p50 / p95 / p99 / max) | **`24.42 / 46.63 / 107.65 / 496.89 ms`** | **PASS** |
| CLI `llm_invocations` | **`0`** | **PASS** |
| Worker Alive Samples 1..60 | **`True`** (exited cleanly right at `1800.0 s` before sample #61 at `1803.6 s`) | **PASS** |
| Worker Working Set (Start -> Last Alive Sample #60) | `22,097,920` B -> `23,994,368` B (`+1,896,448` B) | **PASS (Linear w/ 1,614 SQLite rows + cache)** |
| Worker Interpret Calls / Errors / LLM | `1,790` / **`0`** / **`0`** | **PASS** |
| Worker Stale Revocations Verified / Failed | **`179/179`** / **`0`** | **PASS** |
| Worker Sandbox Ops Verified / Failed | **`60`** / **`0`** | **PASS** |
| Worker SQLite Audit DB | `478` records, `1136` events; `1,290,240` B in-process (`1,454,080` B final CSV after checkpoint) | **PASS** |
| Sessions Created == Reset | `179` created == `179` reset | **PASS** |

*Honesty Note:* The Rust worker struct field `active_sessions_leaked: false` was set statically by the harness rather than queried from a private map counter; leak absence is supported by matching `sessions_created == sessions_reset` (`179 == 179`) and stable memory/handle trends.

## 3. Sampled 5-Minute Time-Series Checkpoints (Full 61 Rows in CSV)

| Elapsed (s) | Desk Alive | Desk WS (B) | Desk Handles | Desk Threads | TCP/UDP | Worker WS (B) | CLI Done | Doctor | Err | CLI p50/p95 (ms) | SQLite (B) |
|---:|---|---:|---:|---:|---|---:|---:|---:|---:|---|---:|
| 0.0 | True | 27,521,024 | 338 | 17 | 0/0 | 22,097,920 | 2 | 0 | 0 | 51.01/35.26 | 4,096 |
| 300.0 | True | 27,426,816 | 327 | 11 | 0/0 | 22,597,632 | 176 | 8 | 0 | 23.89/34.04 | 4,096 |
| 600.0 | True | 27,906,048 | 329 | 13 | 0/0 | 22,839,296 | 352 | 16 | 0 | 27.11/61.81 | 495,616 |
| 900.0 | True | 27,852,800 | 327 | 9 | 0/0 | 23,134,208 | 527 | 25 | 0 | 27.05/67.55 | 696,320 |
| 1200.0 | True | 27,742,208 | 327 | 9 | 0/0 | 23,347,200 | 702 | 33 | 0 | 25.59/56.36 | 901,120 |
| 1500.0 | True | 27,742,208 | 327 | 9 | 0/0 | 23,621,632 | 877 | 41 | 0 | 24.94/51.41 | 1,093,632 |
| 1800.0 | True | 27,742,208 | 327 | 9 | 0/0 | 0 | 1050 | 50 | 0 | 24.42/46.63 | 1,454,080 |
