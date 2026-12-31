# ADR-002: Tauri 2 Desktop Architecture & Staged WebView Runtime Activation

- **Status:** Accepted
- **Date:** 2026-12-25
- **Stage:** Stage 1 (Project Foundation & Governance)

## Context

COMMAND requires a lightweight, cross-platform (Windows, Linux, macOS) desktop GUI written in TypeScript + React sharing the Rust application core, with strong security isolation and RTL/LTR Persian-English support. Stage 1 must establish verifiable desktop boundaries and frontend TypeScript contracts without prematurely building the finished GUI or pulling ~350+ WebView/GTK/Win32 runtime crates before Stage 4.

## Considered Alternatives

1. **Electron + Node/Rust N-API bridge:** Mature web tooling, but bundles Chromium + Node (~150+ MB baseline), duplicates runtime memory alongside a local GGUF LLM, and increases attack surface.
2. **Pure Rust native GUI (egui/iced/Slint):** Minimal binary size, but weaker bidirectional Persian/Arabic complex text shaping, RTL layout primitives, and accessibility tooling compared to WebView + React/CSS logical properties.
3. **Tauri 2 + React + TypeScript with staged runtime activation:** Uses OS-native WebView, explicit Tauri 2 least-privilege `capabilities/default.json` (`core:default` only, `withGlobalTauri = false`), strict CSP, and a pure Rust IPC bridge (`apps/command-desktop/src-tauri`) delegating directly to `command-app`. Activate `tauri = "2"` window bindings in Stage 4 while keeping IPC bridge and TypeScript contracts verified from Stage 1.

## Decision

Adopt **Alternative 3**: Tauri 2 as the desktop framework with strict least-privilege capability configuration (`tauri.conf.json`, `capabilities/default.json`), typed Rust IPC handlers (`DesktopIpcBridge`), and strict TypeScript/React contracts (`apps/command-desktop/src/contracts.ts`) verified via `tsc --noEmit`. Defer adding the `tauri` WebView runtime crate dependency until Stage 4 (CLI & Desktop GUI).

## Trade-offs & Consequences

- **Positive:** Preserves native RTL/Arabic-Persian shaping and WCAG 2.2 AA web accessibility while keeping memory overhead low for local LLM inference; keeps Stage 1–3 headless CI fast across Windows, Linux, and macOS without requiring GTK/WebKit2GTK system headers yet.
- **Negative:** Stage 4 must install Linux WebKit2GTK CI dependencies and wire `#[tauri::command]` attributes onto `DesktopIpcBridge`'s existing methods (mechanical wrapper change; zero domain contract changes).

## Verification

- `cargo test -p command-desktop` verifies IPC bridge round-trips through `command-app`.
- `npm run typecheck` (`tsc --noEmit`) verifies strict TypeScript frontend contract compilation.
