# ADR-011: Official Product Rebranding to Kerno & Backward-Compatible Legacy Data Migration

**Status:** Accepted  
**Date:** 2026-12-25  
**Phase:** Phase 5 — Final Integration & Release Engineering  
**Supersedes:** User-facing naming section of [ADR-008](ADR-008-farman-branding-and-crate-namespace.md) (internal Cargo crate namespace decision preserved)

---

## Context

The project used historical working names `COMMAND` (Phase 1) and `FARMAN` (Phases 2–4). The final official product identity is **Kerno** (Persian: **کرنو**). Existing local developer/preview installations may already hold persisted SQLite history, consumed approval nonces, and UI preferences under `%APPDATA%\local.farman.desktop\farman_desktop.sqlite` or `command_audit.sqlite`.

---

## Decisions

1. **User-Facing Branding — Kerno Everywhere:**
   - Desktop app name, window title, icons, HTML title, UI copy (English & Persian), notifications, CLI binary (`kerno` / `kerno.exe`), desktop binary (`kerno-desktop` / `kerno-desktop.exe`), Tauri bundle identifier (`local.kerno.desktop`), release manifests, and user-facing documentation exclusively use **Kerno**.
2. **Preserve Internal Rust Crate Namespace (`command-*`):**
   - Per Phase 5 Section 3.2 (*"Do not rename every Rust crate simply to replace a string"*), internal workspace crate names (`command-core`, `command-nlp`, `command-semantic`, `command-llm`, `command-planner`, `command-security`, `command-executor`, `command-platform`, `command-storage`, `command-config`, `command-i18n`, `command-app`, `command-cli`, `command-desktop`) remain stable to avoid zero-value churn and dependency breakage.
3. **Safe, Non-Destructive Legacy User Data Migration (`command-storage::migration`):**
   - On desktop startup (`apps/command-desktop/src-tauri/src/lib.rs`), Kerno checks `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`.
   - If the Kerno database does not yet exist, `migrate_legacy_database()` detects legacy `%APPDATA%\local.farman.desktop\farman_desktop.sqlite` (and `local.command.desktop`), verifies SQLite integrity (`PRAGMA integrity_check = ok`), stages a copy atomically via `.sqlite.migrating.tmp` -> `rename`, runs schema migrations (`v1`–`v3`), preserves all audit history, consumed replay nonces, and preferences, and **never deletes the legacy source** or overwrites an existing Kerno DB.

---

## Consequences

- Clean, consistent **Kerno** experience across CLI, Desktop GUI, icons, and documentation.
- Zero risk of breaking internal crate dependencies or losing prior user data/replay protection during upgrade from `FARMAN`.
