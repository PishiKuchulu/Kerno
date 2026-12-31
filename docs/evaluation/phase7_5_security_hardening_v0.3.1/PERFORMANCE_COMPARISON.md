# Phase 7.5 — Performance, Overhead & Stability Comparison

**Host:** Windows 11 x64 (`x86_64-pc-windows-gnu`, `--release` profile with LTO & `opt-level = "s"`)

## Before vs After Comparison

| Metric | Phase 7 Baseline (`v0.2.0`) | Extreme Audit (`v0.3.0`) | Phase 7.5 Hardened (`v0.3.1`) |
|---|---:|---:|---:|
| Cold `CommandApplication` Init | — | 10.06 ms | **6.13 ms** |
| Cold First `interpret_request` | — | 11.86 ms | **6.5 ms** |
| In-Process Warm `p50` (1,000 reqs) | 1.69 ms | 1.59 ms | **1.64 ms** |
| In-Process Warm `p95` (1,000 reqs) | 2.63 ms | 2.52 ms | **2.78 ms** |
| In-Process Warm `p99` (1,000 reqs) | 2.73 ms | 2.97 ms | **3.13 ms** |
| Sustained Throughput (1,000 reqs) | — | 579.9 req/s | **575.7 req/s** |
| WorkingSet Delta (1,000 reqs) | — | +16,384 B | **+61,440 B** (Zero leak) |
| CLI Phase 6 `pipeline_total_us` p50 / p95 / p99 | 4.39 / 6.95 / 7.28 ms | 6.36 / 8.63 / 12.73 ms | **6.40 / 14.92 / 25.29 ms** |
| **Handle-Based Path Validation (`100` calls)** | N/A | N/A | **`p50 = 427 µs`, `p95 = 668 µs`** |
| Determinism (`100 × 20`) | 60/60 (100%) | 2,000/2,000 (100%) | **2000/2000 (100.0%)** |
| Binary Size: CLI / Desktop | 6.04 MiB / 9.67 MiB | 6.04 MiB / 9.67 MiB | **`6.08` MiB / `9.71` MiB** |

## Per-Stage In-Process Latency Breakdown (`1,000` Requests, µs)

| Stage | p50 (µs) | p95 (µs) | p99 (µs) | max (µs) | mean (µs) |
|---|---:|---:|---:|---:|---:|
| `entity_extract` | 65 | 97 | 159 | 394 | 69.7 |
| `fast_nlp` | 508 | 720 | 1,198 | 1,488 | 376.5 |
| `language_detect` | 10 | 19 | 28 | 51 | 11.1 |
| `normalize` | 10 | 20 | 29 | 51 | 11.5 |
| `planner` | 34 | 70 | 111 | 207 | 36.9 |
| `preprocess` | 20 | 39 | 58 | 103 | 22.7 |
| `semantic` | 0 | 0 | 0 | 0 | 0.0 |
| `total_pipeline` | 1,641 | 2,778 | 3,130 | 3,531 | 1634.6 |
| `validation` | 18 | 39 | 72 | 274 | 20.5 |
