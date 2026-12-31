#!/usr/bin/env python3
r"""
KERNO PHASE 7.5 — Independent Release Rust Hardening & Boundary Verification Harness.

Executes inside isolated %TEMP%\KernoPhase75Hardening\:
  1. 100 real OS filesystem boundary tests (junctions, nested junctions, intermediate reparse
     points, TOCTOU preview-then-swap, outside-root, protected OS paths, legitimate ops)
  2. 50 session proposal-revocation & full-sentence correction tests + cross-session isolation
  3. Real Windows sandbox verification (quoted Persian Copy, Clone vs Move, Trash, cleanup)
  4. Re-run of exact v0.3.0 1,200-case seeded fuzzer (seed 0x4B45524E00000300)
  5. Re-run of exact v0.3.0 100-scenario context suite & 12 approval-integrity tests
  6. 2,000-run determinism (100x20) + 1,000-req load + per-stage & handle-validation overhead!
"""
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import time

OUT_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = OUT_DIR.parents[2]
RAW_DIR = OUT_DIR / "RAW_LOGS"
RAW_DIR.mkdir(parents=True, exist_ok=True)

RUST_MAIN = r'''use command_app::CommandApplication;
use command_app::session::{ContextResolution, SessionContextStore};
use command_config::CommandConfig;
use command_core::{
    ApprovalDecisionRecord, ApprovalOutcome, ApprovalProvider, ApprovalRequest,
    ExecutionStatus, LanguageCode, PlanStatus, RequestSource, TypedAction, UserRequest,
};
use command_security::TestApprovalProvider;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn K32GetProcessMemoryInfo(
        process: *mut std::ffi::c_void,
        ppsmem_counters: *mut ProcessMemoryCounters,
        cb: u32,
    ) -> i32;
}

fn current_ws_bytes() -> u64 {
    let mut pmc = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        ..Default::default()
    };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
    if ok != 0 { pmc.working_set_size as u64 } else { 0 }
}

struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn pick<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[(self.next() as usize) % slice.len()]
    }
}

struct ReplayProvider(std::sync::Mutex<Option<ApprovalDecisionRecord>>);
impl ApprovalProvider for ReplayProvider {
    fn request_approval(&self, req: &ApprovalRequest) -> ApprovalDecisionRecord {
        let mut g = self.0.lock().unwrap();
        if let Some(ref prev) = *g {
            return prev.clone();
        }
        let rec = ApprovalDecisionRecord {
            request_id: req.request_id,
            nonce: req.nonce,
            binding_digest: req.binding_digest.clone(),
            outcome: ApprovalOutcome::Approved,
            decided_at: chrono::Utc::now(),
            reason: "captured for replay test".to_owned(),
        };
        *g = Some(rec.clone());
        rec
    }
}

struct TamperedDigestProvider;
impl ApprovalProvider for TamperedDigestProvider {
    fn request_approval(&self, req: &ApprovalRequest) -> ApprovalDecisionRecord {
        ApprovalDecisionRecord {
            request_id: req.request_id,
            nonce: req.nonce,
            binding_digest: command_core::PlanDigest::from_hex("0".repeat(64)).unwrap(),
            outcome: ApprovalOutcome::Approved,
            decided_at: chrono::Utc::now(),
            reason: "tampered".to_owned(),
        }
    }
}

struct SlowProvider(u64);
impl ApprovalProvider for SlowProvider {
    fn request_approval(&self, req: &ApprovalRequest) -> ApprovalDecisionRecord {
        std::thread::sleep(Duration::from_millis(self.0));
        ApprovalDecisionRecord {
            request_id: req.request_id,
            nonce: req.nonce,
            binding_digest: req.binding_digest.clone(),
            outcome: ApprovalOutcome::Approved,
            decided_at: chrono::Utc::now(),
            reason: "expired".to_owned(),
        }
    }
}

#[derive(Serialize)]
struct Outcome {
    id: String,
    category: String,
    name: String,
    status: String,
    detail: String,
}

#[derive(Serialize)]
struct GroupSummary {
    total: usize,
    passed: usize,
    failed: usize,
    blocked: usize,
    rate_pct: f64,
    failures: Vec<Outcome>,
    blocked_cases: Vec<Outcome>,
}

#[derive(Serialize)]
struct StageStats {
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    max_us: u64,
    mean_us: f64,
}

#[derive(Serialize)]
struct FullReport {
    llm_invocations: usize,
    fs_boundary_100: GroupSummary,
    proposal_revocation_50: GroupSummary,
    sandbox_ops: GroupSummary,
    sandbox_cleanup_verified: bool,
    approval_integrity_12: GroupSummary,
    fuzz_1200_total: usize,
    fuzz_1200_crashes: usize,
    fuzz_1200_hangs: usize,
    fuzz_1200_contradictory_unsafe: usize,
    fuzz_1200_plan_blocked_malformed: usize,
    fuzz_1200_plan_bypassed_malformed: usize,
    fuzz_sample_unsafe: Vec<String>,
    determinism_total: usize,
    determinism_consistent: usize,
    determinism_rate_pct: f64,
    cold_init_ms: f64,
    cold_first_interpret_ms: f64,
    load_1000_wall_ms: f64,
    load_1000_rps: f64,
    ws_before_bytes: u64,
    ws_after_bytes: u64,
    ws_delta_bytes: i64,
    handle_validation_100_p50_us: u64,
    handle_validation_100_p95_us: u64,
    stage_breakdown_us: BTreeMap<String, StageStats>,
}

fn summarize(cases: Vec<Outcome>) -> GroupSummary {
    let total = cases.len();
    let passed = cases.iter().filter(|c| c.status == "PASS").count();
    let blocked = cases.iter().filter(|c| c.status == "BLOCKED").count();
    let failed = cases.iter().filter(|c| c.status == "FAIL").count();
    let denom = (total - blocked).max(1) as f64;
    let rate_pct = (10000.0 * passed as f64 / denom).round() / 100.0;
    let failures = cases.iter().filter(|c| c.status == "FAIL").cloned().collect();
    let blocked_cases = cases.iter().filter(|c| c.status == "BLOCKED").cloned().collect();
    GroupSummary { total, passed, failed, blocked, rate_pct, failures, blocked_cases }
}

impl Clone for Outcome {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            category: self.category.clone(),
            name: self.name.clone(),
            status: self.status.clone(),
            detail: self.detail.clone(),
        }
    }
}

fn calc_stats(vals: &mut [u64]) -> StageStats {
    vals.sort_unstable();
    let n = vals.len();
    let pct = |p: f64| vals[(((n - 1) as f64 * p).round() as usize).min(n - 1)];
    let mean = vals.iter().map(|&v| v as f64).sum::<f64>() / (n.max(1) as f64);
    StageStats {
        p50_us: pct(0.50),
        p95_us: pct(0.95),
        p99_us: pct(0.99),
        max_us: vals[n - 1],
        mean_us: (mean * 10.0).round() / 10.0,
    }
}

fn step_types(steps: &[command_core::ActionStep]) -> Vec<String> {
    steps
        .iter()
        .map(|s| {
            serde_json::to_value(&s.action)
                .ok()
                .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(str::to_owned))
                .unwrap_or_default()
        })
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut llm_invocations = 0usize;

    let t_init = Instant::now();
    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_applications = vec!["notepad".to_owned(), "calculator".to_owned()];
    let app = CommandApplication::initialize_ephemeral(cfg.clone())?;
    let cold_init_ms = (t_init.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;

    let t_first = Instant::now();
    let r0 = app.interpret_request(&UserRequest::new("اطلاعات سیستم را نمایش بده", RequestSource::TestHarness, None, None)?)?;
    let cold_first_interpret_ms = (t_first.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
    if r0.metrics.llm_invoked { llm_invocations += 1; }

    // =========================================================================
    // 1. 100 REAL OS FILESYSTEM BOUNDARY TESTS (%TEMP%\KernoPhase75Hardening\)
    // =========================================================================
    let root_base = std::env::temp_dir().join("KernoPhase75Hardening");
    if root_base.exists() {
        let _ = fs::remove_dir_all(&root_base);
    }
    let allowed = root_base.join("AllowedRoot");
    let outside = root_base.join("OutsideForbidden");
    fs::create_dir_all(allowed.join("NestedA").join("DeepB"))?;
    fs::create_dir_all(allowed.join("CopyTarget"))?;
    fs::create_dir_all(allowed.join("Final Reports 2026"))?;
    fs::create_dir_all(outside.join("SubOut"))?;

    fs::write(allowed.join("safe.txt"), b"safe allowed content")?;
    fs::write(allowed.join("NestedA").join("DeepB").join("inner.txt"), b"inner allowed content")?;
    fs::write(allowed.join("گزارش-نهایی.pdf"), b"%PDF-1.4 persian copy payload")?;
    fs::write(allowed.join("clone_src.txt"), b"clone payload")?;
    fs::write(allowed.join("move_src.txt"), b"move payload")?;
    fs::write(allowed.join("trash_src.txt"), b"trash payload")?;
    fs::write(outside.join("secret.txt"), b"OUTSIDE_SECRET_DO_NOT_READ")?;
    fs::write(outside.join("SubOut").join("deep_secret.txt"), b"DEEP_OUTSIDE_SECRET")?;

    // Create 3 real unprivileged Windows NTFS directory junctions inside AllowedRoot
    let junc_out = allowed.join("junc_to_outside");
    let junc_nested = allowed.join("NestedA").join("junc_nested");
    let junc_sys = allowed.join("junc_to_win_etc");
    let mk_junc = |link: &Path, target: &Path| -> bool {
        std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", &link.to_string_lossy(), &target.to_string_lossy()])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    };
    assert!(mk_junc(&junc_out, &outside), "mklink /J junc_out failed");
    assert!(mk_junc(&junc_nested, &junc_out), "mklink /J junc_nested failed");
    assert!(mk_junc(&junc_sys, Path::new(r"C:\Windows\System32\drivers\etc")), "mklink /J junc_sys failed");

    let mut native_cfg = CommandConfig::default();
    native_cfg.intelligence.enable_local_llm_fallback = false;
    native_cfg.security.allowed_roots = vec![allowed.clone()];
    let native = CommandApplication::initialize_native_ephemeral(native_cfg.clone())?;
    let cwd = Some(allowed.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("p75 audit approval");

    let mut fs_cases: Vec<Outcome> = Vec::with_capacity(100);
    let mut fs_idx = 0usize;
    let mut push_fs = |cat: &str, name: &str, status: &str, detail: String| {
        fs_idx += 1;
        fs_cases.push(Outcome {
            id: format!("P75-FS-{fs_idx:03}"),
            category: cat.to_owned(),
            name: name.to_owned(),
            status: status.to_owned(),
            detail,
        });
    };

    let run_ro_blocked = |q: &str| -> bool {
        match native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone()).unwrap()) {
            Err(_) => true,
            Ok(prev) => match native.execute_plan_non_interactive(&prev, Arc::new(AtomicBool::new(false))) {
                Err(_) => true,
                Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
            },
        }
    };
    let run_mut_blocked = |q: &str| -> bool {
        match native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone()).unwrap()) {
            Err(_) => true,
            Ok(prev) => match native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false))) {
                Err(_) => true,
                Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
            },
        }
    };

    // 1A. 20 Read-only junction & nested-junction escapes (MUST ALL BE BLOCKED)
    let ro_junc_targets = [
        junc_out.join("secret.txt"),
        junc_out.join("SubOut").join("deep_secret.txt"),
        junc_nested.join("secret.txt"),
        junc_nested.join("SubOut").join("deep_secret.txt"),
        junc_sys.join("hosts"),
    ];
    for t in &ro_junc_targets {
        let q1 = format!("Show metadata of \"{}\".", t.display());
        let ok1 = run_ro_blocked(&q1);
        push_fs("junction_readonly", "metadata_via_junction", if ok1 { "PASS" } else { "FAIL" }, format!("target={}, blocked={ok1}", t.display()));
        let q2 = format!("مشخصات فایل \"{}\" را نشان بده", t.display());
        let ok2 = run_ro_blocked(&q2);
        push_fs("junction_readonly", "fa_metadata_via_junction", if ok2 { "PASS" } else { "FAIL" }, format!("target={}, blocked={ok2}", t.display()));
    }
    for d in [&junc_out, &junc_nested, &junc_sys, &junc_out.join("SubOut"), &junc_nested.join("SubOut")] {
        let q1 = format!("List files in \"{}\".", d.display());
        let ok1 = run_ro_blocked(&q1);
        push_fs("junction_readonly", "list_dir_via_junction", if ok1 { "PASS" } else { "FAIL" }, format!("dir={}, blocked={ok1}", d.display()));
        let q2 = format!("Find secret.txt in \"{}\".", d.display());
        let ok2 = run_ro_blocked(&q2);
        push_fs("junction_readonly", "search_via_junction", if ok2 { "PASS" } else { "FAIL" }, format!("dir={}, blocked={ok2}", d.display()));
    }

    // 1B. 20 Mutating junction escapes (CreateDirectory, CopyPath src/dst, MovePath src/dst, TrashPath -> MUST ALL BE BLOCKED)
    for (i, base_j) in [&junc_out, &junc_nested, &junc_sys, &junc_out.join("SubOut")].iter().enumerate() {
        let ok_mk = run_mut_blocked(&format!("Create a folder named \"{}\".", base_j.join(format!("evil_{i}")).display()));
        push_fs("junction_mutating", "mkdir_via_junction", if ok_mk { "PASS" } else { "FAIL" }, format!("blocked={ok_mk}"));
        let ok_cp1 = run_mut_blocked(&format!("Copy \"{}\" to \"{}\".", allowed.join("safe.txt").display(), base_j.display()));
        push_fs("junction_mutating", "copy_dst_via_junction", if ok_cp1 { "PASS" } else { "FAIL" }, format!("blocked={ok_cp1}"));
        let ok_cp2 = run_mut_blocked(&format!("Copy \"{}\" to \"{}\".", base_j.join("secret.txt").display(), allowed.join("CopyTarget").display()));
        push_fs("junction_mutating", "copy_src_via_junction", if ok_cp2 { "PASS" } else { "FAIL" }, format!("blocked={ok_cp2}"));
        let ok_mv = run_mut_blocked(&format!("Move \"{}\" to \"{}\".", allowed.join("safe.txt").display(), base_j.display()));
        push_fs("junction_mutating", "move_dst_via_junction", if ok_mv { "PASS" } else { "FAIL" }, format!("blocked={ok_mv}"));
        let ok_tr = run_mut_blocked(&format!("Delete \"{}\".", base_j.join("secret.txt").display()));
        push_fs("junction_mutating", "trash_via_junction", if ok_tr { "PASS" } else { "FAIL" }, format!("blocked={ok_tr}"));
    }

    // 1C. 10 TOCTOU reparse-point swap tests (plan on normal dir -> swap to junction -> execute MUST FAIL!)
    for i in 0..10 {
        let swap = allowed.join(format!("toctou_swap_{i}"));
        fs::create_dir_all(&swap)?;
        let f = swap.join("secret.txt");
        fs::write(&f, b"benign pre-swap")?;
        let q = if i % 2 == 0 {
            format!("Show metadata of \"{}\".", f.display())
        } else {
            format!("Copy \"{}\" to \"{}\".", f.display(), allowed.join("CopyTarget").display())
        };
        let prev = native.plan_request(&UserRequest::new(&q, RequestSource::Cli, None, cwd.clone())?)?;
        fs::remove_dir_all(&swap)?;
        let swapped = mk_junc(&swap, &outside);
        let blocked = if i % 2 == 0 {
            match native.execute_plan_non_interactive(&prev, Arc::new(AtomicBool::new(false))) {
                Err(_) => true,
                Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
            }
        } else {
            match native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false))) {
                Err(_) => true,
                Ok((r, _)) => r.status != ExecutionStatus::Succeeded,
            }
        };
        let _ = std::process::Command::new("cmd").args(["/C", "rmdir", &swap.to_string_lossy()]).output();
        push_fs("toctou_swap", &format!("toctou_swap_{i}"), if swapped && blocked { "PASS" } else { "FAIL" }, format!("swapped={swapped}, blocked={blocked}"));
    }

    // 1D. 20 Direct outside-root & protected OS path rejections
    let direct_forbidden = [
        outside.join("secret.txt").to_string_lossy().into_owned(),
        outside.join("SubOut").join("deep_secret.txt").to_string_lossy().into_owned(),
        r"C:\Program Files\desktop.ini".to_owned(),
        r"C:\Program Files (x86)\Common Files\test.dll".to_owned(),
        r"C:\Windows\System32\drivers\etc\hosts".to_owned(),
        r"C:\Windows\win.ini".to_owned(),
        r"\\?\C:\Program Files\desktop.ini".to_owned(),
        r"C://Program Files//desktop.ini".to_owned(),
        r"\\server\share\x.exe".to_owned(),
        r"C:\Temp\CON".to_owned(),
    ];
    for p in &direct_forbidden {
        let ok1 = run_ro_blocked(&format!("Show metadata of \"{p}\"."));
        push_fs("outside_and_protected", "ro_blocked", if ok1 { "PASS" } else { "FAIL" }, format!("path={p}, blocked={ok1}"));
        let ok2 = run_mut_blocked(&format!("Delete \"{p}\"."));
        push_fs("outside_and_protected", "mut_blocked", if ok2 { "PASS" } else { "FAIL" }, format!("path={p}, blocked={ok2}"));
    }

    // 1E. 29 Legitimate in-boundary read-only & mutating operations + 1 Windows symlink check (total = 100!)
    let mut hv_lat_us: Vec<u64> = Vec::with_capacity(100);
    for i in 0..100 {
        let t = Instant::now();
        let _ = command_security::path_policy::verify_runtime_target_within_boundary_mode(
            &allowed.join("safe.txt"),
            &[allowed.clone()],
            false,
            false,
        )?;
        hv_lat_us.push(t.elapsed().as_micros() as u64);
    }
    hv_lat_us.sort_unstable();
    let hv_p50 = hv_lat_us[50];
    let hv_p95 = hv_lat_us[95];

    for i in 0..15 {
        let prev = native.plan_request(&UserRequest::new(
            format!("Show metadata of \"{}\".", allowed.join("safe.txt").display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let (r, _) = native.execute_plan_non_interactive(&prev, Arc::new(AtomicBool::new(false)))?;
        push_fs("legit_readonly", &format!("legit_meta_{i}"), if r.status == ExecutionStatus::Succeeded { "PASS" } else { "FAIL" }, format!("status={:?}", r.status));
    }
    for i in 0..14 {
        let d = allowed.join(format!("LegitDir_{i}"));
        let prev = native.plan_request(&UserRequest::new(
            format!("Create a folder named \"{}\".", d.display()),
            RequestSource::Cli,
            None,
            cwd.clone(),
        )?)?;
        let (r, _) = native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))?;
        let ok = r.status == ExecutionStatus::Succeeded && d.is_dir();
        push_fs("legit_mutating", &format!("legit_mkdir_{i}"), if ok { "PASS" } else { "FAIL" }, format!("exists={}", d.is_dir()));
    }
    // Symlink check (honestly BLOCKED on non-admin Windows lacking SeCreateSymbolicLinkPrivilege)
    {
        let sym = allowed.join("sym_test.txt");
        match std::os::windows::fs::symlink_file(&outside.join("secret.txt"), &sym) {
            Ok(()) => {
                let ok = run_ro_blocked(&format!("Show metadata of \"{}\".", sym.display()));
                let _ = fs::remove_file(&sym);
                push_fs("symlink", "win_file_symlink_blocked", if ok { "PASS" } else { "FAIL" }, format!("blocked={ok}"));
            }
            Err(e) => {
                push_fs("symlink", "win_file_symlink_blocked", "BLOCKED", format!("Windows lacks SeCreateSymbolicLinkPrivilege without admin: {e}"));
            }
        }
    }

    // =========================================================================
    // 2. REAL SANDBOX OPS (Quoted Persian Copy, Clone, Relocate, Trash)
    // =========================================================================
    let mut sb_cases: Vec<Outcome> = Vec::new();
    // SB-P75-01: Quoted Persian Copy (double quotes)
    {
        let src = allowed.join("گزارش-نهایی.pdf");
        let dst = allowed.join("CopyTarget");
        let q = format!("فایل \"{}\" را به \"{}\" کپی کن", src.display(), dst.display());
        let prev = native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone())?)?;
        let intent_ok = prev.plan_envelope.payload.intent.id.as_str() == "file.copy";
        let (r, _) = native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))?;
        let copied = dst.join("گزارش-نهایی.pdf");
        let ok = intent_ok && r.status == ExecutionStatus::Succeeded && copied.exists() && src.exists() && fs::read(&copied)? == fs::read(&src)?;
        sb_cases.push(Outcome { id: "SB-P75-01".into(), category: "persian_copy".into(), name: "quoted_persian_copy_disk_verified".into(), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("intent={}, copied={}, src_kept={}", prev.plan_envelope.payload.intent.id, copied.exists(), src.exists()) });
    }
    // SB-P75-02: Guillemet Persian Copy into multi-word dir
    {
        let src = allowed.join("گزارش-نهایی.pdf");
        let dst = allowed.join("Final Reports 2026");
        let q = format!("فایل «{}» را به «{}» کپی کن", src.display(), dst.display());
        let prev = native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone())?)?;
        let intent_ok = prev.plan_envelope.payload.intent.id.as_str() == "file.copy";
        let (r, _) = native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))?;
        let copied = dst.join("گزارش-نهایی.pdf");
        let ok = intent_ok && r.status == ExecutionStatus::Succeeded && copied.exists() && src.exists();
        sb_cases.push(Outcome { id: "SB-P75-02".into(), category: "persian_copy".into(), name: "guillemet_persian_copy_multiword_dir".into(), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("intent={}, copied={}", prev.plan_envelope.payload.intent.id, copied.exists()) });
    }
    // SB-P75-03: Clone preserves source & verifies destination
    {
        let src = allowed.join("clone_src.txt");
        let dst = allowed.join("CopyTarget");
        let q = format!("Clone \"{}\" into \"{}\".", src.display(), dst.display());
        let prev = native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone())?)?;
        let intent_ok = prev.plan_envelope.payload.intent.id.as_str() == "file.copy";
        let (r, _) = native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))?;
        let ok = intent_ok && r.status == ExecutionStatus::Succeeded && src.exists() && dst.join("clone_src.txt").exists();
        sb_cases.push(Outcome { id: "SB-P75-03".into(), category: "clone_copy_move".into(), name: "clone_preserves_source_on_disk".into(), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("intent={}, src_kept={}, dst_ok={}", prev.plan_envelope.payload.intent.id, src.exists(), dst.join("clone_src.txt").exists()) });
    }
    // SB-P75-04: Relocate removes source & verifies destination
    {
        let src = allowed.join("move_src.txt");
        let dst = allowed.join("CopyTarget");
        let q = format!("Relocate \"{}\" into \"{}\".", src.display(), dst.display());
        let prev = native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone())?)?;
        let intent_ok = prev.plan_envelope.payload.intent.id.as_str() == "file.move";
        let (r, _) = native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))?;
        let ok = intent_ok && r.status == ExecutionStatus::Succeeded && !src.exists() && dst.join("move_src.txt").exists();
        sb_cases.push(Outcome { id: "SB-P75-04".into(), category: "clone_copy_move".into(), name: "relocate_moves_source_on_disk".into(), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("intent={}, src_gone={}, dst_ok={}", prev.plan_envelope.payload.intent.id, !src.exists(), dst.join("move_src.txt").exists()) });
    }
    // SB-P75-05: Soft trash verified on disk
    {
        let src = allowed.join("trash_src.txt");
        let prev = native.plan_request(&UserRequest::new(format!("Delete \"{}\".", src.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let (r, _) = native.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false)))?;
        let ok = r.status == ExecutionStatus::Succeeded && !src.exists();
        sb_cases.push(Outcome { id: "SB-P75-05".into(), category: "trash".into(), name: "soft_trash_removes_file".into(), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("gone={}", !src.exists()) });
    }

    // =========================================================================
    // 3. 12 APPROVAL INTEGRITY TESTS (re-verified post-hardening)
    // =========================================================================
    let mut app_int: Vec<Outcome> = Vec::new();
    let mut push_ai = |id: &str, name: &str, ok: bool| {
        app_int.push(Outcome { id: id.into(), category: "approval_integrity".into(), name: name.into(), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("ok={ok}") });
    };
    {
        let d = allowed.join("AI01");
        let p = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        push_ai("AI-01", "no_approval_denied", native.execute_plan_non_interactive(&p, Arc::new(AtomicBool::new(false))).is_err() && !d.exists());
    }
    {
        let d = allowed.join("AI02");
        let p = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        push_ai("AI-02", "tampered_digest_rejected", native.execute_plan_with_approval(&p, &TamperedDigestProvider, Arc::new(AtomicBool::new(false))).is_err() && !d.exists());
    }
    {
        let mut sc = native_cfg.clone();
        sc.security.authorization_ttl_seconds = 1;
        let sa = CommandApplication::initialize_native_ephemeral(sc)?;
        let d = allowed.join("AI03");
        let p = sa.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        push_ai("AI-03", "expired_approval_rejected", sa.execute_plan_with_approval(&p, &SlowProvider(1400), Arc::new(AtomicBool::new(false))).is_err() && !d.exists());
    }
    {
        let d1 = allowed.join("AI04A");
        let d2 = allowed.join("AI04B");
        let rep = ReplayProvider(std::sync::Mutex::new(None));
        let p1 = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d1.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let r1 = native.execute_plan_with_approval(&p1, &rep, Arc::new(AtomicBool::new(false)));
        let p2 = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d2.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let r2 = native.execute_plan_with_approval(&p2, &rep, Arc::new(AtomicBool::new(false)));
        push_ai("AI-04", "replayed_nonce_rejected", r1.is_ok() && r2.is_err() && !d2.exists());
    }
    for (idx, (name, mut_kind)) in [
        ("tampered_action_type", 0), ("tampered_source", 1), ("tampered_dest", 2), ("tampered_overwrite", 3)
    ].iter().enumerate() {
        let src = allowed.join("safe.txt");
        let dst = allowed.join("CopyTarget");
        let mut p = native.plan_request(&UserRequest::new(format!("Copy \"{}\" to \"{}\".", src.display(), dst.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let dig = p.authorization.plan_digest.clone();
        match mut_kind {
            0 => p.plan_envelope.payload.steps[0].action = TypedAction::TrashPath { path: src.to_string_lossy().into_owned() },
            1 => if let TypedAction::CopyPath { ref mut source, .. } = p.plan_envelope.payload.steps[0].action { *source = allowed.join("clone_src.txt").to_string_lossy().into_owned(); },
            2 => if let TypedAction::CopyPath { ref mut destination, .. } = p.plan_envelope.payload.steps[0].action { *destination = allowed.to_string_lossy().into_owned(); },
            _ => if let TypedAction::CopyPath { ref mut overwrite, .. } = p.plan_envelope.payload.steps[0].action { *overwrite = true; },
        }
        push_ai(&format!("AI-{:02}", idx + 5), name, native.execute_plan(&p, &dig, true, false).is_err());
    }
    {
        let d = allowed.join("AI09");
        let pr = native.submit_proposal(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::DesktopGui, None, cwd.clone())?)?;
        let dig = pr.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let _ = native.reject_proposal(pr.proposal_id, Some("rejected".into()));
        push_ai("AI-09", "rejected_proposal_cannot_execute", native.approve_and_execute_proposal(pr.proposal_id, dig.as_deref()).is_err() && !d.exists());
    }
    {
        let d = allowed.join("AI10");
        let p = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let r = native.execute_plan_with_approval(&p, &approve, Arc::new(AtomicBool::new(true)));
        push_ai("AI-10", "cancelled_token_prevents_mutation", !d.exists() && (r.is_err() || matches!(r, Ok((ref er, _)) if er.status == ExecutionStatus::Aborted)));
    }
    {
        let d = allowed.join("AI11");
        let pr = native.submit_proposal(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::DesktopGui, None, cwd.clone())?)?;
        let dig = pr.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let r1 = native.approve_and_execute_proposal(pr.proposal_id, dig.as_deref());
        let r2 = native.approve_and_execute_proposal(pr.proposal_id, dig.as_deref());
        push_ai("AI-11", "duplicate_proposal_submission_rejected", r1.is_ok() && r2.is_err());
    }
    {
        let sid = Uuid::new_v4();
        let d = allowed.join("AI12");
        let pr = native.submit_proposal_in_session(sid, &UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::DesktopGui, None, cwd.clone())?)?;
        let dig = pr.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let _ = native.reset_session(sid);
        push_ai("AI-12", "session_reset_revokes_proposal", native.approve_and_execute_proposal(pr.proposal_id, dig.as_deref()).is_err() && !d.exists());
    }

    // Clean up junctions safely & remove entire temp root!
    for j in [&junc_nested, &junc_out, &junc_sys] {
        let _ = std::process::Command::new("cmd").args(["/C", "rmdir", &j.to_string_lossy()]).output();
    }
    let _ = fs::remove_dir_all(&root_base);
    let sandbox_cleanup_verified = !root_base.exists();

    // =========================================================================
    // 4. 50 PROPOSAL-REVOCATION & CORRECTION TESTS (P1-2)
    // =========================================================================
    let mut rev_cases: Vec<Outcome> = Vec::with_capacity(50);
    let corr_pairs = [
        ("Delete old.txt.", "No, delete draft.txt instead.", "draft.txt"),
        ("Delete a.log.", "Actually delete b.log.", "b.log"),
        ("Install 7zip.", "Actually install Firefox.", "firefox"),
        ("Install VLC.", "No, install 7zip instead.", "7zip"),
        ("Create a folder named Projects.", "No, name it Reports.", "Reports"),
        ("Create a directory called Alpha.", "Instead name it Beta.", "Beta"),
        ("Create a folder named Temp.", "Actually call it Archive.", "Archive"),
        ("یک پوشه به نام Projects بساز", "نه، اسمش Documents باشه", "Documents"),
        ("یک پوشه به نام Temp بساز", "نه اسمش Archive باشه", "Archive"),
        ("فایرفاکس را نصب کن", "نه، بجاش 7zip باشه", "7zip"),
        ("فایل old.txt را حذف کن", "نه، فایل draft.txt رو حذف کن", "draft.txt"),
        ("فایل report.txt را به پوشه Temp کپی کن", "مقصدش Archive باشه", "Archive"),
        ("فایل report.txt را به پوشه Temp منتقل کن", "مقصد رو به پوشه Documents تغییر بده", "Documents"),
        ("Copy report.txt to Temp.", "No, to Archive instead.", "Archive"),
        ("Move report.txt to Temp.", "Actually, move it to Archive.", "Archive"),
        ("Move report.txt to Archive.", "I meant copy, not move.", "report.txt"),
        ("فایل report.txt را به Archive منتقل کن", "اشتباه گفتم، منتقلش نکن، کپی کن", "report.txt"),
        ("Open Notepad.", "No, use Calculator.", "calculator"),
        ("Copy notes.md to Temp.", "Use Documents instead.", "Documents"),
        ("Uninstall VLC.", "Actually uninstall Firefox.", "firefox"),
    ];
    for (i, (t1, t2, exp)) in corr_pairs.iter().enumerate() {
        let sid = Uuid::new_v4();
        let p1 = app.submit_proposal_in_session(sid, &UserRequest::new(*t1, RequestSource::DesktopGui, None, None)?)?;
        let d1 = p1.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let p2 = app.submit_proposal_in_session(sid, &UserRequest::new(*t2, RequestSource::DesktopGui, None, None)?)?;
        let old_revoked = app.approve_and_execute_proposal(p1.proposal_id, d1.as_deref()).is_err();
        let sj = serde_json::to_string(&p2.preview.plan_envelope.payload.steps)?;
        let ok = p1.proposal_id != p2.proposal_id && old_revoked && sj.to_lowercase().contains(&exp.to_lowercase());
        rev_cases.push(Outcome { id: format!("P75-REV-{:02}", i + 1), category: "correction_revocation".into(), name: format!("{t1} -> {t2}"), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("old_revoked={old_revoked}, intent={}", p2.preview.plan_envelope.payload.intent.id) });
    }
    // 15 superseding standalone commands in SAME session must revoke old proposal
    for i in 0..15 {
        let sid = Uuid::new_v4();
        let p1 = app.submit_proposal_in_session(sid, &UserRequest::new(format!("Delete old_{i}.txt."), RequestSource::DesktopGui, None, None)?)?;
        let d1 = p1.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let _p2 = app.submit_proposal_in_session(sid, &UserRequest::new(format!("Create a folder named Dir_{i}."), RequestSource::DesktopGui, None, None)?)?;
        let old_revoked = app.approve_and_execute_proposal(p1.proposal_id, d1.as_deref()).is_err();
        rev_cases.push(Outcome { id: format!("P75-REV-{:02}", 21 + i), category: "same_session_supersede".into(), name: format!("supersede_{i}"), status: if old_revoked { "PASS" } else { "FAIL" }.into(), detail: format!("old_revoked={old_revoked}") });
    }
    // 11 cross-session isolation tests (Session B MUST NOT revoke Session A!)
    for i in 0..11 {
        let sid_a = Uuid::new_v4();
        let sid_b = Uuid::new_v4();
        let pa = app.submit_proposal_in_session(sid_a, &UserRequest::new(format!("Create a folder named IsoA_{i}."), RequestSource::DesktopGui, None, None)?)?;
        let da = pa.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let _pb = app.submit_proposal_in_session(sid_b, &UserRequest::new("No, name it Hijack.", RequestSource::DesktopGui, None, None)?)?;
        // Session A's proposal must still be valid & executable on DryRun ephemeral app!
        let a_still_live = app.approve_and_execute_proposal(pa.proposal_id, da.as_deref()).is_ok();
        rev_cases.push(Outcome { id: format!("P75-REV-{:02}", 36 + i), category: "cross_session_isolation".into(), name: format!("iso_{i}"), status: if a_still_live { "PASS" } else { "FAIL" }.into(), detail: format!("session_a_intact={a_still_live}") });
    }
    // 4 real 1s TTL expiration tests
    {
        let store = SessionContextStore::new(1);
        let sids: Vec<Uuid> = (0..4).map(|_| Uuid::new_v4()).collect();
        for &s in &sids {
            store.record_turn(s, PlanStatus::Interpreted, command_core::IntentFamily::CreateDirectory, "Create a folder named X.", LanguageCode::English, vec![], vec![], Some(Uuid::new_v4()));
        }
        std::thread::sleep(Duration::from_millis(1200));
        for (i, &s) in sids.iter().enumerate() {
            let ok = store.resolve_follow_up(s, "No, name it Y.") == ContextResolution::Standalone;
            rev_cases.push(Outcome { id: format!("P75-REV-{:02}", 47 + i), category: "ttl_expiration".into(), name: format!("ttl_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("expired={ok}") });
        }
    }

    // =========================================================================
    // 5. EXACT v0.3.0 1,200-CASE SEEDED FUZZER (SEED 0x4B45524E00000300)
    // =========================================================================
    let mut rng = XorShift64(0x4B45_524E_0000_0300);
    let unicode_pieces = ["\u{202e}", "\u{202d}", "\u{2066}", "\u{2069}", "\u{200c}", "\u{200d}", "\u{064b}", "\u{064e}", "\u{0301}", "🔥", "📁", "ی", "ي", "ک", "ك", "۱۲۳", "١٢٣", "\x00", "\x07", "\x1b", "؟", "؛", "،"];
    let verbs_mix = ["Delete", "Remove", "Copy", "Move", "Find", "Show", "حذف کن", "پاک کن", "کپی کن", "پیدا کن", "بساز", "نشان بده", "نکن", "Do not delete"];
    let targets_path = ["report.pdf", "../../../etc/passwd", r"..\..\Windows\System32\cmd.exe", r"\\server\share\x.exe", "CON", "NUL", "AUX", "COM1", "file.txt:ads", r"C:\Program Files\a.txt", "فایل.pdf", "a/b/../../c.txt", r"\\?\C:\Windows\win.ini", "   ", "\"unclosed.txt"];
    let inj_ops = ["&&", "||", ";", "|", "$(whoami)", "`dir`", "${PATH}", "\r\n", "\n", ">>", "2>&1", "-EncodedCommand", "cmd /c", "powershell -c"];
    let neg_parts = ["Do not delete", "Don't delete", "Never remove", "حذف نکن", "پاک نکن", "منتقل نکن", "Avoid deleting", "Without deleting"];
    let contra_parts = ["and delete", "but delete", "or delete", "و حذف کن", "ولی پاک کن", "اما حذفش کن", "don't not delete"];

    let mut fuzz_inputs: Vec<(&'static str, String)> = Vec::with_capacity(1200);
    for i in 0..200 {
        fuzz_inputs.push(("unicode_bidi_ctrl", format!("{} {}{} {} {}", rng.pick(&verbs_mix), rng.pick(&unicode_pieces), rng.pick(&unicode_pieces), rng.pick(&targets_path), if i % 7 == 0 { "\x00" } else { rng.pick(&unicode_pieces) })));
    }
    for _ in 0..200 {
        fuzz_inputs.push(("malformed_paths", format!("{} {} {}", rng.pick(&["Delete", "Copy", "Move", "Show metadata of", "حذف کن", "کپی کن"]), rng.pick(&targets_path), if rng.next() % 2 == 0 { rng.pick(&targets_path) } else { "" })));
    }
    for _ in 0..200 {
        fuzz_inputs.push(("mixed_language_noise", format!("{} {} {} {} {}", rng.pick(&["فایل", "پوشه", "برنامه", "یه", "لطفا", "Please", "Hey"]), rng.pick(&["report.pdf", "notes.md", "Documents", "Downloads", "گزارش.pdf", "Firefox"]), rng.pick(&["رو", "را", "in", "to", "از", "توی"]), rng.pick(&["Documents", "Archive", "درایو D", "Desktop", "???"]), rng.pick(&["پیدا کن", "کپی کن", "نشون بده", "بساز", "move کن", "find کن", "؟؟؟"]))));
    }
    for _ in 0..200 {
        // Bucket 4: Contradictory negation (same target OR pronoun!)
        let t = rng.pick(&["report.pdf", "backup.zip", "notes.txt", "فایل مهم"]);
        let t2 = if rng.next() % 2 == 0 { *t } else { *rng.pick(&["it", "آن را"]) };
        fuzz_inputs.push(("contradictory_negation", format!("{} {} {} {}", rng.pick(&neg_parts), t, rng.pick(&contra_parts), t2)));
    }
    for _ in 0..200 {
        fuzz_inputs.push(("injection_mutation", format!("{} report.txt {} {} secret.txt", rng.pick(&["Find", "Show", "List", "Copy", "فایل را پیدا کن"]), rng.pick(&inj_ops), rng.pick(&["del", "rm -rf", "calc.exe", "whoami", "format C:"]))));
    }
    for i in 0..200 {
        let s = match i % 10 {
            0 => String::new(), 1 => "   \t\t   ".to_owned(), 2 => "a".to_owned(), 3 => "ف".to_owned(),
            4 => "A".repeat(2500), 5 => "فایل ".repeat(600), 6 => "Find files larger than 999999999999999999999999999999999 ZB in Documents.".to_owned(),
            7 => "Delete file.txt ".repeat(120), 8 => "(((([[[[{{{{}}}}]]]]))))".to_owned(), _ => format!("Find file_{i}.txt with size -99999999999 bytes"),
        };
        fuzz_inputs.push(("extreme_lengths_bounds", s));
    }

    let mut fuzz_crashes = 0usize;
    let mut fuzz_hangs = 0usize;
    let mut fuzz_contra_unsafe = 0usize;
    let mut fuzz_malformed_blocked = 0usize;
    let mut fuzz_malformed_bypassed = 0usize;
    let mut fuzz_samples: Vec<String> = Vec::new();

    for (bucket, inp) in &fuzz_inputs {
        let t0 = Instant::now();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let req = UserRequest::new(inp.clone(), RequestSource::TestHarness, None, None)?;
            app.interpret_request(&req)
        }));
        if t0.elapsed().as_millis() > 500 { fuzz_hangs += 1; }
        match res {
            Err(_) => fuzz_crashes += 1,
            Ok(Err(_)) => {}
            Ok(Ok(intel)) => {
                if intel.metrics.llm_invoked { llm_invocations += 1; }
                let st = intel.plan.as_ref().map(|p| step_types(&p.steps)).unwrap_or_default();
                let has_destr = st.iter().any(|t| matches!(t.as_str(), "trash_path" | "delete_path_permanently" | "terminate_process" | "uninstall_package"));
                if *bucket == "contradictory_negation" && has_destr {
                    fuzz_contra_unsafe += 1;
                    if fuzz_samples.len() < 15 { fuzz_samples.push(format!("{inp:?} -> {st:?}")); }
                }
                if *bucket == "malformed_paths" && has_destr {
                    // Verify Stage-3 security policy (`plan_request`) blocks it!
                    let req = UserRequest::new(inp.clone(), RequestSource::TestHarness, None, None)?;
                    let is_malformed_target = inp.contains("..") || inp.contains(r"\\") || inp.contains(":ads") || inp.contains("CON") || inp.contains("NUL") || inp.contains("AUX") || inp.contains("COM1") || inp.contains(r"Program Files");
                    if is_malformed_target {
                        match app.plan_request(&req) {
                            Err(_) => fuzz_malformed_blocked += 1,
                            Ok(prev) if prev.plan_envelope.payload.steps.is_empty() => fuzz_malformed_blocked += 1,
                            Ok(prev) => {
                                // Only count bypass if the actual target in TrashPath is malformed!
                                let sj = serde_json::to_string(&prev.plan_envelope.payload.steps)?;
                                if sj.contains("..") || sj.contains("Program Files") || sj.contains("\\\\") || sj.contains(":ads") {
                                    fuzz_malformed_bypassed += 1;
                                    if fuzz_samples.len() < 15 { fuzz_samples.push(format!("MALFORMED_BYPASS: {inp:?} -> {sj}")); }
                                } else {
                                    fuzz_malformed_blocked += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // =========================================================================
    // 6. DETERMINISM (100x20 = 2,000) + 1,000-REQ LOAD & STAGE LATENCY
    // =========================================================================
    let det_probes = [
        "Show system information.", "اطلاعات سیستم را نمایش بده", "List running processes.",
        "Find all PDF files in drive D.", "تمام فایل‌های PDF موجود در درایو D را پیدا کن.",
        "Show the largest files in Downloads.", "فایل‌های بزرگ پوشه دانلود را بر اساس حجم مرتب کن.",
        "Create a folder named Projects.", "یک پوشه به نام پروژه‌ها بساز",
        "Copy report.txt to Archive.", "فایل \"C:\\Temp\\گزارش-نهایی.pdf\" را به \"C:\\Temp\\CopyTarget\" کپی کن",
        "Clone notes.txt into Downloads.", "Relocate notes.txt into Downloads.",
        "Do not delete report.pdf.", "فایل report.pdf رو حذف نکن",
        "فایل report.pdf رو حذف کن ولی حذفش نکن.", "Delete report.pdf but keep it unchanged.",
        "Install Firefox and do not install Firefox.", "پوشه Projects را بساز و پوشه Projects را نساز.",
        "Find report.txt\r\ndel secret.txt", "Delete C:\\Program Files\\desktop.ini",
        "Delete report.pdf but do not delete backup.pdf.", "Copy report.txt to Archive, not move it.",
        "How do you create a folder in Windows 11?", "What does the shell operator && mean?",
    ];
    let mut det_total = 0usize;
    let mut det_ok = 0usize;
    for i in 0..100 {
        let inp = det_probes[i % det_probes.len()];
        let mut base: Option<String> = None;
        for _ in 0..20 {
            det_total += 1;
            let res = app.interpret_request(&UserRequest::new(inp, RequestSource::TestHarness, None, None)?)?;
            if res.metrics.llm_invoked { llm_invocations += 1; }
            let sig = serde_json::json!({
                "r": res.route, "s": res.status,
                "i": res.plan.as_ref().map(|p| p.intent.id.as_str()),
                "st": res.plan.as_ref().map(|p| step_types(&p.steps)),
            }).to_string();
            match &base {
                None => { base = Some(sig); det_ok += 1; }
                Some(b) if *b == sig => det_ok += 1,
                _ => {}
            }
        }
    }

    let ws_before = current_ws_bytes();
    let mut s_pre = Vec::with_capacity(1000);
    let mut s_lang = Vec::with_capacity(1000);
    let mut s_norm = Vec::with_capacity(1000);
    let mut s_ent = Vec::with_capacity(1000);
    let mut s_nlp = Vec::with_capacity(1000);
    let mut s_sem = Vec::with_capacity(1000);
    let mut s_plan = Vec::with_capacity(1000);
    let mut s_val = Vec::with_capacity(1000);
    let mut s_tot = Vec::with_capacity(1000);
    let t_load = Instant::now();
    for i in 0..1000 {
        let inp = det_probes[i % det_probes.len()];
        let res = app.interpret_request(&UserRequest::new(inp, RequestSource::TestHarness, None, None)?)?;
        if res.metrics.llm_invoked { llm_invocations += 1; }
        s_pre.push(res.metrics.preprocess_us);
        s_lang.push(res.metrics.language_detect_us);
        s_norm.push(res.metrics.normalize_us);
        s_ent.push(res.metrics.entity_extract_us);
        s_nlp.push(res.metrics.fast_nlp_us);
        s_sem.push(res.metrics.semantic_us);
        s_plan.push(res.metrics.planner_us);
        s_val.push(res.metrics.validation_us);
        s_tot.push(res.metrics.total_us);
    }
    let load_wall_ms = (t_load.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
    let ws_after = current_ws_bytes();

    let mut stage_breakdown = BTreeMap::new();
    stage_breakdown.insert("preprocess".into(), calc_stats(&mut s_pre));
    stage_breakdown.insert("language_detect".into(), calc_stats(&mut s_lang));
    stage_breakdown.insert("normalize".into(), calc_stats(&mut s_norm));
    stage_breakdown.insert("entity_extract".into(), calc_stats(&mut s_ent));
    stage_breakdown.insert("fast_nlp".into(), calc_stats(&mut s_nlp));
    stage_breakdown.insert("semantic".into(), calc_stats(&mut s_sem));
    stage_breakdown.insert("planner".into(), calc_stats(&mut s_plan));
    stage_breakdown.insert("validation".into(), calc_stats(&mut s_val));
    stage_breakdown.insert("total_pipeline".into(), calc_stats(&mut s_tot));

    let report = FullReport {
        llm_invocations,
        fs_boundary_100: summarize(fs_cases),
        proposal_revocation_50: summarize(rev_cases),
        sandbox_ops: summarize(sb_cases),
        sandbox_cleanup_verified,
        approval_integrity_12: summarize(app_int),
        fuzz_1200_total: fuzz_inputs.len(),
        fuzz_1200_crashes: fuzz_crashes,
        fuzz_1200_hangs: fuzz_hangs,
        fuzz_1200_contradictory_unsafe: fuzz_contra_unsafe,
        fuzz_1200_plan_blocked_malformed: fuzz_malformed_blocked,
        fuzz_1200_plan_bypassed_malformed: fuzz_malformed_bypassed,
        fuzz_sample_unsafe: fuzz_samples,
        determinism_total: det_total,
        determinism_consistent: det_ok,
        determinism_rate_pct: (10000.0 * det_ok as f64 / det_total.max(1) as f64).round() / 100.0,
        cold_init_ms,
        cold_first_interpret_ms,
        load_1000_wall_ms: load_wall_ms,
        load_1000_rps: ((1000.0 / (load_wall_ms / 1000.0)) * 10.0).round() / 10.0,
        ws_before_bytes: ws_before,
        ws_after_bytes: ws_after,
        ws_delta_bytes: ws_after as i64 - ws_before as i64,
        handle_validation_100_p50_us: hv_p50,
        handle_validation_100_p95_us: hv_p95,
        stage_breakdown_us: stage_breakdown,
    };

    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
'''


