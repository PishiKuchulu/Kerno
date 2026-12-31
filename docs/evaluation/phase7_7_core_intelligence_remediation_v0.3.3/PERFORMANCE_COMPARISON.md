# KERNO — Performance, Determinism & Artifact Size Comparison (`v0.3.2` → `v0.3.3`)

| Metric | Phase 7.6 (`v0.3.2`) | Phase 7.7 (`v0.3.3`) |
|---|---:|---:|
| CLI Binary Size (`kerno.exe`) | `6,371,840` B (6.08 MiB) | **`6,391,296` B (6.10 MiB)** |
| Desktop Binary Size (`kerno-desktop.exe`) | `10,180,096` B (9.71 MiB) | **`10,199,040` B (9.73 MiB)** |
| `WebView2Loader.dll` | `160,880` B | `160,880` B |
| In-Process Warm `p50` (`1,000` reqs) | `1,641 µs` (P7.5 ref) | **`1843 µs`** |
| In-Process Warm `p95` (`1,000` reqs) | `2,778 µs` (P7.5 ref) | **`2728 µs`** |
| In-Process Warm `p99` (`1,000` reqs) | `3,130 µs` (P7.5 ref) | **`3248 µs`** |
| New `PHASE7_7_CORPUS` CLI Wall (`476` reqs, p50/p95) | N/A | **`28.38 / 34.97 ms`** |
| Determinism (`100 × 20` / `10 × 200`) | 2,000/2,000 (100.0%) | **`2000/2000` (100.0%)** |

### Per-Stage In-Process Latency Breakdown (`1,000` Requests, µs)
| Stage | p50 (µs) | p95 (µs) | p99 (µs) | max (µs) |
|---|---:|---:|---:|---:|
| `preprocess` | 30 | 59 | 81 | 147 |
| `language_detect` | 15 | 29 | 40 | 73 |
| `normalize` | 15 | 30 | 40 | 74 |
| `entity_extract` | 83 | 125 | 189 | 285 |
| `fast_nlp` | 623 | 968 | 1204 | 1589 |
| `semantic` | 0 | 5 | 5 | 10 |
| `planner` | 44 | 93 | 137 | 201 |
| `validation` | 26 | 51 | 89 | 175 |
| **`total_pipeline`** | **1843** | **2728** | **3248** | **3972** |
