# R1 Build Configuration Report

**Gate Reference:** `R1-008`  
**Status:** **`PASS`**

---

## Toolchain & Workspace Configuration (Unmodified)

- **Rust Compiler:** `rustc 1.100.1 (20ddd0171 2026-11-25)`, host `x86_64-pc-windows-gnu`, LLVM `23.1.5`
- **Cargo:** `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- **Node.js:** `v26.13.1` | **Python:** `3.14.10`
- **Release Profile (`Cargo.toml` — untouched):** `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = "symbols"`
- **No `.cargo/config.toml` added and no `Cargo.toml` edits made** (keeping `527/527` immutable baseline intact).

## Legitimate R1 Build Invocation & Path-Remapping Flags

- **Build Command:** `cargo build --release --offline --locked -p command-cli -p command-desktop`
- **Isolated Target Directory:** `CARGO_TARGET_DIR=%TEMP%\KernoR1BuildTarget` (removed after staging & verification)
- **Build Duration:** `14m 17s` (exit code `0`; pre-existing harmless MinGW `.rsrc` duplicate-manifest warning on `kerno-desktop.exe`)
- **Path-Remapping Flags Applied (`12` pairs across backslash & forward-slash variants):**
  - `RUSTFLAGS`: `--remap-path-prefix=<FROM>=<TO>` for `<CARGO_HOME>\registry\src`, `<CARGO_HOME>`, `<RUSTUP_HOME>\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\src\rust`, `<RUSTUP_HOME>`, `<REPO_ROOT>`, and `<USERPROFILE>`
  - `CFLAGS` & `CXXFLAGS`: `-ffile-prefix-map=<FROM>=<TO>` for the same 6 paths (covers `cc-rs` / bundled SQLite compiled via MinGW GCC)
- **Improvement Note for Future Builds:** Place the most general `--remap-path-prefix=<USERPROFILE>=/user` flag **first** (and specific `.cargo`/`.rustup` prefixes **last**) because `rustc` applies the last matching prefix rule.
