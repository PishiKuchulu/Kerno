# KERNO — Phase 7.6 Comprehensive Engineering Report (`v0.3.2`)

## A. Executive Overview & Verdict
- **Phase:** 7.6 — Final Core Stability, Residual Security Verification, Windows UI Automation & Extended Runtime Audit (`v0.3.2`)
- **Configuration:** `KERNO_CORE` (offline deterministic Rust core; LLM disabled, no GGUF, no `llama.cpp`, no cloud AI, no mocks)
- **Final Decision:** **`PHASE_7_6_BLOCKED`** (strictly because Windows real file/dir symlink creation returns `WinError 1314` on this unprivileged host; Phase 8 has **NOT** started).

## B. Test Environment & Provenance Disclosure
- **Actual Host OS:** `Microsoft Windows 10 Pro` (`10.0.19045`, Build `19045`, NTFS, `InteractiveSession: true`, `1920x1080`)
- **Git Provenance:** `is_git_repo = false` (no `.git` directory; signed commit provenance unavailable and disclosed)
- **Privileges:** `SeCreateSymbolicLinkPrivilege` absent; Developer Mode disabled; WSL distros absent; Docker absent.

## C. Staged Release Artifacts & Integrity
See `RELEASE_ARTIFACT_SHA256.txt` and `release/SHA256SUMS.txt`:
- `release/cli/windows-x86_64/kerno.exe` — `6,371,840` B | `d29243e046bedc150e50b74034f619da5eaefd208bb7d976193b0631d0ce8c07`
- `release/windows/kerno-desktop.exe` — `10,180,096` B | `654d82feb4f076136f4490754573a3aa4e8c8e03d8cbbb988204b851b963aa8b`
- `release/windows/WebView2Loader.dll` — `160,880` B | `86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5` (newly staged to fix missing-DLL startup error)

## D. Historical Preservation Verification
All `86/86` files across `core_intelligence_v0.1.0` (`10/10`), `phase7_core_remediation_v0.2.0` (`14/14`), `extreme_core_audit_v0.3.0` (`32/32`), and `phase7_5_security_hardening_v0.3.1` (`30/30`) match `PRESERVATION_SHA256.json` bit-for-bit.

## E. Minimal Production Changes Made
1. **`crates/command-nlp/src/entities.rs`:** Added guarded Persian preposition `"به"` in `extract_destination_folder_after_preposition` (requires transfer/copy/move verb + Persian idiom stop-list) to fix `P75-REV-17` (and incidentally `P75-CON-075`/`093`).
2. **`tests/integration/phase7_6_residual_verification.rs`** (registered in `crates/command-app/Cargo.toml`): Added `2` permanent regression tests.
3. **`release/windows/WebView2Loader.dll` & `release/SHA256SUMS.txt`:** Staged missing runtime loader DLL alongside `kerno-desktop.exe`.

## F. Proposal Revocation & Session Audit
See `PROPOSAL_REVOCATION_FORENSIC_REPORT.md`: `100/100` revocation, `100/100` cross-session isolation, `50/50` approval lifecycle, 12-step real sandbox `P75-REV-17` E2E PASS.

## G. Windows Symlink Security Audit
See `SYMLINK_SECURITY_REPORT.md`: **`BLOCKED`** (`WinError 1314`). Unblock script delivered at `run_windows_symlink_audit.py`.

## H. NTFS Junction & Reparse-Point Audit
See `JUNCTION_AND_REPARSE_POINT_REPORT.md`: **`50/50` PASS** (including `10` TOCTOU swaps) + `P76_PROTECTED_PATH_50.json` **`50/50` PASS**.

## I. Real Interactive Windows Desktop UI Automation
See `WINDOWS_UI_AUTOMATION_REPORT.md`: **`50/50` PASS** (`startup = 1224 ms`, `tcp = 0`, `udp = 0`, graceful close, 4 real window-cropped PNGs). Input mechanism (`ValuePattern` + `InvokePattern`) and 3 minor cosmetic polish items honestly disclosed.

## J. Genuine 30-Minute Extended Runtime Soak
See `30_MINUTE_SOAK_REPORT.md`: `1803.6 s` (`61` samples), `0` crashes, `0` CLI errors, `0` worker errors, `0` LLM calls, `0` TCP/UDP, Desktop WS `+0.80%`, Handles `338 -> 327`.

## K. Historical & Residual Regressions, Fuzz & Determinism
See `HISTORICAL_REGRESSION_REPORT.md`: `1,862/1,899` CLI cases (`0` P0, `0` LLM), `107/107` Rust, `5/5` Vitest, `1,200` fuzz (`0` crashes/bypasses), `2,000/2,000` determinism.

## L. Cross-Platform Verification Status
See `LINUX_MACOS_VERIFICATION_REPORT.md`: Linux/WSL2 and macOS native runtime verification are **`BLOCKED`** on this Windows host.

## M. Exact Reproduction Instructions

```powershell
# 1. Preservation snapshot & environment probe
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\snapshot_p76_preservation.py
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\probe_p76_env.py

# 2. Quality gates & Release build
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_p76_quality_gates.py

# 3. Residual Rust security & revocation suites + Fuzz + Determinism
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_p76_residual_rust_suite.py

# 4. All 12 frozen CLI regression suites (1,899 cases)
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_p76_full_regression.py

# 5. Interactive Windows Desktop UI Automation (requires interactive desktop session)
powershell -NoProfile -ExecutionPolicy Bypass -File docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_windows_uia_audit.ps1

# 6. Genuine 30-minute extended runtime soak
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_30min_soak.py

# 7. Privileged/Developer-Mode Windows Symlink Audit (run on eligible host to unblock Phase 8!)
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\run_windows_symlink_audit.py

# 8. Regenerate all reports from RAW_LOGS and re-verify 86/86 preservation hashes
python docs\evaluation\phase7_6_final_core_verification_v0.3.2\generate_p76_reports.py
```
