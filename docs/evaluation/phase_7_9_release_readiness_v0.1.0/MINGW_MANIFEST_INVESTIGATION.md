# Workstream C — MinGW Resource Merge Warning Investigation

**Warning Text (verbatim from `RAW_LOGS/p79_release_build.txt:320`):**
```text
warning: linker stderr:
C:/Users/Farzad/tools/mingw64/bin/../lib/gcc/x86_64-w64-mingw32/16.2.0/../../../../x86_64-w64-mingw32/bin/ld.exe:
.rsrc merge failure: multiple non-default manifests
warning: `command-desktop` (bin "kerno-desktop") generated 1 warning
```

---

## Findings

1. **Exact target emitting the warning:** **`command-desktop` (`bin "kerno-desktop"`)** only. `command-cli` (`kerno.exe`) produces **0** linker warnings and embeds **1** manifest.
2. **Exact root cause (verified via PE inspection):** Two different dependencies inject `RT_MANIFEST` XML blobs into `.rsrc`:
   - **`MANIFEST[0]`** (offset `10177449`, `332` chars) — injected by **`tauri-build 2.8.1` / `tauri-winres 0.3.7` / `embed-resource 3.0.12`**:
     ```xml
     <assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
       <dependency><dependentAssembly>
         <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
           processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
       </dependentAssembly></dependency>
     </assembly>
     ```
   - **`MANIFEST[1]`** (offset `10177840`, `542` chars) — emitted by **`rustc 1.100.1` (`x86_64-pc-windows-gnu` default target manifest)**, identical byte-for-byte to `kerno.exe`'s sole manifest:
     ```xml
     <assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
       <asmv3:application><asmv3:windowsSettings xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">
         <longPathAware>true</longPathAware>
       </asmv3:windowsSettings></asmv3:application>
       <trustInfo xmlns="urn:schemas-microsoft-com:asm.v2"><security><requestedPrivileges>
         <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
       </requestedPrivileges></security></trustInfo>
     </assembly>
     ```
3. **Why GNU `ld.exe` warns:** Unlike Microsoft's MSVC `link.exe`/`mt.exe`, GNU Binutils `ld.exe` (MinGW-w64 GCC `16.2.0`) does not XML-merge multiple `RT_MANIFEST` entries inside `.rsrc`, so it warns and retains both raw blobs.
4. **Conflict analysis:**
   - Duplicate/conflicting `<requestedExecutionLevel>`? **No** — only `MANIFEST[1]` declares `asInvoker` (`uiAccess="false"`).
   - Duplicate/conflicting DPI awareness? **No** — neither manifest conflicts on DPI settings.
   - Conflicting Common Controls? **No** — only `MANIFEST[0]` declares `Microsoft.Windows.Common-Controls 6.0.0.0`.
   - Windows loader & WebView2 impact: **Verified working cleanly** in live portable launch (`task-2584`: `launched=true`, `webview2_rendered=true`, `persian_switch_ok=true`, `clean_close_ok=true`, `relaunch_ok=true`).
5. **Disposition:** **Technically proven harmless (toolchain-induced GNU `ld.exe` limitation)** with zero security or runtime conflict. No warning suppression applied; no security manifest declarations altered.