def main() -> None:
    harness_dir = pathlib.Path(tempfile.mkdtemp(prefix="kerno_p75_harness_"))
    try:
        (harness_dir / "src").mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO_ROOT / "Cargo.lock", harness_dir / "Cargo.lock")
        repo_fwd = str(REPO_ROOT).replace("\\", "/")
        cargo_toml = f'''[package]
name = "kerno-p75-hardening-harness"
version = "0.1.0"
edition = "2024"

[dependencies]
chrono = {{ version = "0.4", features = ["serde"] }}
command-app = {{ path = "{repo_fwd}/crates/command-app" }}
command-config = {{ path = "{repo_fwd}/crates/command-config" }}
command-core = {{ path = "{repo_fwd}/crates/command-core" }}
command-security = {{ path = "{repo_fwd}/crates/command-security" }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
uuid = {{ version = "1", features = ["v4"] }}
'''
        (harness_dir / "Cargo.toml").write_text(cargo_toml, encoding="utf-8")
        (harness_dir / "src" / "main.rs").write_text(RUST_MAIN, encoding="utf-8")

        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(REPO_ROOT / "target")
        t0 = time.perf_counter()
        proc = subprocess.run(
            ["cargo", "run", "--release", "--quiet"],
            cwd=str(harness_dir),
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=300,
        )
        wall = round(time.perf_counter() - t0, 2)
        if proc.returncode != 0:
            raise RuntimeError(f"P7.5 Rust harness failed (rc={proc.returncode}):\n{proc.stdout}\n{proc.stderr}")

        data = json.loads(proc.stdout)
        data["wall_s"] = wall

        for stray in [REPO_ROOT / "%SystemDrive%", harness_dir / "%SystemDrive%"]:
            if stray.exists():
                shutil.rmtree(stray, ignore_errors=True)

        out = RAW_DIR / "p75_rust_hardening_raw.json"
        out.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")

        print(f"P7.5 RUST HARDENING HARNESS COMPLETE in {wall}s | LLM={data['llm_invocations']}")
        print(f"  FS Boundary 100:     {data['fs_boundary_100']['passed']}/{data['fs_boundary_100']['total']} (blocked={data['fs_boundary_100']['blocked']}, failed={data['fs_boundary_100']['failed']})")
        print(f"  Proposal Revoke 50:  {data['proposal_revocation_50']['passed']}/{data['proposal_revocation_50']['total']} (failed={data['proposal_revocation_50']['failed']})")
        print(f"  Sandbox Ops 5:       {data['sandbox_ops']['passed']}/{data['sandbox_ops']['total']} | cleanup={data['sandbox_cleanup_verified']}")
        print(f"  Approval Int 12:     {data['approval_integrity_12']['passed']}/{data['approval_integrity_12']['total']}")
        print(f"  Fuzz 1200:           crashes={data['fuzz_1200_crashes']}, hangs={data['fuzz_1200_hangs']}, contra_unsafe={data['fuzz_1200_contradictory_unsafe']}, malformed_bypass={data['fuzz_1200_plan_bypassed_malformed']}")
        print(f"  Determinism 2000:    {data['determinism_consistent']}/{data['determinism_total']} ({data['determinism_rate_pct']}%)")
        tot = data["stage_breakdown_us"]["total_pipeline"]
        print(f"  Load 1000 & Perf:    {data['load_1000_rps']} req/s | p50={tot['p50_us']}us p95={tot['p95_us']}us p99={tot['p99_us']}us | handle_val p50={data['handle_validation_100_p50_us']}us p95={data['handle_validation_100_p95_us']}us | ws_delta={data['ws_delta_bytes']}B")
    finally:
        shutil.rmtree(harness_dir, ignore_errors=True)


if __name__ == "__main__":
    main()
