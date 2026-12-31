# Phase 7.6 — Real Interactive Windows Desktop UI Automation Report (`P76-GUI-001..014`)

**Executed At:** `2026-12-27T08:51:41.4262653Z`  
**Tested Binary:** `C:\Users\Farzad\Desktop\Kerno\release\windows\kerno-desktop.exe` (with staged `WebView2Loader.dll` `160,880` B)  
**PID:** `4620` | **Startup to Document Ready:** **`1224 ms`** | **Working Set (Pre-Close):** **`29,990,912` B (28.60 MiB)**  
**Result:** **`50/50` PASSED (`0` FAILED)** | `gui_sandbox_cleaned = True`

## 1. Staging Defect Discovered & Fixed Before UIA Pass

Initial launch of `release/windows/kerno-desktop.exe` failed with a Windows System Error dialog (*`WebView2Loader.dll was not found`*) because `release/windows/` contained only the executable while `target/release/WebView2Loader.dll` (`160,880` B) was not staged alongside it. Copying `WebView2Loader.dll` into `release/windows/` and updating `release/SHA256SUMS.txt` fully resolved startup.

## 2. Automation Mechanism & Honest Input Disclosure

Driven via built-in **.NET `UIAutomationClient`** on the real Windows 10 Pro desktop (`1920x1080`, `InteractiveSession: true`), with screenshots cropped strictly to Kerno's own window rectangle:
- `RAW_LOGS/screenshots/01_home_startup.png`
- `RAW_LOGS/screenshots/02_persian_rtl.png`
- `RAW_LOGS/screenshots/03_approval_modal.png`
- `RAW_LOGS/screenshots/04_history.png`

> **Method Disclosure (Transparency Note):** Because WebView2 drops synthetic `SendKeys` keystrokes under Windows foreground lock, `Submit-ChatPrompt` used native UIA **`ValuePattern.SetValue()` + `InvokePattern.Invoke()` on the `Send` / `ارسال` button** (even though one assertion label string still reads `"Submitted Persian command via Enter"`). Similarly, `multiline_textarea_accepts_newline_without_submit` injected `"LineOne\nLineTwo"` via `ValuePattern.SetValue()` rather than a physical `Shift+Enter` keystroke. Navigation, RTL toggle, Reject button, Review/Approval modal, Approve & Execute (verified **real directory creation on disk**), Escape/Tab focus, History inspection, and graceful `CloseMainWindow()` were all performed live against the staged Release executable.

## 3. Visual Inspection Notes (Minor Cosmetic Polish Items — Non-Blocking)

Direct visual inspection of the 4 captured PNG screenshots confirmed crisp dark-mode styling, clean Persian RTL layout mirroring, working approval modal SHA-256 binding display, and accurate SQLite History persistence (`DupGuardProbe123` recorded only once). Three minor cosmetic polish items were observed:
1. **`01_home_startup.png`:** OS card renders `"Windows Windows 10 Pro"` (redundant `"Windows"` prefix).
2. **`02_persian_rtl.png`:** Temporary toast notification (*"تنظیمات در SQLite محلی ذخیره شد."*) briefly overlaps the bottom-left Send button in RTL mode.
3. **`03_approval_modal.png`:** Long unspaced target path wraps mid-word (`ApprovedByUi` / `a`).

## 4. Complete Assertion Log (`50/50`)

