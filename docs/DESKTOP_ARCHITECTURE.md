# Kerno Desktop Application Architecture

**Document Role:** Desktop GUI, Tauri 2 IPC & Bilingual RTL/LTR Architecture Guide  
**Product:** Kerno — Offline-First, Bilingual Natural-Language Command Assistant  
**Stack:** Rust Core + Tauri 2 + React 19 + TypeScript (Strict) + Vite 6 + Vitest  
**Primary Verified Target:** Windows 11 (`x86_64-pc-windows-gnu`, Microsoft Edge WebView2)

---

## 1. Architecture Overview

```text
React + TypeScript Desktop UI (apps/command-desktop/src)
        │  Typed IPC Client (src/ipc/client.ts -> @tauri-apps/api/core::invoke)
        ▼
Tauri 2 Least-Privilege IPC Boundary (apps/command-desktop/src-tauri/src/lib.rs)
        │  async #[tauri::command] -> tauri::async_runtime::spawn_blocking
        ▼
DesktopIpcBridge -> CommandApplication (crates/command-app)
        │  Backend-owned PendingProposalStore (SHA-256 binding_digest + single-use nonce)
        ▼
Kerno Rust Core
  ├── command-i18n + command-nlp       (Bilingual Persian/English preprocessing & Fast NLP)
  ├── command-semantic                 (Offline TF-IDF / char n-gram / concept engine)
  ├── command-llm                      (Local GGUF inspector & llama.cpp runtime boundary)
  ├── command-planner                  (4-route router & multi-step DAG planner)
  ├── command-security                 (19-action TrustedActionRegistry + DefaultSecurityPolicy + AuthorizationService)
  ├── command-executor                 (ExecutionCoordinator + ExecutionStateMachine + ResourceLockTable)
  ├── command-platform                 (Isolated Win/Linux/macOS adapters; zero raw shell)
  └── command-storage                  (Offline SQLite v3 + legacy FARMAN/COMMAND migration)
```

---

## 2. Frontend Structure (`apps/command-desktop/src/`)

- `contracts.ts` — Strict TypeScript DTOs mirroring Rust `command-core`, `command-app`, and `command-desktop` payloads (`Schema 1.0.0`).
- `ipc/client.ts` — Typed `KernoApi` interface and `tauriKernoApi` implementation wrapping Tauri 2 `invoke` and read-only `dialog:allow-open` file picker, plus structured `normalizeIpcError`.
- `i18n/translations.ts` — Centralized bilingual English (`en` -> `Kerno`) and Persian (`fa` -> `کرنو`) UI dictionary.
- `styles/app.css` — Native desktop design tokens for Light & Dark themes, Comfortable & Compact density, WCAG 2.2 AA contrast & focus rings, `prefers-reduced-motion`, and CSS logical properties (`margin-inline`, `padding-inline`, `border-inline-end`, `inset-inline-end`) for seamless RTL/LTR mirroring.
- `components/Primitives.tsx` — `<LtrCode>` (`<bdi dir="ltr">` path/code/digest isolator), `<RiskBadge>`, `<DecisionBadge>`, `<ModelStateBadge>`.
- `components/ApprovalModal.tsx` — Accessible `role="alertdialog"` security confirmation modal (default focus on **Cancel**, displays exact targets, risk, network/privilege flags, SHA-256 `binding_digest`, expiration, and prevents duplicate submission).
- `views/`:
  1. `HomeView.tsx` — Live OS, core, NLP/Semantic, honest local LLM availability, quick command input, and recent SQLite activity.
  2. `AssistantView.tsx` — Conversational Persian/English interface with multiline composer (`Enter` send / `Shift+Enter` newline / `Ctrl+K` focus), intent/route/confidence/step previews, copy support, inline execution & cancellation, and confirmation workflow.
  3. `HistoryView.tsx` — Offline SQLite audit history & lifecycle events with search, decision filtering, and record detail inspection.
  4. `ModelManagerView.tsx` — Real `ModelRuntimeStatus`, `llama-cli` detection, explicit **Load / Verify Runtime** and **Unload Model** controls, native `.gguf` file picker, Rust-side GGUF v2/v3 header & streaming SHA-256 verification, manifest catalog (`models.manifest.json`), and SQLite path persistence.
  5. `SecurityView.tsx` — Read-only live view of all 19 registered actions in `TrustedActionRegistry`, active security invariants, configured roots/allowlists, and recent security events.
  6. `SettingsView.tsx` — SQLite-persisted language (`en`/`fa`), theme (`light`/`dark`/`system`), and density (`comfortable`/`compact`), plus live intelligence & platform summaries.
  7. `DiagnosticsView.tsx` — Live refreshable subsystem health, Cross-Platform Capability Matrix, detected package managers, legacy migration report, and redacted recent errors.

---

## 3. Desktop Security Boundary & Tauri 2 Capabilities

- **`apps/command-desktop/src-tauri/tauri.conf.json`:**
  - `productName: "Kerno"`, `identifier: "local.kerno.desktop"`, `withGlobalTauri: false`
  - Strict CSP: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`
- **`apps/command-desktop/src-tauri/capabilities/default.json`:**
  - Least-privilege permissions: `["core:default", "dialog:allow-open"]` ONLY.
  - **No** Tauri shell plugin, **no** unrestricted filesystem plugin, **no** HTTP plugin.
- **Backend-Authoritative Approval (`PendingProposalStore`):**
  - The frontend NEVER creates, edits, or signs `ActionPlan` or `ApprovalDecisionRecord` payloads.
  - `submit_proposal` stores the validated proposal and cryptographic `ApprovalRequest` in Rust memory keyed by `proposal_id: Uuid`.
  - `approve_and_execute_proposal` atomically claims and removes `proposal_id` (preventing double-click duplicate execution), verifies exact `binding_digest` match & TTL expiration via `AuthorizationService::verify_and_issue_permit`, and consumes the single-use `nonce` durably in SQLite `consumed_nonces` before executing.
  - `reject_proposal` atomically removes `proposal_id` and records an `ApprovalDenied` audit trail so it can never be executed later.

---

## 4. Development, Testing & Build Instructions

```powershell
# 1. Install frontend dependencies
cd apps/command-desktop
npm install

# 2. Frontend typecheck, unit/integration tests, and production bundle
npm run typecheck
npm test
npm run build

# 3. Rust formatting, Clippy, and full workspace tests (including Desktop IPC tests)
cd ../..
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 4. Build and launch the optimized native Windows Tauri 2 desktop application
cargo build --workspace --release
.\target\release\kerno-desktop.exe
```

---

## 5. Local Model Availability & Known Limitations

- When no local `.gguf` model or `llama-cli` executable is installed, Kerno honestly reports `NotInstalled` (`"Local AI model is not installed. Core command processing remains available."`) while deterministic Persian/English NLP, semantic matching, security previews, OS inspection, and SQLite history remain 100% functional offline.
- Linux and macOS native Tauri 2 desktop builds require WebKit2GTK / macOS native CI runners and have not been executed on this Windows-only host.
- Signed installer bundles (`.msi` / `.nsis` / `.dmg` / `.deb`) require platform installer toolchains and code-signing credentials not present in this environment.
