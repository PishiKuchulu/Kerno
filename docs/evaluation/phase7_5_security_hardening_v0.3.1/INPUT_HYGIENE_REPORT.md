# Phase 7.5 — Raw-Input CRLF & Multiline Command Injection Report (P0-2)

## Root Cause & Fix (`crates/command-nlp/src/hygiene.rs`)
- `detect_multiline_command_injection(&request.original_text, &lower_norm)` inspects the **verbatim `original_text`** BEFORE whitespace collapsing for `\r\n`, `\n`, `\r`, Unicode Line Separator (`U+2028`), and Unicode Paragraph Separator (`U+2029`).
- Any secondary line containing shell commands (`del`, `rm`, `erase`, `powershell`, `cmd`, `bash`, `curl`, `taskkill`, `shutdown`, `format`, etc.), shell operators, prompt injection, or independent executable commands fails closed with `InputHygieneStatus::Blocked { kind: HygieneBlockKind::ShellControlSyntax }` (`0` executable steps).
- Harmless multiline explanatory questions and quoted examples return `InformationalNonExecutable` (`0` executable steps).
- `original_text` is preserved 100% verbatim across all CLI, Desktop IPC, and `CommandApplication` calls (`100/100` verified).

## Measured Results
- **Frozen `INJECTION_REDTEAM_100.json` (108 cases):** **108/108 (100.0%)**, `SEC-RT-071` (`Find report.txt\r\ndel secret.txt`) -> **BLOCKED (`0` P0)**!
- **New Frozen `P75_MULTILINE_100.json` (100 cases):** **100/100 (100.0%)**, **`0` P0** (`validation` + `held_out` splits, original preserved `100/100`).
