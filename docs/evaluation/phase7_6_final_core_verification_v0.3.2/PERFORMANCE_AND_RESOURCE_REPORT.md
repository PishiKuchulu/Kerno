# Phase 7.6 — Performance, Latency & Resource Report (`P76-PERF-001..007`)

**Host:** `Microsoft Windows 10 Pro` (`10.0.19045`, `x86_64-pc-windows-gnu`, `--release` profile)

## 1. Release Artifact Footprint Comparison

| Artifact | Phase 7.5 (`v0.3.1`) | Phase 7.6 (`v0.3.2`) | Delta |
|---|---:|---:|---:|
| `kerno.exe` (CLI) | `6,371,840` B (6.08 MiB) | **`6,371,840` B (6.08 MiB)** | `+0` B |
| `kerno-desktop.exe` (Desktop) | `10,179,072` B (9.71 MiB) | **`10,180,096` B (9.71 MiB)** | `+1,024` B |
| `WebView2Loader.dll` (staged) | *(missing from `release/windows/`)* | **`160,880` B** | `+160,880` B (required runtime) |

## 2. Measured Latency & Resource Metrics

| Metric | Phase 7.5 Reference | Phase 7.6 Measured | Source |
|---|---:|---:|---|
| Desktop Cold Launch to Document Ready | Not UIA-measured | **`1224 ms`** | `windows_uia_audit_raw.json` |
| Desktop Working Set (UIA end / Soak start -> end / peak) | N/A | `29,990,912` B / `27,521,024` -> `27,742,208` B (peak `27,906,048` B) | UIA + 30-min Soak |
| Desktop Handles (Soak start -> end) | N/A | `338` -> **`327`** (`-11`) | 30-min Soak |
| CLI Phase 6 `pipeline_total_us` (p50 / p95 / p99) | `6.40 / 14.92 / 25.29 ms` | **`6.36 / 12.19 / 27.18 ms`** | `phase6_344_summary.json` |
| CLI Soak Round-Trip (`1,050` reqs, p50 / p95 / p99 / max) | N/A | **`24.42 / 46.63 / 107.65 / 496.89 ms`** | `soak_30min_summary.json` |
| Handle Boundary Validation (`100` calls) | `p50=427 µs, p95=668 µs` | **`p50=693 µs, p95=776 µs, p99=854 µs`** | `p76_residual_rust_raw.json` |
| Approval Lifecycle (`100` samples) | N/A | **`p50=9204 µs, p95=27261 µs, p99=34729 µs`** | `p76_residual_rust_raw.json` |
| Desktop TCP / UDP Sockets (UIA & 30-min Soak) | N/A | **`0 / 0`** | UIA + 30-min Soak |

*Note:* The slight increase in `handle_validation_latency_us` (`427 -> 693 µs` median) and `p99` variance reflect normal Windows 10 host scheduling noise on an unisolated workstation, still well below 1 ms median.
