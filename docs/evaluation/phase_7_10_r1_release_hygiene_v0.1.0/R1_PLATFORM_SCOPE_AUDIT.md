# R1 Platform Scope Audit

**Gate Reference:** `R1-004`, `R1-005`  
**Qualified Scope:** **Windows 10 Pro `10.0.19045` (`x86_64`) ONLY** (`KERNO_CORE` `v0.1.0` portable ZIP, `WAIVER-P79-010-CORE-L1-v0.1.0`)

---

## Audit of R1 End-User Release Claims

| Platform / Feature | R1 End-User Docs Claim | Qualified? | Notes |
|---|---|---|---|
| Windows 10 Pro `10.0.19045` `x86_64` | **Qualified & Verified** | **YES** | Verified with Microsoft Edge WebView2 Runtime `158.0.4370.33` |
| Windows 11 | **Explicitly NOT qualified** | **NO** | Removed any "Supported" wording from R1 end-user docs |
| Linux (`x86_64` / `arm64`) | **Explicitly NOT qualified** | **NO** | Removed Linux build/install instructions from end-user R1 ZIP |
| macOS (`arm64` / `x86_64`) | **Explicitly NOT qualified** | **NO** | Removed macOS build/install instructions from end-user R1 ZIP |
| Installers (MSI/NSIS/DEB/DMG) | **None — portable ZIP only** | **NO** | Explicitly stated across all 4 R1 end-user docs |
| Phase 8 Local AI (Model Manager / Browse `.gguf` / Tier-3 / `MODEL_SETUP_GUIDE.md` / `models.manifest.json`) | **Excluded / Not included** | **NO** | `MODEL_SETUP_GUIDE.md` kept out of R1 ZIP; preserved outside ZIP in original repo `release/` |
| Strict Offline (`Level 2`) | **`NOT_IMPLEMENTED` / `NOT_QUALIFIED`** | **NO** | `P79-010` remains `BLOCKED_ENVIRONMENT` for Strict Offline |
| Core Offline (`Level 1`) | **Active under `WAIVER-P79-010-CORE-L1-v0.1.0`** | **YES** | WebView2 first-run `config.edge.skype.com:443` disclosed without unverified harmlessness claim |
