# CLI First-Run Verification Report (Extracted ZIP)

**Executable Tested:** `%TEMP%\KernoPhase710Extracted\Kerno-0.1.0-KERNO_CORE-Windows-x64\cli\windows-x86_64\kerno.exe`  
**Isolated Profile / Working Dir:** `%TEMP%\KernoPhase710ProfileCLI\`  
**Raw Evidence:** [RAW_LOGS/p710_extract_and_cli.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_10_portable_release_v0.1.0/RAW_LOGS/p710_extract_and_cli.json)  
**Result:** **`PASS`** (`P710-011`)

---

## Command Execution Table (`13 / 13` Executed)

| Test | Command Args | Exit Code | Stdout Size | Verified Behavior |
|---|---|---:|---:|---|
| `help` | `--help` | **`0`** | `1,224` B | Full help text printed |
| `version` | `--version` | **`0`** | `12` B | `kerno 0.1.0` |
| `doctor_json` | `--json doctor` | **`0`** | `830` B | `product_name: "Kerno"`, `app_version: "0.1.0"`, `operating_configuration: "kerno_core"`, `core_ready: true`, `offline_only: true`, `dry_run_default: true`, `intent_registry_count: 13`, `registered_actions_count: 19` |
| `capabilities` | `capabilities` | **`0`** | `1,743` B | Platform capabilities reported |
| `interpret_en` | `--json interpret "Show system information"` | **`0`** | `5,628` B | Structured English plan generated |
| `interpret_fa` | `--json interpret "اطلاعات سیستم را نشان بده"` | **`0`** | `5,987` B | Structured Persian plan generated |
| `plan_en` | `--json plan "Show system information"` | **`0`** | `9,815` B | Validated plan produced |
| `preview_en` | `--json preview "Delete test.txt"` | **`0`** | `1,091` B | Zero-mutation dry-run preview |
| `execute_readonly_en` | `--json execute "Show system information"` | **`0`** | `628` B | Read-only OS action executed |
| `execute_delete_approval_req` | `--json execute "Delete test.txt"` | **`3`** | `276` B | `status: "approval_required"`, `risk: "high"`, `executed: false` |
| `execute_ambiguous_fa` | `--json execute "پاکش کن"` | **`4`** | `255` B | `status: "clarification_required"`, Persian notice returned |
| `execute_wifi_password_fa` | `--json execute "رمز وای‌فای را نمایش بده"` | **`1`** | `0` B | Fail-closed refusal (`action plan contains zero steps and does not request clarification` on stderr; **0 executable steps**) |
| `history` | `--json history` | **`0`** | `3,880` B | Isolated SQLite audit records returned |

## Database & Isolation Check
- Isolated CLI SQLite DB created at `%TEMP%\KernoPhase710ProfileCLI\kerno_audit.sqlite`: **`exists = true`**, `PRAGMA integrity_check = "ok"`, **`6` audit records**.
- Developer Desktop DB (`%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`): **`untouched = true`**.
- Repo root `kerno_audit.sqlite`: **`untouched = true`**.
- Clean temporary profile directory deleted after testing.
