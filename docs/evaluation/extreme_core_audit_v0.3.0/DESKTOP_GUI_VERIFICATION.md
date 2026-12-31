# Stage N — Desktop GUI Binary, Frontend & IPC Verification Report

**Run ID:** `audit_v0.3.0_20261226T172208Z`  
**Tested Release Desktop Executable:** `release/windows/kerno-desktop.exe` (`10,141,696` bytes / `9.67 MiB`, SHA-256 `4c4ea8ea00bb84f33ffb6ca68b0cad9c04e6dd9fb445c3469ead28ef4b996031`)

## What Was Directly Verified (Evidence-Backed)

| Verification Layer | Method | Observed Result | Status |
|---|---|---|---|
| Release Desktop Binary Launch | Spawned `release/windows/kerno-desktop.exe` (PID `2328`) | Process launched cleanly, remained alive at t=6s (`True`) and t=10s (`True`), flat memory at `13.74 MiB` (`14,409,728` B), zero TCP/UDP sockets, terminated cleanly | **PASS** |
| Embedded Frontend Assets | Verified `tauri-build` embedded `dist/` bundle (no localhost dev server required) + confirmed by user's live Windows 11 desktop capture (`Kerno` window rendering History, Persian RTL rows, `Kerno Core Ready`, `Optional AI: Not Installed`, `Offline-First`) | Native WebView2 renders bundled offline UI | **PASS** |
| TypeScript Strict Type Check | `npm.cmd run typecheck` (`tsc --noEmit`) | Exit code `0` (`5.29s`) | **PASS** |
| React Component & IPC Workflow Tests | `npm.cmd test` (`vitest run`) | **5 / 5 passed** (Home dashboard, 7-section navigation, Persian/English mixed chat, approval modal + rejection + bound execution, structured backend IPC errors) | **PASS** |
| Backend IPC Integration (`DesktopIpcBridge` / `CommandApplication`) | `cargo test --workspace` + 100-scenario `submit_proposal_in_session` stress harness | **98 / 98 Rust tests pass**; shared `CommandApplication` enforces identical CLI/Desktop security rules | **PASS** |

## What Was NOT Verified & Honestly Marked `BLOCKED`

| Interactive GUI Test Area | Status | Reason |
|---|---|---|
| Automated Win32 UIA click-through across all 7 desktop tabs (RTL/LTR live toggle, modal click, resize, keyboard shortcuts) | **`BLOCKED`** | No headless Windows UI Automation (WinAppDriver / FlaUI / Playwright-WebView2) driver is installed in this environment; note also that in non-interactive subprocess spawn `MainWindowTitle` read `""` because the test shell runs without interactive foreground window focus. |
| 30-Minute Unattended Desktop Runtime Soak (Stage L3) | **`BLOCKED`** | Requires an external long-running interactive desktop session outside a single synchronous audit turn. |

Per Audit Rule 20, backend/IPC and Vitest verification are **never** conflated with full interactive native GUI automation.
