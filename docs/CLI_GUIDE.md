# Kerno CLI Guide

**Binary:** `kerno` (`kerno.exe` on Windows)  
**Version:** `0.1.0`

Kerno's CLI routes every command through the shared `CommandApplication` core — enforcing the exact same bilingual NLP pipeline, Trusted Action Registry, default-deny security policy, approval binding, and SQLite audit logging as Kerno Desktop.

---

## Global Flags

| Flag | Description |
|---|---|
| `--config <PATH>` | Load a custom TOML configuration file (validated fail-closed before running). |
| `--json` | Emit structured, machine-readable JSON output. |
| `--help` / `--version` | Display CLI help or version (`0.1.0`). |

---

## Commands

### 1. `kerno doctor`
Displays offline diagnostics: product version, contract schema version (`1.0.0`), detected OS platform, offline-only flag, intent family count (`12`), registered action count (`19`), semantic exemplars (`42`), detected local package managers, and local GGUF model status.

```powershell
kerno doctor
kerno --json doctor
```

### 2. `kerno capabilities`
Displays the honest cross-platform capability matrix across Windows, Linux, and macOS plus read-only discovered local package managers (e.g. `winget`).

```powershell
kerno capabilities
kerno --json capabilities
```

### 3. `kerno interpret "<request>" [--lang en|fa]`
Runs the intelligence pipeline (language detection, literal-preserving Persian/English normalization, tokenization, entity extraction, Fast NLP / Semantic / Local LLM routing, and planning) **without executing any OS operation**.

```powershell
kerno interpret "تمام فایل‌های PDF موجود در درایو D را پیدا کن." --lang fa
kerno --json interpret "Find all PDF files in my Downloads folder and sort them by size."
```

### 4. `kerno plan "<request>" [--lang en|fa]`
Produces a full `PlanPreviewResponse` including security policy evaluation (`AuthorizationDecision`), effective risk, SHA-256 `PlanDigest`, and localized user notice (no OS execution).

### 5. `kerno preview "<request>" [--lang en|fa]`
Produces a zero-mutation `DryRunPreviewReport` derived from `TrustedActionRegistry`, resolving safe read-only `KnownDirectory` targets (such as `Downloads`) and displaying exact action IDs, host support, confirmation requirements, network requirements, and privilege requirements.

```powershell
kerno preview "Find all PDF files in my Downloads folder and sort them by size."
kerno preview "فایل report.tmp را حذف کن" --lang fa
```

### 6. `kerno execute "<request>" [--lang en|fa] [--dry-run] [--ephemeral]`
Executes a request through the non-interactive security-gated `ExecutionCoordinator`:
- **Validated read-only plans** (e.g., `"show system info"`, `"فایل‌های PDF پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن."`) execute automatically and record audit events.
- **Confirmation-required / mutating / destructive plans** (e.g., `"Delete report.pdf"`) are **refused safely** without touching the OS and return exit code `3`.
- **Ambiguous requests** (e.g., `"Clean up my computer."`) return exit code `4` without generating destructive steps.
- Use `--dry-run` for zero-mutation preview mode, or `--ephemeral` for an isolated in-memory SQLite store.

### 7. `kerno history [--limit N] [--events]`
Reads local persisted audit records (or fine-grained lifecycle `AuditEvent`s with `--events`) from SQLite. Sensitive credentials (`Bearer`, `sk-`, `ghp_`, `api_key=`, `password=`, `secret=`) are automatically redacted prior to storage.

### 8. `kerno model status` & `kerno model inspect --file <PATH>`
Inspects configured local GGUF model status or validates a local `.gguf` binary header and metadata completely offline.

### 9. `kerno config check [--path <PATH>]`
Validates TOML syntax and mandatory security invariants (rejects `allow_privilege_escalation = true`, `require_sha256_verification = false`, and out-of-range execution/model limits).

---

## Documented Exit Codes

| Exit Code | Meaning |
|---:|---|
| `0` | Success (inspection, preview, or auto-permitted read-only execution completed). |
| `1` | General error (invalid input, corrupt TOML/SQLite, missing file, or runtime error). |
| `2` | Security policy violation (path traversal, protected OS directory, unallowlisted app, option injection, digest/replay error, or `ElevationRequired`). |
| `3` | Explicit interactive user approval required — refused safely in non-interactive mode (zero OS mutation). |
| `4` | Clarification required — ambiguous or incomplete request refused safely. |
