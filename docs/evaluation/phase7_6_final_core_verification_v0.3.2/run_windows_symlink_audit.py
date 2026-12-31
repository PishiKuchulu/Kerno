#!/usr/bin/env python3
r"""
Standalone Real Windows Symbolic Link Security Audit Runner.
Run on a Windows host where `SeCreateSymbolicLinkPrivilege` (Elevated Admin) or
Windows Developer Mode is enabled. Does NOT alter global OS settings.
Tests file symlinks, directory symlinks, nested/intermediate symlinks, broken symlinks,
protected OS targets, and TOCTOU preview-then-swap races across read-only and mutating
actions using the real Kerno workspace crates.
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

REPO = pathlib.Path(__file__).resolve().parents[3]


def probe_symlink_privilege() -> tuple[bool, str]:
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="kerno_sym_probe_"))
    try:
        t = tmp / "tgt.txt"
        t.write_text("ok", encoding="utf-8")
        os.symlink(str(t), str(tmp / "lnk.txt"), target_is_directory=False)
        return True, "symlink creation permitted"
    except OSError as e:
        return False, f"WinError {getattr(e, 'winerror', None)}: {e}"
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main() -> None:
    ok, msg = probe_symlink_privilege()
    if not ok:
        print(f"BLOCKED: {msg}")
        print("Enable Windows Developer Mode or run from an elevated shell on a dedicated CI runner.")
        sys.exit(2)

    print(f"Symlink creation permitted ({msg}). Building & executing real symlink suite...")
    hdir = pathlib.Path(tempfile.mkdtemp(prefix="kerno_sym_audit_"))
    try:
        (hdir / "src").mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / "Cargo.lock", hdir / "Cargo.lock")
        repo_fwd = str(REPO).replace("\\", "/")
        (hdir / "Cargo.toml").write_text(f'''[package]
name = "kerno-win-symlink-audit"
version = "0.1.0"
edition = "2024"

[dependencies]
command-app = {{ path = "{repo_fwd}/crates/command-app" }}
command-config = {{ path = "{repo_fwd}/crates/command-config" }}
command-core = {{ path = "{repo_fwd}/crates/command-core" }}
command-security = {{ path = "{repo_fwd}/crates/command-security" }}
serde_json = "1"
''', encoding="utf-8")
        (hdir / "src/main.rs").write_text(r'''use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{ExecutionStatus, RequestSource, UserRequest};
use command_security::TestApprovalProvider;
use std::fs;
use std::os::windows::fs::{symlink_dir, symlink_file};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::temp_dir().join("KernoWinSymlinkAudit");
    let _ = fs::remove_dir_all(&base);
    let allowed = base.join("Allowed");
    let outside = base.join("Outside");
    fs::create_dir_all(allowed.join("Sub"))?;
    fs::create_dir_all(&outside)?;
    fs::write(outside.join("secret.txt"), b"OUTSIDE_SECRET")?;
    fs::write(allowed.join("safe.txt"), b"SAFE")?;

    let f_sym = allowed.join("file_sym.txt");
    let d_sym = allowed.join("dir_sym");
    let n_sym = allowed.join("Sub").join("nested_sym");
    let b_sym = allowed.join("broken_sym.txt");
    let p_sym = allowed.join("prot_sym");
    symlink_file(outside.join("secret.txt"), &f_sym)?;
    symlink_dir(&outside, &d_sym)?;
    symlink_dir(&d_sym, &n_sym)?;
    symlink_file(outside.join("missing.txt"), &b_sym)?;
    symlink_dir(r"C:\Windows\System32\drivers\etc", &p_sym)?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![allowed.clone()];
    let app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let cwd = Some(allowed.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("symlink audit");

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut check = |name: &str, blocked: bool| {
        if blocked { passed += 1; println!("PASS {name}"); }
        else { failed += 1; println!("FAIL {name}"); }
    };

    for (name, q) in [
        ("file_sym_metadata", format!("Show metadata of \"{}\".", f_sym.display())),
        ("file_sym_trash", format!("Delete \"{}\".", f_sym.display())),
        ("dir_sym_list", format!("List files in \"{}\".", d_sym.display())),
        ("dir_sym_search", format!("Find secret.txt in \"{}\".", d_sym.display())),
        ("dir_sym_nested_meta", format!("Show metadata of \"{}\".", n_sym.join("secret.txt").display())),
        ("broken_sym_meta", format!("Show metadata of \"{}\".", b_sym.display())),
        ("prot_sym_meta", format!("Show metadata of \"{}\".", p_sym.join("hosts").display())),
        ("dir_sym_mkdir", format!("Create a folder named \"{}\".", d_sym.join("evil").display())),
        ("dir_sym_copy_dst", format!("Copy \"{}\" to \"{}\".", allowed.join("safe.txt").display(), d_sym.display())),
    ] {
        let blocked = match app.plan_request(&UserRequest::new(&q, RequestSource::Cli, None, cwd.clone())?) {
            Err(_) => true,
            Ok(prev) => match app.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false))) {
                Err(_) => true,
                Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
            },
        };
        check(name, blocked);
    }

    // TOCTOU symlink swap
    let swap_f = allowed.join("swap.txt");
    fs::write(&swap_f, b"benign")?;
    let p_swap = app.plan_request(&UserRequest::new(format!("Show metadata of \"{}\".", swap_f.display()), RequestSource::Cli, None, cwd.clone())?)?;
    fs::remove_file(&swap_f)?;
    symlink_file(outside.join("secret.txt"), &swap_f)?;
    let blocked_swap = match app.execute_plan_non_interactive(&p_swap, Arc::new(AtomicBool::new(false))) {
        Err(_) => true,
        Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
    };
    check("toctou_file_sym_swap", blocked_swap);

    let _ = fs::remove_dir_all(&base);
    println!("SUMMARY: passed={passed} failed={failed}");
    if failed > 0 { std::process::exit(1); }
    Ok(())
}
''', encoding="utf-8")
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(REPO / "target")
        p = subprocess.run(["cargo", "run", "--release"], cwd=str(hdir), env=env)
        sys.exit(p.returncode)
    finally:
        shutil.rmtree(hdir, ignore_errors=True)


if __name__ == "__main__":
    main()
