# KERNO — Real Isolated Sandbox Execution Report (`%TEMP%\KernoPhase77Audit\`)

**Result:** **`8/8` PASSED** | **Cleanup Verified:** `sandbox_cleaned = True` | **LLM Invocations:** `0`

| ID | Case | Result | Independent Disk / Outcome Verification |
|---|---|---|---|
| `P77-SBX-001` | `delete_temp_old_preserves_decoy_movaghat` | **PASS** | `status=Succeeded temp_old_exists=false decoy_movaghat_exists=true` |
| `P77-SBX-002` | `delete_quoted_persian_multiword_folder` | **PASS** | `status=Succeeded persian_tmp_exists=false decoy_exists=true` |
| `P77-SBX-003` | `delete_quoted_old_work_preserves_archive_2026` | **PASS** | `status=Succeeded old_work_exists=false arch_2026_exists=true` |
| `P77-SBX-004` | `adjective_only_delete_refuses_preserves_decoy` | **PASS** | `status=RequiresClarification decoy_exists=true` |
| `P77-SBX-005` | `set_up_fresh_folder_creates_directory` | **PASS** | `status=Succeeded invoices_is_dir=true` |
| `P77-SBX-006` | `image_filter_sandbox_search_excludes_non_images` | **PASS** | `status=Succeeded jpg=true png=true txt=false pdf=false` |
| `P77-SBX-007` | `compression_refused_without_search_or_archive` | **PASS** | `status=UnsupportedIntent intent=Some("unknown.unsupported")` |
| `P77-SBX-008` | `zip_search_sandbox_returns_only_zip` | **PASS** | `status=Succeeded zip=true txt=false` |
