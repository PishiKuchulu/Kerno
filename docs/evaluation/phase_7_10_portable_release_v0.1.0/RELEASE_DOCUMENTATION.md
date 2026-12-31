# Kerno Core v0.1.0 — First-Run Guide / راهنمای اجرای اولیه

**Product:** Kerno (کرنو) — Offline-First Bilingual Natural-Language Command Assistant  
**Version:** `0.1.0` | **Edition:** `KERNO_CORE` | **Distribution:** Portable Windows ZIP (NOT an installer)  
**Qualified Scope:** **Windows 10 Pro `10.0.19045` (`x86_64`) ONLY** (`WAIVER-P79-010-CORE-L1-v0.1.0`)

---

## English (`en-US` — LTR)

### 1. What Kerno Core Is
Kerno Core (`KERNO_CORE`) is an offline-first, bilingual (English & Persian) natural-language command engine with a native Desktop GUI and CLI. It performs deterministic NLP, semantic intent matching, typed action planning, default-deny security policy enforcement, single-use approval binding, and local SQLite audit logging — with **no cloud AI service** and **no bundled GGUF model**.

### 2. Supported Platform & Current Limitations
- **Qualified & Verified:** **Windows 10 Pro `10.0.19045` (`x86_64`)** (with Microsoft Edge WebView2 Runtime `158.0.4370.33`).
- **Not Qualified / Excluded:** Windows 11, Linux, macOS, signed installers (`.msi`, NSIS, `.deb`, `.dmg`), and Optional Local AI (Phase 8).
- **Strict Offline (`Level 2`) Status:** **NOT implemented and NOT qualified in this release.** Gate `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline. This portable release operates under **Core Offline (`Level 1`)** only and does **not** claim complete process-tree airgap compliance.

### 3. How to Extract & Verify
1. Extract the entire ZIP archive to a user-owned folder (for example, `C:\Users\<You>\Apps\Kerno\`).
2. Keep the internal directory layout intact — **do not separate `WebView2Loader.dll` from `kerno-desktop.exe`**.
3. Optional offline integrity check (PowerShell inside the extracted `Kerno-0.1.0-KERNO_CORE-Windows-x64\` folder):
   ```powershell
   Get-Content .\PACKAGE_SHA256SUMS.txt | ForEach-Object {
     $h, $p = $_ -split '\s+', 2
     $actual = (Get-FileHash -Path $p -Algorithm SHA256).Hash.ToLower()
     "{0}  {1}" -f ($(if ($actual -eq $h) { "OK" } else { "MISMATCH" }), $p)
   }
   ```

### 4. Launch Desktop GUI
```powershell
.\windows\kerno-desktop.exe
```
`windows\WebView2Loader.dll` must remain in the same `windows\` directory as `kerno-desktop.exe`.

### 5. Run CLI
```powershell
.\cli\windows-x86_64\kerno.exe --help
.\cli\windows-x86_64\kerno.exe --version
.\cli\windows-x86_64\kerno.exe doctor
.\cli\windows-x86_64\kerno.exe capabilities
.\cli\windows-x86_64\kerno.exe interpret "Show system information"
```
Documented CLI exit codes: `0` success, `1` general/input/config error, `2` security policy refusal, `3` explicit interactive approval required (fail-closed in non-interactive mode), `4` clarification required.

### 6. WebView2 Requirement & First-Run Network Disclosure
- **`WebView2Loader.dll` (included in `windows\`):** Application-side loader library only. It does **not** replace the WebView2 Runtime.
- **Microsoft Edge WebView2 Runtime (installed separately on Windows):** Required OS component to render the Desktop GUI (verified against `158.0.4370.33`).
- **Network behavior (Level 1 Core Offline disclosure):**
  - Kerno Core does **not** depend on cloud inference or external AI services.
  - Under tested conditions, Kerno-owned binaries (`kerno.exe`, `kerno-desktop.exe`) import zero Windows networking DLLs and initiated zero external requests.
  - The separately installed WebView2 Runtime may initiate a first-run external connection from its child `msedgewebview2.exe` process. Testing observed **`config.edge.skype.com:443`** (`150.171.22.17:443`; an earlier Phase 7.9 Audit first-run session also observed `login.live.com` at `150.171.22.17:443`). Encrypted TLS payloads were not inspected, so Kerno makes no claim about what data that third-party runtime transmitted or that the connection is harmless.
  - A tested subsequent relaunch of the same profile produced zero external connections.

### 7. Data Storage Locations (Actual v0.1.0 Behavior)
This build does **not** store Desktop data beside the executable (no portable-data mode is implemented in `v0.1.0`):
- **Desktop SQLite history, preferences & nonces:** `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite` (Roaming AppData).
- **Desktop WebView2 browser profile:** `%LOCALAPPDATA%\local.kerno.desktop\EBWebView` (overrideable via `WEBVIEW2_USER_DATA_FOLDER`).
- **CLI SQLite audit store:** `kerno_audit.sqlite` in the current working directory (overrideable via `--config <file.toml>`; bypassed via `kerno execute --ephemeral`).

---

## فارسی (`fa-IR` — RTL)

### ۱. کرنو هسته (`Kerno Core`) چیست؟
کرنو (`KERNO_CORE` نسخه `0.1.0`) یک دستیار فرمان‌دهی دوزبانه (فارسی و انگلیسی) با رویکرد آفلاین‌اول است که شامل رابط گرافیکی دسکتاپ و رابط خط فرمان (CLI) است. پردازش زبان طبیعی، تطبیق معنایی، برنامه‌ریزی ساختاریافته، اعمال سیاست‌های امنیتی، تأیید تک‌مصرف و ثبت تاریخچه در SQLite به‌صورت محلی و **بدون سرویس هوش مصنوعی ابری** و **بدون مدل GGUF همراه** انجام می‌شود.

### ۲. پلتفرم تأییدشده و محدودیت‌های فعلی
- **تأییدشده:** فقط **Windows 10 Pro `10.0.19045` (`x86_64`)** (با Microsoft Edge WebView2 Runtime نسخه `158.0.4370.33`).
- **تأییدنشده / خارج از محدوده:** Windows 11، Linux، macOS، نصب‌کننده‌های رسمی (MSI/NSIS/DEB/DMG) و هوش مصنوعی محلی اختیاری (فاز ۸).
- **وضعیت آفلاین سخت‌گیرانه (`Strict Offline`):** **در این نسخه پیاده‌سازی و تأیید نشده است.** گیت `P79-010` برای حالت آفلاین سخت‌گیرانه همچنان `BLOCKED_ENVIRONMENT` است. این نسخه تحت سیاست **آفلاین پایه (`Core Offline` — سطح ۱)** و معافیت محدود `WAIVER-P79-010-CORE-L1-v0.1.0` ارائه می‌شود و ادعای ایزوله‌سازی کامل هوایی (Airgap) برای کل درخت پردازش ندارد.

### ۳. نحوه استخراج و بررسی صحت فایل‌ها
۱. کل فایل ZIP را در یک پوشه متعلق به کاربر (مثلاً `C:\Users\<You>\Apps\Kerno\`) استخراج کنید.  
۲. ساختار داخلی پوشه‌ها را تغییر ندهید و فایل `WebView2Loader.dll` را کنار `kerno-desktop.exe` نگه دارید.  
۳. برای بررسی هش فایل‌ها می‌توانید از فایل `PACKAGE_SHA256SUMS.txt` داخل پوشه استخراج‌شده و دستور `Get-FileHash -Algorithm SHA256` در PowerShell استفاده کنید.

### ۴. اجرای برنامه دسکتاپ و خط فرمان
- **دسکتاپ:** `.\windows\kerno-desktop.exe` (باید `WebView2Loader.dll` در همان پوشه `windows\` باشد).
- **خط فرمان (CLI):** `.\cli\windows-x86_64\kerno.exe --help` ، `doctor` ، `capabilities` و `interpret "اطلاعات سیستم را نشان بده"`.
- کدهای خروج CLI: `0` موفق، `1` خطای عمومی/ورودی، `2` رد توسط سیاست امنیتی، `3` نیازمند تأیید صریح تعاملی، `4` نیازمند شفاف‌سازی.

### ۵. پیش‌نیاز WebView2 و شفاف‌سازی رفتار شبکه در اولین اجرا
- **`WebView2Loader.dll` (همراه بسته):** فقط کتابخانه بارگذار سمت برنامه است و جایگزین WebView2 Runtime نیست.
- **Microsoft Edge WebView2 Runtime (نصب جداگانه روی ویندوز):** برای نمایش رابط دسکتاپ الزامی است (تست‌شده با نسخه `158.0.4370.33`).
- **رفتار شبکه (سطح ۱ — آفلاین پایه):**
  - کرنو هیچ وابستگی به هوش مصنوعی یا سرور ابری ندارد.
  - در شرایط تست‌شده، باینری‌های اصلی کرنو (`kerno.exe` و `kerno-desktop.exe`) هیچ DLL شبکه‌ای وارد نکرده‌اند و هیچ درخواست خارجی نداشته‌اند.
  - زمان اجرای شخص ثالث **WebView2** ممکن است در اولین اجرای یک پروفایل تازه از طریق پردازش فرزند `msedgewebview2.exe` ارتباط خارجی برقرار کند. در تست‌ها مقصد **`config.edge.skype.com:443`** (`150.171.22.17:443`؛ و در اجرای قبلی فاز ۷.۹ مقصد `login.live.com`) مشاهده شد. چون محتوای رمزگذاری‌شده TLS رمزگشایی و بررسی نشده است، کرنو ادعایی درباره بی‌خطربودن یا محتوای این ارتباط ندارد.
  - در اجرای مجدد همان پروفایل در تست‌ها، هیچ ارتباط خارجی جدیدی مشاهده نشد.

### ۶. محل ذخیره‌سازی داده‌ها (رفتار واقعی نسخه `0.1.0`)
این نسخه حالت ذخیره داده‌های پرتابل کنار فایل اجرایی را ندارد:
- **تاریخچه و تنظیمات دسکتاپ (SQLite):** `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`
- **پروفایل WebView2:** `%LOCALAPPDATA%\local.kerno.desktop\EBWebView` (قابل تغییر با `WEBVIEW2_USER_DATA_FOLDER`)
- **تاریخچه CLI (SQLite):** فایل `kerno_audit.sqlite` در پوشه کاری فعلی (قابل تغییر با `--config` یا بی‌اثرسازی با `kerno execute --ephemeral`).
