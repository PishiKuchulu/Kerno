# Stages L & M — Determinism, Load, Latency & Memory Footprint Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`

## Stage L1 — Deterministic Repeatability (`100` Diverse Inputs × `20` Iterations = `2,000` Runs)

| Metric | Result | Gate | Status |
|---|---:|---:|---|
| Unique Inputs Tested (fa / en / mixed / negated / adversarial / compound) | `100` | ≥ 100 | **PASS** |
| Iterations per Input | `20` | ≥ 20 | **PASS** |
| Total Runs Executed | **`2,000`** | ≥ 2,000 | **PASS** |
| Exact Tuple Matches (`lang`, `route`, `status`, `intent`, `risk`, `steps`, `entities`, `llm`) | **`2,000 / 2,000 (100.0%)`** | **100%** | **PASS** |
| Divergences Observed | **`0`** | **0** | **PASS** |

## Stage L2 — 1,000-Request Sequential Load & Memory Leak Check

| Metric | Measured Value |
|---|---:|
| Cold `CommandApplication::initialize_ephemeral` | `10.06 ms` |
| Cold First `interpret_request` | `11.86 ms` |
| Sequential Load Volume | `1,000` requests (`0` errors) |
| Total Sequential Wall Time | `1724.41 ms` |
| Sustained In-Process Throughput | **`579.9 req/s`** |
| Process WorkingSet64 Before 1,000 Requests | `26,705,920` B (`25.47 MiB`) |
| Process WorkingSet64 After 1,000 Requests | `26,722,304` B (`25.48 MiB`) |
| **Net WorkingSet Delta (`1,000` requests)** | **`+16,384` B (`+16 KiB` — Zero Memory Leak)** |

## Stage M — Per-Stage In-Process Latency Breakdown (`1,000` Requests, Microseconds)

| Pipeline Stage | p50 (µs) | p95 (µs) | p99 (µs) | max (µs) | mean (µs) |
|---|---:|---:|---:|---:|---:|
| `entity_extract` | 67 | 102 | 175 | 412 | 69.9 |
| `fast_nlp` | 491 | 715 | 986 | 1,203 | 415.1 |
| `language_detect` | 7 | 16 | 27 | 73 | 8.5 |
| `normalize` | 8 | 16 | 27 | 74 | 9.0 |
| `planner` | 30 | 69 | 105 | 165 | 34.2 |
| `preprocess` | 16 | 32 | 54 | 147 | 17.6 |
| `semantic` | 0 | 150 | 205 | 361 | 16.1 |
| `total_pipeline` | 1,592 | 2,525 | 2,974 | 3,404 | 1605.7 |
| `validation` | 17 | 37 | 52 | 120 | 18.9 |

## CLI Subprocess Round-Trip vs In-Process Pipeline Latency (Separated Honestly)

| Suite | In-Process `pipeline_total_us` p50 / p95 / p99 | End-to-End CLI Process Spawn p50 / p95 / p99 |
|---|---:|---:|
| Phase 6 (`344` CLI spawns) | `6362 / 8635 / 12727 µs` | `37.88 / 82.1 / 122.96 ms` |
| Phase 7 (`514` CLI spawns) | `6157 / 8576 / 11294 µs` | `39.67 / 97.48 / 131.74 ms` |
| Challenge (`333` CLI spawns) | `6967 / 14103 / 20301 µs` | `58.03 / 110.8 / 139.45 ms` |

## Stage L3 — Extended 30-Minute Unattended Desktop Runtime Soak

- **Status:** **`BLOCKED`** — A 30-minute unattended wall-clock GUI soak cannot be executed inside a single synchronous audit turn without an external scheduled runner, and is recorded honestly as `BLOCKED` rather than extrapolated from the 10-second live launch + 1,000-request sequential load test.
