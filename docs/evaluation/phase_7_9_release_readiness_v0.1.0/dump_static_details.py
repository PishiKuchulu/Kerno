import json
d = json.load(open("docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_static_and_binary_audit.json", encoding="utf-8"))
for b in d["binaries"]:
    print("===", b["path"], "ASLR=", b["aslr_enabled"], "DEP=", b["dep_nx_enabled"], "TS=", b["coff_timestamp_utc"])
    print("  DLLS:", b["dll_imports"])
    print("  MARKERS:", b["security_marker_counts"])
    for i, m in enumerate(b["embedded_manifests"]):
        print(f"  MANIFEST[{i}] offset={m['file_offset']} len={m['length']}")
        print(m["xml"])
print("=== SUPPLY CHAIN INTERESTING ===")
for p in d["supply_chain"]["interesting_packages"]:
    print(" ", p["name"], p["version"], p["source"])
print("=== TAURI CSP / CAPS ===")
print("  CSP:", d["supply_chain"]["tauri_csp"])
print("  withGlobalTauri:", d["supply_chain"]["tauri_with_global_tauri"])
print("  permissions:", d["supply_chain"]["tauri_capabilities_permissions"])
print("  build_scripts:", d["supply_chain"]["workspace_build_scripts"])
