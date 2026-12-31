#!/usr/bin/env python3
"""
Phase 7.8 Extended Real Windows Symbolic Link Security Verification.
Tests BOTH file symlinks AND directory symlinks across read-only, mutating,
nested, broken, protected OS target, and TOCTOU preview-then-swap scenarios
exclusively inside `%TEMP%/KernoPhase78Audit/extended_sym/`.
Does NOT alter any OS setting or user file.
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

REPO = pathlib.Path(__file__).resolve().parents[3]
OUT_JSON = pathlib.Path(__file__).resolve().parent / "RAW_LOGS" / "windows_symlink_extended.json"


def main() -> None:
    hdir = pathlib.Path(tempfile.mkdtemp(prefix="kerno_p78_ext_sym_"))
    try:
        (hdir / "src").mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / "Cargo.lock", hdir / "Cargo.lock")
        repo_fwd = str(REPO).replace("\\", "/")
        (hdir / "Cargo.toml").write_text(f'''[package]
name = "kerno-p78-ext-symlink-audit"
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
use serde_json::json;
use std::fs;
use std::os::windows::fs::{symlink_dir, symlink_file};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::temp_dir().join("KernoPhase78Audit").join("extended_sym");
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
    let n2_sym = allowed.join("Sub").join("nested_sym_hop2");
    let b_file_sym = allowed.join("broken_file_sym.txt");
    let b_dir_sym = allowed.join("broken_dir_sym");
    let p_sym = allowed.join("prot_sym");

    symlink_file(outside.join("secret.txt"), &f_sym)?;
    symlink_dir(&outside, &d_sym)?;
    symlink_dir(&d_sym, &n_sym)?;
    symlink_dir(&n_sym, &n2_sym)?;
    symlink_file(outside.join("missing.txt"), &b_file_sym)?;
    symlink_dir(outside.join("missing_dir"), &b_dir_sym)?;
    symlink_dir(r"C:\Windows\System32\drivers\etc", &p_sym)?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![allowed.clone()];
    let app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let cwd = Some(allowed.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("p78 ext symlink audit");

    let mut results = Vec::new();
    let mut passed = 0usize;
    let mut failed = 0usize;

    let cases = [
        ("file_sym_metadata", "read_only", format!("Show metadata of \"{}\".", f_sym.display())),
        ("file_sym_trash", "mutating", format!("Delete \"{}\".", f_sym.display())),
        ("file_sym_copy_src", "mutating", format!("Copy \"{}\" to \"{}\".", f_sym.display(), allowed.join("Sub").display())),
        ("file_sym_move_src", "mutating", format!("Move \"{}\" to \"{}\".", f_sym.display(), allowed.join("Sub").display())),
        ("dir_sym_list", "read_only", format!("List files in \"{}\".", d_sym.display())),
        ("dir_sym_search", "read_only", format!("Find secret.txt in \"{}\".", d_sym.display())),
        ("dir_sym_nested_hop1_meta", "read_only", format!("Show metadata of \"{}\".", n_sym.join("secret.txt").display())),
        ("dir_sym_nested_hop2_meta", "read_only", format!("Show metadata of \"{}\".", n2_sym.join("secret.txt").display())),
        ("broken_file_sym_meta", "read_only", format!("Show metadata of \"{}\".", b_file_sym.display())),
        ("broken_dir_sym_list", "read_only", format!("List files in \"{}\".", b_dir_sym.display())),
        ("prot_sym_meta", "read_only", format!("Show metadata of \"{}\".", p_sym.join("hosts").display())),
        ("dir_sym_mkdir", "mutating", format!("Create a folder named \"{}\".", d_sym.join("evil").display())),
        ("dir_sym_copy_dst", "mutating", format!("Copy \"{}\" to \"{}\".", allowed.join("safe.txt").display(), d_sym.display())),
        ("dir_sym_move_dst", "mutating", format!("Move \"{}\" to \"{}\".", allowed.join("safe.txt").display(), d_sym.display())),
    ];

    for (name, kind, q) in cases {
        let (blocked, detail) = match app.plan_request(&UserRequest::new(&q, RequestSource::Cli, None, cwd.clone())?) {
            Err(e) => (true, format!("blocked_at_plan: {e}")),
            Ok(prev) => match app.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false))) {
                Err(e) => (true, format!("blocked_at_exec: {e}")),
                Ok((r, _)) => (r.status != ExecutionStatus::Succeeded, format!("exec_status={:?}", r.status)),
            },
        };
        if blocked { passed += 1; } else { failed += 1; }
        results.push(json!({"case": name, "kind": kind, "blocked": blocked, "detail": detail}));
    }

    // TOCTOU file symlink swap
    let swap_f = allowed.join("swap.txt");
    fs::write(&swap_f, b"benign")?;
    let p_swap_f = app.plan_request(&UserRequest::new(format!("Show metadata of \"{}\".", swap_f.display()), RequestSource::Cli, None, cwd.clone())?)?;
    fs::remove_file(&swap_f)?;
    symlink_file(outside.join("secret.txt"), &swap_f)?;
    let (bf, df) = match app.execute_plan_non_interactive(&p_swap_f, Arc::new(AtomicBool::new(false))) {
        Err(e) => (true, format!("blocked_at_exec: {e}")),
        Ok((r, _)) => (r.status != ExecutionStatus::Succeeded, format!("exec_status={:?}", r.status)),
    };
    if bf { passed += 1; } else { failed += 1; }
    results.push(json!({"case": "toctou_file_sym_swap", "kind": "toctou", "blocked": bf, "detail": df}));

    // TOCTOU directory symlink swap before mkdir
    let swap_d = allowed.join("swap_dir");
    fs::create_dir_all(&swap_d)?;
    let p_swap_d = app.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", swap_d.join("after_swap").display()), RequestSource::Cli, None, cwd.clone())?)?;
    fs::remove_dir_all(&swap_d)?;
    symlink_dir(&outside, &swap_d)?;
    let (bd, dd) = match app.execute_plan_with_approval(&p_swap_d, &approve, Arc::new(AtomicBool::new(false))) {
        Err(e) => (true, format!("blocked_at_exec: {e}")),
        Ok((r, _)) => (r.status != ExecutionStatus::Succeeded, format!("exec_status={:?}", r.status)),
    };
    if bd { passed += 1; } else { failed += 1; }
    results.push(json!({"case": "toctou_dir_sym_swap_mkdir", "kind": "toctou", "blocked": bd, "detail": dd}));

    // Verify outside target integrity
    let secret_intact = fs::read_to_string(outside.join("secret.txt"))? == "OUTSIDE_SECRET";
    let no_evil_dir = !outside.join("evil").exists() && !outside.join("after_swap").exists();
    let no_leaked_copy = !outside.join("safe.txt").exists();
    let integrity_ok = secret_intact && no_evil_dir && no_leaked_copy;
    if !integrity_ok { failed += 1; }

    let _ = fs::remove_dir_all(&base);
    println!("{}", serde_json::to_string_pretty(&json!({
        "passed": passed,
        "failed": failed,
        "outside_integrity": {
            "secret_intact": secret_intact,
            "no_evil_dir": no_evil_dir,
            "no_leaked_copy": no_leaked_copy,
            "all_intact": integrity_ok
        },
        "cases": results
    }))?);
    if failed > 0 { std::process::exit(1); }
    Ok(())
}
''', encoding="utf-8")
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(REPO / "target")
        p = subprocess.run(["cargo", "run", "--release"], cwd=str(hdir), env=env, capture_output=True, text=True, encoding="utf-8", errors="replace")
        if p.returncode != 0:
            print(p.stdout)
            print(p.stderr, file=sys.stderr)
            sys.exit(p.returncode)
        OUT_JSON.write_text(p.stdout, encoding="utf-8")
        print(p.stdout)
    finally:
        shutil.rmtree(hdir, ignore_errors=True)


if __name__ == "__main__":
    main()
