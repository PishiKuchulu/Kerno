# Kerno Dual Offline User Experience Specification (`EN` / `FA`)

**Document ID:** `USER_EXPERIENCE_SPECIFICATION`  
**Policy Version:** `0.1.0`  
**Status:** **Design Specification — NOT IMPLEMENTED** (no UI changes made in this task).  
**Authoritative State Owner:** Rust Core (`OfflineStatusReport` in future `command-core` / `command-app`). **The frontend NEVER computes, caches as truth, or overrides offline verification state.**

---

## 1. Product Experience Distinction

| User-Facing Mode | Purpose | Default? | Cloud Dependency | Third-Party Runtime Disclosure |
|---|---|---|---|---|
| **Core Offline** *(Level 1)* | Everyday offline-first command assistant with zero cloud dependency in Kerno code | **Yes (Default)** | **None** | Clearly discloses that OS-hosted runtimes (e.g., Microsoft Edge WebView2 on Windows) are **not** guaranteed network-isolated at this level |
| **Strict Offline** *(Level 2, Future)* | Enhanced, explicitly enabled mode enforcing OS-level network isolation across the complete relevant process tree | **No (Explicit Opt-In)** | **None** | Displays verified OS isolation status **only** after Rust runtime checks pass; fails closed and explains missing OS capabilities or privileges clearly |

---

## 2. Authoritative Semantic UI States (5 States)

All 5 semantic states integrate directly into the existing architecture — **no parallel or duplicate frontend state store**:

- **Existing `OperatingConfiguration`** (`kerno_core` / `kerno_ai_enabled`) continues to represent AI edition status independently (e.g., header pill: `"Kerno Core Ready"` + `"Optional AI: Not Installed"`).
- **New `OfflineVerificationState`** projected inside `DiagnosticsSnapshotDto`, `HomeSnapshotDto`, and CLI `DoctorReport` drives the sidebar badge, Settings toggle, Security overview, and Diagnostics view — replacing the current static `"Offline-First"` label in `apps/command-desktop/src/App.tsx`.

| Semantic State ID | Meaning | Badge / Visual Tone | When Entered | When NEVER Allowed |
|---|---|---|---|---|
| **`OFFLINE_CORE_ACTIVE`** | Level 1 Core Offline active; Kerno code makes zero outbound calls; OS-level isolation not enabled | Neutral / Info (shield or local icon — **not** "Air-Gapped" or lock-all icon) | Default startup in `CoreOffline` mode | NEVER shown when user requested `StrictOffline` and isolation failed (must show `STRICT_OFFLINE_FAILED`!) |
| **`STRICT_OFFLINE_PENDING`** | Strict Offline requested; OS isolation controls and canary verification are initializing | Amber / Spinner (provisional) | During startup or mode switch before verification completes | NEVER shown as active/verified; network-requiring actions stay blocked while pending |
| **`STRICT_OFFLINE_ACTIVE`** | Level 2 Strict Offline **verified active** by Rust OS token/filter check **and** canary probe | Emerald / Verified Lock (with mechanism label, e.g., AppContainer / WFP) | **ONLY** after programmatic verification passes for the current process tree | **PROHIBITED** if only `offline_only: true` config is set, if only Chromium flags are applied, if verification errored, or if a child escaped |
| **`STRICT_OFFLINE_FAILED`** | User requested Strict Offline, **supported** on this OS, but establishing or verifying isolation failed | Red / Error (fail-closed) | ACL failure, Job/AppContainer launch failure, WFP/BFE error, denied elevation, canary unexpected success, or runtime verification drop | NEVER silently replaced with `OFFLINE_CORE_ACTIVE`! |
| **`STRICT_OFFLINE_UNAVAILABLE`** | Current OS/platform or environment does not implement/support qualified Strict Offline enforcement | Muted Slate / Warning | e.g., running on an unqualified platform (Linux/macOS before qualification) or missing OS runtime support | NEVER labeled `STRICT_OFFLINE_ACTIVE` or silently ignored |

---

## 3. State Transition Rules

```text
Default Launch (CoreOffline)
    └──► OFFLINE_CORE_ACTIVE

StrictOffline Requested (from config, CLI flag, or user opt-in)
    ├── Platform/build lacks Strict Offline backend ──► STRICT_OFFLINE_UNAVAILABLE (fail closed)
    └── Backend available ──► STRICT_OFFLINE_PENDING
            ├── Isolation established + OS check PASS + canary PASS ──► STRICT_OFFLINE_ACTIVE
            └── Any failure / missing elevation / unexpected egress ──► STRICT_OFFLINE_FAILED (fail closed)

Runtime Heartbeat Check Failure (while in STRICT_OFFLINE_ACTIVE)
    └──► STRICT_OFFLINE_FAILED (immediately withdraw active badge, block execution, alert user)

User Explicitly Switches Back to Core Offline (explicit confirmation required)
    └──► OFFLINE_CORE_ACTIVE (shows Level 1 disclosure notice)
```

---

## 4. Exact Bilingual Copy Specification (`EN` LTR / `FA` RTL)