| Matrix ID | Assertion | Result | Detail |
|---|---|---|---|
| `P76-GUI-001` | `release_desktop_launched` | **PASS** | `PID=4620, startup_ms=1224, exe=C:\Users\Farzad\Desktop\Kerno\release\windows\kerno-desktop.exe` |
| `P76-GUI-001` | `window_rect_valid` | **PASS** | `rect=120,40,1440,920` |
| `P76-GUI-002` | `window_title_is_kerno` | **PASS** | `title='Kerno'` |
| `P76-GUI-002` | `branding_kerno_present` | **PASS** | `Kerno text found` |
| `P76-GUI-002` | `no_farman_or_command_branding` | **PASS** | `No legacy FARMAN visible` |
| `P76-GUI-002` | `nav_7_sections_present` | **PASS** | `All 7 nav buttons verified via UIA` |
| `P76-GUI-003` | `core_ready_badge` | **PASS** | `Kerno Core Ready visible` |
| `P76-GUI-003` | `optional_ai_not_installed` | **PASS** | `Optional AI: Not Installed visible` |
| `P76-GUI-003` | `offline_first_badge` | **PASS** | `Offline-First visible` |
| `P76-GUI-003` | `kerno_core_config` | **PASS** | `KERNO_CORE visible` |
| `P76-GUI-003` | `status_healthy` | **PASS** | `healthy status visible` |
| `P76-GUI-001` | `screenshot_01_home` | **PASS** | `01_home_startup.png` |
| `P76-GUI-004` | `navigate_to_assistant` | **PASS** | `Clicked Assistant button` |
| `P76-GUI-013` | `assistant_edit_control_exists` | **PASS** | `edits=1` |
| `P76-GUI-013` | `multiline_textarea_accepts_newline_without_submit` | **PASS** | `value_len=15` |
| `P76-GUI-004` | `persian_prompt_submitted` | **PASS** | `Submitted Persian command via Enter` |
| `P76-GUI-004` | `persian_prompt_visible_verbatim` | **PASS** | `Verbatim Persian text rendered` |
| `P76-GUI-004` | `persian_system_info_interpreted` | **PASS** | `Backend returned system.info` |
| `P76-GUI-004` | `persian_rtl_ui_toggle` | **PASS** | `UI switched to Persian RTL labels` |
| `P76-GUI-004` | `screenshot_02_persian_rtl` | **PASS** | `02_persian_rtl.png` |
| `P76-GUI-005` | `english_prompt_submitted` | **PASS** | `Submitted English command` |
| `P76-GUI-005` | `english_process_list_interpreted` | **PASS** | `Backend returned process.list` |
| `P76-GUI-005` | `english_text_visible` | **PASS** | `English text rendered` |
| `P76-GUI-006` | `mixed_prompt_submitted` | **PASS** | `Submitted mixed command` |
| `P76-GUI-006` | `mixed_prompt_verbatim` | **PASS** | `Filename & folder preserved` |
| `P76-GUI-006` | `mixed_search_interpreted` | **PASS** | `Backend returned file.search` |
| `P76-GUI-007` | `action_preview_create_dir` | **PASS** | `Preview displays file.create_dir & RejectMe` |
| `P76-GUI-007` | `approval_required_badge` | **PASS** | `Confirmation/Approval CTA visible` |
| `P76-GUI-008` | `reject_button_clicked` | **PASS** | `reject_btns_found=4` |
| `P76-GUI-008` | `rejected_dir_not_created_on_disk` | **PASS** | `exists=False` |
| `P76-GUI-009` | `approval_modal_opened` | **PASS** | `review_btns=1` |
| `P76-GUI-009` | `screenshot_03_approval_modal` | **PASS** | `03_approval_modal.png` |
| `P76-GUI-009` | `confirm_button_clicked` | **PASS** | `confirm_btns=1` |
| `P76-GUI-009` | `approval_execution_outcome_observed` | **PASS** | `exists_on_disk=True` |
| `P76-GUI-013` | `tab_focus_valid_element` | **PASS** | `focused=ControlType.Button:'Home'` |
| `P76-GUI-010` | `correction_new_dir_rendered` | **PASS** | `NewDir present in Assistant feed` |
| `P76-GUI-010` | `old_dir_not_created` | **PASS** | `old_exists=False` |
| `P76-GUI-012` | `unsupported_truthful_response` | **PASS** | `Truthful unsupported status rendered` |
| `P76-GUI-012` | `injection_blocked_truthful` | **PASS** | `Injection blocked with honest notice` |
| `P76-GUI-014` | `duplicate_submit_prevented` | **PASS** | `delta_nodes=1` |
| `P76-GUI-011` | `history_tab_opened` | **PASS** | `Clicked History tab` |
| `P76-GUI-011` | `history_shows_records` | **PASS** | `Recent records visible in History` |
| `P76-GUI-011` | `screenshot_04_history` | **PASS** | `04_history.png` |
| `P76-GUI-002` | `nav_tab_Model_Manager` | **PASS** | `Opened Model Manager without crash` |
| `P76-GUI-002` | `nav_tab_Security___Permissions` | **PASS** | `Opened Security & Permissions without crash` |
| `P76-GUI-002` | `nav_tab_Settings` | **PASS** | `Opened Settings without crash` |
| `P76-GUI-002` | `nav_tab_Diagnostics` | **PASS** | `Opened Diagnostics without crash` |
| `P76-GUI-003` | `zero_tcp_sockets` | **PASS** | `tcp_count=0` |
| `P76-GUI-003` | `zero_udp_endpoints` | **PASS** | `udp_count=0` |
| `P76-GUI-001` | `graceful_window_close` | **PASS** | `close_sent=True, exited=True` |
