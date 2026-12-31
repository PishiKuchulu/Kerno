# SHA-256 Duplicate Analysis (`cleanup_v0.1.0`)

All duplicate checks were computed strictly by **SHA-256 content hash** (not filename matching). Source data: [baseline_snapshot.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/cleanup_v0.1.0/baseline_snapshot.json).

## 1. Confirmed Exact Duplicates: `target/release/` vs. Staged `release/` (`DUPLICATE_CONFIRMED`)

| Size (Bytes) | Canonical Copy (PRESERVED) | Duplicate Copy (REMOVED) | Verification |
|---:|---|---|---|
| `10,220,032` | `release/windows/kerno-desktop.exe` | `target/release/kerno-desktop.exe` | Exact SHA-256 match |
| `6,412,288` | `release/cli/windows-x86_64/kerno.exe` | `target/release/kerno.exe` | Exact SHA-256 match |
| `160,880` | `release/windows/WebView2Loader.dll` | `target/release/WebView2Loader.dll` | Exact SHA-256 match |

All 3 canonical staged copies remain intact and verified against `release/SHA256SUMS.txt`.

## 2. Non-`target`, Non-`node_modules` Duplicates (`>= 1 KiB`)

| Size (Bytes) | SHA-256 Prefix | Paths | Classification & Action |
|---:|---|---|---|
| `126,000` | `e75979dc17f6` | `apps/command-desktop/src-tauri/gen/schemas/desktop-schema.json`, `apps/command-desktop/src-tauri/gen/schemas/windows-schema.json` | `SOURCE_OR_CONFIGURATION` (Tauri-generated capability schemas) — **BOTH PRESERVED** |

## 3. Obsolete Legacy Binaries (Removed with `target/debug` and `target/release`)
- `target/debug/command.exe` (`144.81 MiB`), `target/debug/farman.exe` (`191.46 MiB`), `target/debug/farman-desktop.exe` (`347.94 MiB`), `target/debug/kerno-eval-sandbox-runner.exe` (`168.05 MiB`), `target/release/farman.exe` (`19.92 MiB`), plus 8 disposable Phase 7–7.8 harness `.exe` binaries in `target/release/`.
- Zero duplicate historical evaluation archives or unique evidence ZIP files were removed.
