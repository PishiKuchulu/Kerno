# Workstream B — Release Binary Integrity & Reproducibility

**Source Data:** [RAW_LOGS/p79_static_and_binary_audit.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_static_and_binary_audit.json), [RAW_LOGS/p79_repro_diff.json](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_repro_diff.json)

---

## 1. Staged Release Binary Inspection

| Artifact | Exists? | Size (B) | Arch / Format | Subsystem | ASLR | DEP/NX | COFF Timestamp (UTC) | Manifests | DLL Imports |
|---|---|---:|---|---|---|---|---|---:|---:|
| `release/cli/windows-x86_64/kerno.exe` | Yes | `6,412,288` | `x86_64` PE32+ | `WINDOWS_CUI` (3) | Yes | Yes | `2026-12-27T17:04:45Z` | `1` | `14` |
| `release/windows/kerno-desktop.exe` | Yes | `10,220,032` | `x86_64` PE32+ | `WINDOWS_GUI` (2) | Yes | Yes | `2026-12-27T17:06:38Z` | `2` | `23` |
| `release/windows/WebView2Loader.dll` | Yes | `160,880` | `x86_64` PE32+ | `WINDOWS_CUI` (DLL) | Yes | Yes | `2026-02-07T18:34:41Z` | `0` | `1` (`KERNEL32.dll`) |

### DLL Import Security Check
- **`kerno.exe` (14 DLLs):** `KERNEL32.dll`, `advapi32.dll`, `api-ms-win-core-synch-l1-2-0.dll`, `bcryptprimitives.dll`, `combase.dll`, `kernel32.dll`, `msvcrt.dll`, `ntdll.dll`, `ole32.dll`, `oleaut32.dll`, `pdh.dll`, `powrprof.dll`, `psapi.dll`, `shell32.dll`.
- **`kerno-desktop.exe` (23 DLLs):** Same core Windows APIs plus GUI/WebView2 DLLs (`WebView2Loader.dll`, `comctl32.dll`, `dwmapi.dll`, `gdi32.dll`, `imm32.dll`, `msimg32.dll`, `shlwapi.dll`, `user32.dll`, `api-ms-win-core-winrt-error-l1-1-0.dll`).
- **Networking DLLs (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `wsock32.dll`):** **NONE** imported by either `kerno.exe` or `kerno-desktop.exe`!

### Static Binary Marker Check (Supplementary to Behavioral Tests)
| Marker | `kerno.exe` | `kerno-desktop.exe` | `WebView2Loader.dll` | Assessment |
|---|---:|---:|---:|---|
| `INTERNAL_GOVERNANCE_GENERATOR` / `INTERNAL_GOVERNANCE_AUTHORITY` | `0` | `0` | `0` | Clean — zero internal-governance runtime contamination |
| `api.openai.com` / `api.anthropic.com` | `0` | `0` | `0` | Clean — zero cloud AI endpoints |
| `sk-*` / `ghp_*` token patterns | `0` | `0` | `0` | Clean — zero hardcoded credentials |
| `localhost:1420` | `0` | `1` | `0` | Serialized `build.devUrl` in `tauri.conf.json` (unused under `custom-protocol`; confirmed by live offline launch) |
| `cmd /c`, `powershell -enc`, `netsh wlan` | `2, 1, 1` | `2, 1, 1` | `0, 0, 0` | Security **denylist** string literals in `command-nlp::hygiene` |
| `.gguf` | `8` | `7` | `0` | File extension inspection/validation strings in `command-llm` & UI |

---

## 2. Manifest Reconciliation Finding (`release/` Root Files)

> [!WARNING]
> **Real Audit Finding (Stale Metadata in `release/`):** `release/SHA256SUMS.txt` **matches** all 3 staged binaries (`3/3 PASS`), but the historical Stage 5 `release/RELEASE_MANIFEST.json` (dated `2026-12-26T15:30:48Z`) **does NOT match** the current Phase 7.8 staged binaries and **omits** `WebView2Loader.dll`.

| File | `release/SHA256SUMS.txt` | `release/RELEASE_MANIFEST.json` (Stage 5) |
|---|---|---|
| `release/cli/windows-x86_64/kerno.exe` | **MATCH** | **STALE MISMATCH** (`6,212,096` vs `6,412,288` B) |
| `release/windows/kerno-desktop.exe` | **MATCH** | **STALE MISMATCH** (`9,991,168` vs `10,220,032` B) |
| `release/windows/WebView2Loader.dll` | **MATCH** | **MISSING ENTRY** |
| `release/SBOM/kerno-0.1.0-sbom.cdx.json` | N/A | MATCH |
| `release/LICENSES/THIRD_PARTY_LICENSES.md` | N/A | MATCH |
| `release/model-installation/MODEL_SETUP_GUIDE.md` | N/A | MATCH |
| `release/README.md` & `release/RELEASE_NOTES.md` | N/A | MATCH (prose sizes also stale) |

*Per Phase 7.9 audit-only rules, `release/` was NOT silently modified. Fresh accurate Phase 7.9 `RELEASE_MANIFEST.json` and `SHA256SUMS.txt` are published separately inside `docs/evaluation/phase_7_9_release_readiness_v0.1.0/`.*

---

## 3. Clean-Slate Offline Rebuild & PE Byte-for-Byte Comparison

Rebuilt cleanly offline (`cargo build --release --offline -p command-cli -p command-desktop`) inside isolated `%TEMP%\KernoPhase79VerifyTarget` and compared every single byte against the staged binaries:

| Binary | Staged Size | Rebuilt Size | Byte Diff Count | Exact Differing Byte Offsets |
|---|---:|---:|---:|---|
| `kerno.exe` | `6,412,288` B | `6,412,288` B | **`5` bytes** | `136, 137, 138` (`0x88..0x8A`), `216, 217` (`0xD8..0xD9`) |
| `kerno-desktop.exe` | `10,220,032` B | `10,220,032` B | **`5` bytes** | `136, 137, 138` (`0x88..0x8A`), `216, 217` (`0xD8..0xD9`) |

- **Exact root cause of the 5-byte difference:** With `PE_offset = 0x80` (`128`), offsets `136..138` are the **COFF `TimeDateStamp`** (`PE+8`) and offsets `216..217` are the **PE Optional Header `CheckSum`** (`PE+0x58`).
- **Proof:** **100% of executable code, read-only data, embedded React `dist` bundle, resources, imports, and manifests are bit-for-bit identical** between the staged Release binaries and the current source tree! Not strictly bit-for-bit reproducible solely due to the MinGW-w64 COFF `TimeDateStamp` header field.
