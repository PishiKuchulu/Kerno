# UX Bible — COMMAND (CLI & Desktop GUI)

**Document Role:** Interaction, Bilingual RTL/LTR, Accessibility & State Specification  
**Project:** COMMAND — Universal Natural Language Command Engine  
**Stage:** Stage 1 (Project Foundation, Architecture & Governance — full GUI builds in Stage 4)

---

## 1. Core UX Principles

1. **Explain Before Acting:** No mutating or destructive action ever runs silently. Users always see what COMMAND understood, which typed steps will run, the risk tier, and whether the operation is reversible.
2. **Bilingual Equity (Persian & English):** Persian (`fa`) is a first-class experience, not a mirrored afterthought. RTL typography, punctuation, numeral presentation, and mixed Persian-English file paths must render cleanly without layout breakage.
3. **Calm, High-Clarity Risk Signaling:** Risk tiers (`ReadOnly`, `Low`, `Medium`, `High`, `Critical`, `Blocked`) are communicated through explicit text labels, icons, and color — **never by color alone**.
4. **Fast Path Feels Instant:** Deterministic commands complete preview and execution with minimal chrome; confirmation friction scales proportionally with risk.
5. **Keyboard-First & Accessible:** Every desktop workflow (command submission, preview inspection, confirmation, cancel, history search, model status) is 100% keyboard-operable and conforms to WCAG 2.2 AA.

---

## 2. Persian & English Behavior (RTL / LTR Rules)

| Concern | English (`en`) | Persian (`fa`) | Mixed (`mixed`) |
|---|---|---|---|
| Root layout direction | `dir="ltr"` | `dir="rtl"` | Driven by UI locale or `DetectedLanguage.direction` (`fa_ratio >= 0.4 -> rtl`) |
| Input field behavior | `dir="auto"` | `dir="auto"` | Preserves exact `raw_text` verbatim in input and history |
| File paths, CLI flags, digests | Always isolated LTR (`dir="ltr"`, monospace, `<bdi>`) | Always isolated LTR inside RTL prose using `<bdi dir="ltr">` so slashes (`C:\Users\...`, `./docs/report.pdf`) never reverse | Always isolated `<bdi dir="ltr">` |
| Numerals | Western ASCII `0-9` | Display localized Persian numerals in prose where appropriate; keep paths, PIDs, byte offsets, and SHA-256 digests in ASCII monospace | Paths/IDs strictly ASCII monospace |
| Font stack (Stage 4) | System sans + monospace fallback | Local bundled Persian-capable sans (e.g., Vazirmatn) + monospace fallback — zero remote Google Fonts requests (offline-first!) | Mixed fallback preserving ZWNJ shaping |

---

## 3. Desktop GUI Core Flows & States (Stage 4 Target)

### 3.1 Primary Screens & Panels
1. **Command Workspace (Home):** Command input bar (`dir="auto"`), language/direction indicator, offline/model status pill, and live Plan Preview panel.
2. **Execution Preview Card:** Shows detected language, intelligence tier badge (`Fast NLP`, `Semantic`, `Local LLM`), confidence band, localized summary (`LocalizedText`), ordered `ActionStep` list with isolated `<bdi dir="ltr">` target paths, risk badge, reversibility tag, and truncated `PlanDigest` reference.
3. **Confirmation Dialog (Medium / High / Critical):**
   - Triggered whenever `AuthorizationDecision::ConfirmationRequired`.
   - Default focus is ALWAYS on **Cancel** (safe default) for `High` and `Critical` actions.
   - Displays exact target paths, irreversibility warning (for `Critical`), and binds confirmation explicitly to the displayed `plan_digest`.
   - Pressing `Esc` immediately cancels and records a denied/cancelled state.
4. **Clarification Prompt State:**
   - Triggered when `requires_clarification == true` (e.g., ambiguous destructive request).
   - Disables the Execute button completely; presents a localized clarification prompt and editable refinement input.
5. **Audit History Explorer:** Read-only timeline backed by local SQLite (`list_audit_history`) with filters by risk, decision, and language, showing redacted request previews.
6. **Local Model Manager:** Displays `ModelRuntimeStatus` (`NotInstalled`, `InstalledNotLoaded`, `ChecksumMismatch`, `Ready`, etc.), candidate/verified manifest entries, SHA-256 verification status, RAM requirements, and local `.gguf` import/verify flow without mandatory cloud logins.

### 3.2 Canonical State Library
Every screen and panel must explicitly implement:
- **Empty State:** First-run examples in both Persian and English (safe read-only examples like "اطلاعات سیستم را نشان بده" / "show system info").
- **Loading State:** Non-blocking indicator showing active intelligence tier (`Fast NLP` -> `Semantic` -> `Local LLM`) with cancel action.
- **Preview / Ready State:** Actionable plan with explicit Dry-Run and Execute/Confirm buttons.
- **Error / Policy Blocked State:** Structured localized explanation (`security.blocked_by_policy`, `model.not_installed`, etc.) plus exact policy violation reason and safe next step — never raw panic traces.
- **Offline / No-Model Degraded State:** Clear informational banner noting deterministic offline mode is active while local GGUF model is uninstalled or unverified.

---

## 4. CLI User Experience (`command`)

- **Default Human Output:** Concise aligned key-value summary showing Language, Direction, Intent + Tier, Risk, Authorization Decision, `PlanDigest`, and localized Notice.
- **Machine-Readable Output (`--json`):** Emits stable, versioned JSON (`PlanPreviewResponse`, `ModelRuntimeStatus`, `DoctorReport`) to `stdout`; diagnostic errors always go to `stderr` with non-zero exit codes.
- **Interactive Execution (Stage 4):**
  - `--dry-run` previews without side effects.
  - High/Critical actions prompt interactively showing the exact target paths and `PlanDigest`, defaulting to `[N]` (`y/N`).
  - Non-TTY / piped invocations fail closed when interactive confirmation is required (never auto-confirming destructive plans silently).
- **Persian Terminal Guidance:** CLI preserves valid UTF-8 Persian strings without corrupting ZWNJ or Unicode code points; `--json` guarantees lossless UTF-8 interchange regardless of terminal BiDi rendering capabilities.

---

## 5. Accessibility Requirements (WCAG 2.2 AA)

- Minimum contrast ratio 4.5:1 for normal text and 3:1 for large text and UI boundaries.
- Full keyboard navigation (`Tab`, `Shift+Tab`, `Enter`, `Escape`) with visible focus rings.
- ARIA landmarks (`main`, `region`, `dialog`, `alertdialog` for confirmations, `aria-live="polite"` for status updates).
- Risk and status indicators always combine text label + semantic icon + contrast-checked color.
- Respects OS `prefers-reduced-motion` and `prefers-color-scheme`.
