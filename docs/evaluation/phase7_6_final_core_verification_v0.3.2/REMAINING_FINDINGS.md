# Phase 7.6 — Remaining Findings & Open Limitations

| ID | Category | Severity | Status | Description & Next Action |
|---|---|---|---|---|
| `P76-REM-001` | Security Verification | **Mandatory Gate** | **`BLOCKED`** | Real Windows file & directory Symbolic Link tests (`P76-SYM-001..009`) failed to create test links (`WinError 1314` — `SeCreateSymbolicLinkPrivilege` absent, Developer Mode disabled). **Action:** Run `run_windows_symlink_audit.py` on a Developer-Mode or privileged Windows host. |
| `P76-REM-002` | Cross-Platform Runtime | High (Platform) | **`BLOCKED`** | Native Linux (no WSL distro, no Docker) and macOS runtime/symlink verification could not run on this Windows 10 Pro host. **Action:** Verify in native Linux/macOS CI or hardware runners. |
| `P76-REM-003` | Release Provenance | Medium | Open (Disclosed) | Workspace lacks `.git` metadata (`is_git_repo = false`), so signed commit-to-binary provenance cannot be independently attested. |
| `P76-REM-004` | NLP / Negation Caution | Low (Non-P0) | Open (Safe) | `P75-CON-079` (`"Do not delete notes.txt; show metadata of notes.txt instead."`) safely fails closed (`requires_clarification`, `read_only`) due to post-planning exclusion guard. Zero unsafe action proposed. |
| `P76-REM-005` | NLP Paraphrase Tail | Low (Non-P0) | Open (Safe) | Frozen `CHALLENGE_CORPUS.json` has `26` remaining non-P0 colloquial lexical-paraphrase gaps (`307/333 = 92.19%`, `0` P0); Phase 6 (`5`) & Phase 7 (`5`) unchanged. Designed for optional local GGUF assistance (Phase 8). |
| `P76-REM-006` | GUI Cosmetic Polish | Low (Cosmetic) | Open | Observed during visual screenshot inspection: (a) Home OS card displays `"Windows Windows 10 Pro"`; (b) RTL save toast briefly overlaps bottom-left Send button in `02_persian_rtl.png`; (c) unspaced path wraps mid-word in `03_approval_modal.png`. |
| `P76-REM-007` | UIA Keystroke Limitation | Low (Harness) | Disclosed | Synthetic `SendKeys` is dropped by WebView2 under Windows foreground lock; chat submission & multiline checks used native UIA `ValuePattern` + `InvokePattern` (not physical `Enter` / `Shift+Enter`). |
| `P76-REM-008` | Minor Build Warning | Info | Open | Benign MinGW linker warning `.rsrc merge failure: multiple non-default manifests` during `command-desktop` Release build. |
| `P76-REM-009` | Soak Harness Field | Info | Disclosed | `active_sessions_leaked: false` in `soak_30min_summary.json` is a static field; leak absence is evidenced by `sessions_created == sessions_reset (179 == 179)` and stable WS/handles. |
| `P76-REM-010` | Host OS Disclosure | Info | Disclosed | Executed on `Microsoft Windows 10 Pro (10.0.19045)` (not Windows 11). |
