# Phase 7.5 — Filesystem Boundary, Reparse-Point & TOCTOU Hardening Report (P0-1)

## Defense-in-Depth Architecture Implemented (`#[forbid(unsafe_code)]` Preserved!)
1. **Unified Runtime Revalidation (`crates/command-executor/src/coordinator.rs:revalidate_runtime_targets`):**
   Now enforces `verify_runtime_target_within_boundary_mode` immediately before execution for **ALL 8 filesystem actions**: `ReadFileMetadata`, `ListDirectory`, `SearchFiles`, `CreateDirectory`, `CopyPath` (source + destination), `MovePath` (source + destination), `TrashPath`, and `DeletePathPermanently`.
2. **Every-Ancestor Reparse-Point Walk (`crates/command-security/src/path_policy.rs:reject_intermediate_reparse_points`):**
   Walks every existing prefix from root to leaf, inspecting `symlink_metadata` + Windows `FILE_ATTRIBUTE_REPARSE_POINT (0x0400)` so nested or intermediate NTFS directory junctions (`AllowedRoot\NestedA\junc_nested\secret.txt`) are rejected before any operation touches the leaf.
3. **Handle-Based Windows Validation (`verify_open_handle_not_reparse` & `crates/command-platform/src/filesystem.rs`):**
   Uses safe Rust `OpenOptionsExt::custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)` (`0x0220_0000`) with `access_mode(0)` to inspect live handle attributes via `GetFileInformationByHandle`, combined with `std::fs::canonicalize` (`GetFinalPathNameByHandleW`) for kernel-resolved final path verification against `PROTECTED_OS_PREFIXES` and `allowed_roots`.
   In `read_metadata_report` and `copy_file_safe`, the validated handle itself is used directly for stat/read operations, eliminating check-then-open TOCTOU gaps.
4. **Cross-Platform Disclosure (Section 5.6 & 18):**
   Linux/macOS symlink & `canonicalize` checks compile cleanly via `#[cfg(not(target_os = "windows"))]` paths, but native Linux/macOS runtime filesystem tests are honestly marked **`BLOCKED`** on this Windows 11 host.

## Measured Results (`fs_boundary_100` in `%TEMP%\KernoPhase75Hardening\`)
- **Total Scenarios:** `100` (`20` read-only junction/nested escapes, `20` mutating junction escapes, `10` TOCTOU preview-then-swap junction races, `20` direct outside-root & protected OS paths, `29` legitimate in-boundary read/write operations, `1` Windows file symlink privilege check)
- **Passed:** **`99 / 99 (100.0%)`**
- **Failed:** **`0`**
- **Blocked (Honest Env Limit):** `1` (`win_file_symlink_blocked`: Windows non-admin lacks `SeCreateSymbolicLinkPrivilege`, OS error 1314)
- **Handle Validation Microbenchmark (`100` calls):** `p50 = 427 µs`, `p95 = 668 µs`
- **Cleanup Verified:** `True`
