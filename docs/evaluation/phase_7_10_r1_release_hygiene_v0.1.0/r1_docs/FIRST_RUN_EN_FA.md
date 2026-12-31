# Kerno Core v0.1.0 (R1) — First-Run Guide / راهنمای اجرای اولیه

**Product:** Kerno (کرنو) | **Version:** `0.1.0` | **Edition:** `KERNO_CORE` (`R1`)  
**Distribution:** Portable Windows ZIP (**NOT** an installer)  
**Qualified Scope:** **Windows 10 Pro `10.0.19045` (`x86_64`) ONLY** (`WAIVER-P79-010-CORE-L1-v0.1.0`)

---

## English (`en-US` — LTR)

1. **What Kerno Core Is:** An offline-first, bilingual (English & Persian) natural-language command assistant (Desktop GUI + CLI) using deterministic NLP, semantic intent matching, typed action planning, default-deny security enforcement, and local SQLite history — with no cloud AI dependency.
2. **Qualified Scope & Exclusions:** Qualified **only** on **Windows 10 Pro `10.0.19045` (`x86_64`)** (WebView2 Runtime `158.0.4370.33`). Windows 11, Linux, macOS, installers, and optional local LLM / GGUF features are **not** included or qualified. **Strict Offline (`Level 2`) is `NOT_IMPLEMENTED` / `NOT_QUALIFIED`** (`P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline).
3. **Extract & Verify:** Extract the entire `Kerno-0.1.0-KERNO_CORE-Windows-x64-R1.zip` archive and keep `windows\WebView2Loader.dll` beside `windows\kerno-desktop.exe`. Verify hashes offline using `R1_PACKAGE_SHA256SUMS.txt` (instructions in `INSTALLATION.md`).
4. **Launch Desktop:** `.\windows\kerno-desktop.exe`
5. **Run CLI:** `.\cli\windows-x86_64\kerno.exe --help` | `.\cli\windows-x86_64\kerno.exe doctor` | `.\cli\windows-x86_64\kerno.exe interpret "Show system information"`
6. **WebView2 & Network Disclosure:** `windows\WebView2Loader.dll` (`1.0.3800.47`) is only the loader library; **Microsoft Edge WebView2 Runtime** must be installed separately on Windows. Under tested conditions, `kerno.exe` and `kerno-desktop.exe` import zero Windows networking DLLs and initiated zero external requests. On first run with a fresh profile, the WebView2 Runtime child process (`msedgewebview2.exe`) may initiate an external connection (`config.edge.skype.com:443` / `150.171.22.17:443` observed; earlier session also observed `login.live.com`; TLS payloads were not inspected, so Kerno makes no claim about payload contents or harmlessness). Tested relaunch produced zero external connections.
7. **Storage Locations:** Desktop SQLite: `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`; WebView2 profile: `%LOCALAPPDATA%\local.kerno.desktop\EBWebView`; CLI SQLite: `.\kerno_audit.sqlite` (override: `--config`, bypass: `execute --ephemeral`). No beside-executable portable-data mode is implemented.
8. **Licenses & SBOM:** See `LICENSES/THIRD_PARTY_LICENSES.md`, `LICENSES/texts/`, and `SBOM/kerno-0.1.0-r1-windows-x64.cdx.json`.

---

## فارسی (`fa-IR` — RTL)

۱. **کرنو هسته چیست؟** دستیار فرمان‌دهی دوزبانه (فارسی و انگلیسی) آفلاین‌اول شامل برنامه دسکتاپ و رابط خط فرمان (CLI) با پردازش زبان طبیعی قطعی، تطبیق معنایی، برنامه‌ریزی ساختاریافته، اعمال سیاست امنیتی پیش‌فرض‌مسدود و تاریخچه محلی SQLite — بدون وابستگی به هوش مصنوعی ابری.  
۲. **محدوده تأییدشده و موارد خارج از محدوده:** فقط روی **Windows 10 Pro `10.0.19045` (`x86_64`)** تأیید شده است (با WebView2 Runtime نسخه `158.0.4370.33`). ویندوز ۱۱، لینوکس، مک‌اواس، نصب‌کننده‌ها و قابلیت‌های هوش مصنوعی محلی (GGUF) شامل این نسخه نیستند. **آفلاین سخت‌گیرانه (`Strict Offline`) پیاده‌سازی و تأیید نشده است** و گیت `P79-010` برای آن همچنان `BLOCKED_ENVIRONMENT` است.  
۳. **استخراج و بررسی سلامت:** کل آرشیو `Kerno-0.1.0-KERNO_CORE-Windows-x64-R1.zip` را استخراج کرده و `windows\WebView2Loader.dll` را کنار `windows\kerno-desktop.exe` نگه دارید. هش فایل‌ها را با `R1_PACKAGE_SHA256SUMS.txt` بررسی کنید (دستور کامل در `INSTALLATION.md`).  
۴. **اجرای دسکتاپ:** `.\windows\kerno-desktop.exe`  
۵. **اجرای خط فرمان:** `.\cli\windows-x86_64\kerno.exe --help` | `.\cli\windows-x86_64\kerno.exe doctor` | `.\cli\windows-x86_64\kerno.exe interpret "اطلاعات سیستم را نشان بده"`  
۶. **WebView2 و شفاف‌سازی شبکه:** فایل `windows\WebView2Loader.dll` فقط کتابخانه بارگذار است و **Microsoft Edge WebView2 Runtime** باید به‌صورت جداگانه روی ویندوز نصب باشد. در شرایط تست‌شده، باینری‌های کرنو هیچ DLL شبکه‌ای ندارند و هیچ درخواست خارجی ارسال نکردند. در اولین اجرای یک پروفایل تازه، پردازش فرزند `msedgewebview2.exe` ممکن است ارتباط خارجی برقرار کند (مقصد مشاهده‌شده: `config.edge.skype.com:443` / `150.171.22.17:443` و در اجرای قبلی `login.live.com`؛ چون محتوای TLS رمزگشایی و بررسی نشده، ادعایی درباره محتوا یا بی‌خطربودن آن وجود ندارد). در اجرای مجدد همان پروفایل، هیچ ارتباط خارجی مشاهده نشد.  
۷. **محل ذخیره داده‌ها:** SQLite دسکتاپ: `%APPDATA%\local.kerno.desktop\kerno_desktop.sqlite`؛ پروفایل WebView2: `%LOCALAPPDATA%\local.kerno.desktop\EBWebView`؛ SQLite خط فرمان: `.\kerno_audit.sqlite` (تغییر با `--config` یا بی‌اثرسازی با `execute --ephemeral`).  
۸. **لایسنس‌ها و SBOM:** داخل پوشه‌های `LICENSES/` (شامل متن کامل لایسنس‌ها در `LICENSES/texts/`) و `SBOM/kerno-0.1.0-r1-windows-x64.cdx.json`.