| State | English (`en-US`, LTR) | Persian (`fa-IR`, RTL) | Disclosure / Action Shown |
|---|---|---|---|
| **`OFFLINE_CORE_ACTIVE`** | **Core Offline** — *Kerno core runs locally with no cloud dependency. Third-party OS runtimes (such as WebView2) are not OS-isolated at this level.* | **آفلاین پایه** — *هسته کرنو به‌صورت کاملاً محلی و بدون نیاز به فضای ابری اجرا می‌شود. زمان‌های اجرای شخص ثالث سیستم‌عامل (مانند WebView2) در این سطح ایزوله نیستند.* | Info link to Diagnostics & WebView2 disclosure; optional button to configure Strict Offline (when available) |
| **`STRICT_OFFLINE_PENDING`** | **Strict Offline — Verifying…** — *Applying and verifying OS-level network isolation. Actions are held until verification completes.* | **آفلاین سخت‌گیرانه — در حال بررسی…** — *ایزوله‌سازی شبکه در سطح سیستم‌عامل در حال اعمال و راستی‌آزمایی است. اجرا تا پایان بررسی متوقف است.* | No "Protected" checkmark; progress indicator only |
| **`STRICT_OFFLINE_ACTIVE`** | **Strict Offline — Verified** — *OS-enforced network isolation is active and verified for Kerno and its UI runtime. Network actions are blocked.* | **آفلاین سخت‌گیرانه — تأییدشده** — *ایزوله‌سازی شبکه توسط سیستم‌عامل برای کرنو و محیط رابط کاربری آن فعال و تأیید شده است. عملیات شبکه‌ای مسدود هستند.* | Displays active mechanism (e.g., AppContainer / WFP), timestamp of last verification, and WebView2 Runtime version |
| **`STRICT_OFFLINE_FAILED`** | **Strict Offline — Failed (Blocked)** — *Could not establish or verify required network isolation. Kerno has failed closed and will not run unprotected in Strict Offline mode.* | **آفلاین سخت‌گیرانه — ناموفق (مسدود)** — *ایجاد یا تأیید ایزوله‌سازی شبکه ممکن نشد. کرنو برای حفظ امنیت متوقف شده و در حالت غیرایزوله اجرا نمی‌شود.* | Shows exact diagnostic code, plain-language reason (e.g., missing Administrator rights, ACL error, BFE service stopped), **Retry**, and explicit **Switch to Core Offline** button requiring user confirmation |
| **`STRICT_OFFLINE_UNAVAILABLE`** | **Strict Offline — Unavailable** — *Strict Offline OS isolation is not supported or not yet qualified on this platform/environment.* | **آفلاین سخت‌گیرانه — در دسترس نیست** — *ایزوله‌سازی آفلاین سخت‌گیرانه در سطح سیستم‌عامل روی این پلتفرم یا محیط پشتیبانی یا تأیید نشده است.* | Explains platform status (e.g., Windows AppContainer unavailable, or Linux/macOS native qualification pending) |

### Missing Privilege / Admin Explanation Requirement
When the user selects an isolation tier requiring Administrator rights (e.g., WFP enterprise tier) without elevation:
- UI MUST explain *why* elevation is requested, *what* temporary session filter will be created (`FWPM_SESSION_FLAG_DYNAMIC`, removed automatically on exit), and note the zero-admin alternative (AppContainer tier) when available.
- UI MUST NEVER trigger an unexplained or looping UAC prompt.

### Network-Requiring Action Denial Notice (Under `STRICT_OFFLINE_ACTIVE`)
If a user submits a command requiring network access (e.g., `"install firefox"` / `«نصب فایرفاکس»` -> `app.install`):
- `command-security` denies it before execution with a clear bilingual explanation: *"Blocked by Strict Offline mode. Package installation requires external network access."* / *«توسط حالت آفلاین سخت‌گیرانه مسدود شد. نصب بسته نیازمند دسترسی به شبکه خارجی است.»*

---

## 5. Integration Points in Existing Desktop & CLI Views
- **Desktop `App.tsx` sidebar footer** *(currently static `"Offline-First"` with `WifiOff` icon)*: Bind directly to `diagnostics?.offline_status.verification_state`.
- **Desktop `DiagnosticsView`:** Show full `OfflineStatusReport` (requested level, verified state, mechanism, canary probe result, WebView2 Runtime version, last verified timestamp, `OperatingConfiguration` separately).
- **Desktop `SecurityView`:** Explain active enforcement boundary and list actions currently blocked by Strict Offline.
- **Desktop `SettingsView`:** Explicit `Core Offline` / `Strict Offline` selector with confirmation dialog when downgrading from Strict Offline to Core Offline; **never** writes a local-only UI flag.
- **CLI (`kerno doctor` / `kerno doctor --json`):** Emit `offline_status` alongside existing `operating_configuration` and `core_ready`.
- **Desktop Accessibility & RTL:** Preserve `dir="rtl"` for Persian (`fa-IR`), `dir="ltr"` for English (`en-US`), WCAG contrast for badge states (never color-only — always pair icon + text label + `aria-live="polite"` on transitions).
