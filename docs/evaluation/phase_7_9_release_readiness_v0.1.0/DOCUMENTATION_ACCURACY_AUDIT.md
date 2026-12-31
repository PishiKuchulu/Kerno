# Workstream I — Documentation Accuracy Audit

| Document | Finding | Severity | Status |
|---|---|---|---|
| `release/RELEASE_MANIFEST.json` | Contains stale Stage 5 binary sizes/hashes (`6,212,096` / `9,991,168` B) from `2026-12-26T15:30:48Z` and **omits `WebView2Loader.dll`** | **Medium (P1 metadata)** | Open — fresh accurate manifest published in `phase_7_9_release_readiness_v0.1.0/RELEASE_MANIFEST.json` |
| `release/README.md` & `release/RELEASE_NOTES.md` | Still cite stale Stage 5 sizes (`9,981,952` / `6,205,952` B) and omit `WebView2Loader.dll` | **Medium** | Open (audit-only mode; not modified) |
| `docs/INSTALLATION.md` | Portable Windows instructions omit copying **`WebView2Loader.dll`** next to `kerno-desktop.exe` (required for launch!) | **Medium** | Open — documented here |
| `README.md`, `docs/INSTALLATION.md`, `docs/DESKTOP_ARCHITECTURE.md` | State `"Windows 11"` verified; actual verified host is **Windows 10 Pro `10.0.19045`** | **Low** | Open — Windows 11 not verified locally |
| `docs/CLI_GUIDE.md` | States `12` intent families vs `13` in `docs/CORE_EDITION.md` (12 supported + `unknown.unsupported`) | **Low** | Open |
| `docs/SECURITY.md` & `docs/ROADMAP.md` | Retain historical `FARMAN` / `COMMAND` branding headers | **Low (cosmetic)** | Open |
| `docs/CORE_EDITION.md` & `docs/MODEL_GUIDE.md` | Accurately separate `KERNO_CORE` vs `KERNO_AI_ENABLED`, explicitly list unbenchmarked models, and make zero false cloud/LLM claims | **Accurate** | **PASS** |

*Per Phase 7.9 audit-only change control, no existing documentation files were modified silently.*
