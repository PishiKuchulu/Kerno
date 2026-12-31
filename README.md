# Kerno — Universal Natural Language Command Intelligence

*"Talk naturally. Let your system act."*  
*(Historical project names: Stage 1 working name `COMMAND`, Stages 2–4 working name `FARMAN`; internal Cargo crate namespace `command-*` preserved for stability per [ADR-008](docs/ADR/ADR-008-farman-branding-and-crate-namespace.md) and [ADR-011](docs/ADR/ADR-011-kerno-rebranding-and-legacy-migration.md).)*

**Kerno** is an **offline-first, cross-platform, bilingual (Persian & English)** natural-language command assistant and security-gated operating-system execution engine built with Rust, Tauri 2, React, and TypeScript. It translates Persian, English, and mixed-language requests into **strictly typed, schema-validated, policy-evaluated, explicitly authorized actions** — never raw shell command strings.

## Current Release Status — Phase 5 Integration, Rebranding & Release Audit (`v0.1.0` Pre-Release Baseline)

- **Verified & Functional on Windows 11 (`x86_64-pc-windows-gnu`, release build):**
  - **Native Tauri 2 Desktop Application (`kerno-desktop.exe`):** React 19 + TypeScript (Strict) + Vite 6 desktop GUI with Persian RTL (`کرنو`) & English LTR (`Kerno`), Light/Dark/System themes, Comfortable/Compact density, all 7 functional sections (**Home**, **Assistant**, **History**, **Model Manager** with explicit Load/Unload & SHA-256 GGUF inspection, **Security & Permissions**, **Settings**, **Diagnostics** with legacy migration status), accessible `ApprovalModal` bound to backend-owned SHA-256 `binding_digest` single-use approvals, SQLite-persisted preferences, automatic safe legacy `FARMAN` -> `Kerno` SQLite migration, and least-privilege Tauri 2 capabilities (`core:default`, `dialog:allow-open` only).
  - **CLI (`kerno.exe`):** Full offline CLI (`doctor`, `capabilities`, `interpret`, `plan`, `preview`, `execute` with documented exit codes `0`/`1`/`2`/`3`/`4`, `history`, `model status`/`inspect`, `config check`).
  - **Rust Core Workspace (14 crates, `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `panic = "deny"`):** Bilingual Fast NLP, Offline Semantic Engine, 4-route Intelligence Router, Multi-step Action Planner (`60/60` bilingual corpus), 19-action `TrustedActionRegistry`, default-deny security policy, single-use SQLite replay nonces, shell-free `SafeProcessRunner`, symlink & NTFS junction defenses, reversible Windows Recycle Bin deletion, native `sysinfo` OS/process inspection, and read-only `winget` discovery.
- **Explicit Release Blockers Preventing Official Public Production Release (`NOT_READY`):**
  1. **Live Local GGUF Model Inference (`AI-001`–`AI-009` `BLOCKED`):** No `llama-cli` binary or verified `.gguf` model weights are installed on this host, and Kerno never silently downloads large weights (`candidate_unbenchmarked`; Tier-1 Fast NLP and Tier-2 Semantic Engine operate 100% offline).
  2. **Linux & macOS Native Runtime Verification (`PLT-004`–`PLT-009` `BLOCKED`):** Linux (`linux.rs`) and macOS (`macos.rs`) adapters and native Tauri 2 bundles require execution on native `ubuntu-latest` / `macos-latest` CI runners.
  3. **Production Signed Installers (`RLS-001`–`RLS-004` `BLOCKED`):** MSI/NSIS/DEB/DMG installer packaging and code-signing tools (`wix`/`makensis`/`signtool`) are not installed on this host; optimized standalone Windows `--release` binaries (`kerno.exe`, `kerno-desktop.exe`) are staged in `release/` with SHA-256 checksums and CycloneDX 1.5 SBOM.

## Quick Start (Windows)

```powershell
# Launch native Kerno Desktop application (optimized release binary)
.\target\release\kerno-desktop.exe

# Diagnostics & platform capability matrix (100% offline CLI)
.\target\release\kerno.exe doctor
.\target\release\kerno.exe capabilities

# Zero-mutation bilingual dry-run previews (Persian & English)
.\target\release\kerno.exe preview "Find all PDF files in my Downloads folder and sort them by size."
.\target\release\kerno.exe preview "فایل‌های PDF پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن." --lang fa

# Controlled non-interactive execution (read-only executes; destructive refuses with exit code 3)
.\target\release\kerno.exe execute "show system info" --ephemeral
.\target\release\kerno.exe execute "Delete report.pdf" --ephemeral
```

## Verification Commands

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
cargo run --release -p command-app --example bench_intelligence
cd apps/command-desktop; npm.cmd run typecheck; npm.cmd test; npm.cmd run build
```

## Documentation Index

- **User Guides:** [Core Edition & Optional AI Guide](docs/CORE_EDITION.md) | [Desktop Architecture & Build Guide](docs/DESKTOP_ARCHITECTURE.md) | [Installation Guide](docs/INSTALLATION.md) | [CLI Guide](docs/CLI_GUIDE.md) | [Local Model Guide](docs/MODEL_GUIDE.md) | [Pre-Release Bundle Notes](release/README.md)
- **Security & Audits:** [Security Architecture & Policy Matrix](docs/SECURITY.md) | [Independent Security, Privacy & Supply-Chain Audit](docs/SECURITY_AUDIT_STAGE5.md) | [Third-Party Licenses](release/LICENSES/THIRD_PARTY_LICENSES.md) | [CycloneDX 1.5 SBOM](release/SBOM/kerno-0.1.0-sbom.cdx.json)
- **Engineering Specs:** [PRD](docs/PRD.md) | [System Design](docs/DESIGN.md) | [Architecture & Module Contracts](docs/ARCHITECTURE.md) | [Five-Stage Roadmap](docs/ROADMAP.md) | [UX Bible](docs/UX_BIBLE.md) | [Evaluation & Benchmarks](docs/EVALUATION.md) | [Coding Rules](docs/CODING_RULES.md) | [Agents](docs/AGENTS.md) | [PFP Governance & Authority-to-Evidence Matrix](docs/PFP_AUTHORITY_MATRIX.md) | [ADRs (ADR-001 to ADR-012)](docs/ADR/)
