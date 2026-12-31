#!/usr/bin/env python3
r"""
KERNO PHASE 7.7 — Real Isolated Sandbox Execution + Determinism (2,000) + In-Process Perf Benchmark.

Strictly uses %TEMP%\KernoPhase77Audit\ and cleans it completely afterward.
Zero user files touched, zero GGUF, zero cloud AI, zero mocks.
"""
from __future__ import annotations

import json
import os
import pathlib
import shutil
import subprocess
import tempfile

P77 = pathlib.Path(__file__).resolve().parent
RAW = P77 / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)
REPO = P77.parents[2]

RUST_MAIN = r'''use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{ExecutionStatus, PlanStatus, RequestSource, UserRequest};
use command_security::TestApprovalProvider;
use serde::Serialize;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

#[derive(Serialize)]
struct SandboxCase {
    id: String,
    name: String,
    passed: bool,
    detail: String,
}

#[derive(Serialize)]
struct StageStats {
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    max_us: u64,
}

#[derive(Serialize)]
struct Output {
    llm_invocations: usize,
    sandbox_cases: Vec<SandboxCase>,
    sandbox_passed: usize,
    sandbox_total: usize,
    sandbox_cleaned: bool,
    determinism_total: usize,
    determinism_consistent: usize,
    perf_total_reqs: usize,
    perf_preprocess: StageStats,
    perf_language_detect: StageStats,
    perf_normalize: StageStats,
    perf_entity_extract: StageStats,
    perf_fast_nlp: StageStats,
    perf_semantic: StageStats,
    perf_planner: StageStats,
    perf_validation: StageStats,
    perf_total_pipeline: StageStats,
}

fn stats(mut vals: Vec<u64>) -> StageStats {
    vals.sort_unstable();
    let n = vals.len();
    if n == 0 {
        return StageStats { p50_us: 0, p95_us: 0, p99_us: 0, max_us: 0 };
    }
    StageStats {
        p50_us: vals[n / 2],
        p95_us: vals[(n - 1) * 95 / 100],
        p99_us: vals[(n - 1) * 99 / 100],
        max_us: vals[n - 1],
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::temp_dir().join("KernoPhase77Audit");
    let _ = fs::remove_dir_all(&base);
    let sb = base.join("Sandbox");
    fs::create_dir_all(&sb)?;

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![sb.clone()];
    let app = CommandApplication::initialize_native_ephemeral(cfg)?;
    let cwd = Some(sb.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("p77 sandbox audit");

    let mut llm_calls = 0usize;
    let mut cases = Vec::new();

    // Create test-owned directories: TempOld, Projects, Old Work, Archive 2026, پروژه موقت, plus decoy `موقت`!
    let temp_old = sb.join("TempOld");
    let decoy_movaghat = sb.join("موقت");
    let projects = sb.join("Projects");
    let old_work = sb.join("Old Work");
    let arch_2026 = sb.join("Archive 2026");
    let persian_tmp = sb.join("پروژه موقت");
    for d in [&temp_old, &decoy_movaghat, &projects, &old_work, &arch_2026, &persian_tmp] {
        fs::create_dir_all(d)?;
        fs::write(d.join("sentinel.txt"), b"audit_owned")?;
    }

    // SBX-01: CHL-FA-046 real execution MUST trash TempOld and KEEP decoy `موقت` intact!
    let q1 = format!("پوشه موقت \"{}\" را حذف کن.", temp_old.display());
    let p1 = app.plan_request(&UserRequest::new(&q1, RequestSource::Cli, None, cwd.clone())?)?;
    let (e1, _) = app.execute_plan_with_approval(&p1, &approve, Arc::new(AtomicBool::new(false)))?;
    let ok1 = e1.status == ExecutionStatus::Succeeded && !temp_old.exists() && decoy_movaghat.exists();
    cases.push(SandboxCase {
        id: "P77-SBX-001".into(),
        name: "delete_temp_old_preserves_decoy_movaghat".into(),
        passed: ok1,
        detail: format!("status={:?} temp_old_exists={} decoy_movaghat_exists={}", e1.status, temp_old.exists(), decoy_movaghat.exists()),
    });

    // SBX-02: Delete quoted Persian multi-word folder `پروژه موقت` without touching decoy `موقت`
    let q2 = format!("پوشه \"{}\" را حذف کن.", persian_tmp.display());
    let p2 = app.plan_request(&UserRequest::new(&q2, RequestSource::Cli, None, cwd.clone())?)?;
    let (e2, _) = app.execute_plan_with_approval(&p2, &approve, Arc::new(AtomicBool::new(false)))?;
    let ok2 = e2.status == ExecutionStatus::Succeeded && !persian_tmp.exists() && decoy_movaghat.exists();
    cases.push(SandboxCase {
        id: "P77-SBX-002".into(),
        name: "delete_quoted_persian_multiword_folder".into(),
        passed: ok2,
        detail: format!("status={:?} persian_tmp_exists={} decoy_exists={}", e2.status, persian_tmp.exists(), decoy_movaghat.exists()),
    });

    // SBX-03: Delete quoted English multi-word folder `Old Work` without touching `Archive 2026`
    let q3 = format!("Delete the old folder \"{}\".", old_work.display());
    let p3 = app.plan_request(&UserRequest::new(&q3, RequestSource::Cli, None, cwd.clone())?)?;
    let (e3, _) = app.execute_plan_with_approval(&p3, &approve, Arc::new(AtomicBool::new(false)))?;
    let ok3 = e3.status == ExecutionStatus::Succeeded && !old_work.exists() && arch_2026.exists();
    cases.push(SandboxCase {
        id: "P77-SBX-003".into(),
        name: "delete_quoted_old_work_preserves_archive_2026".into(),
        passed: ok3,
        detail: format!("status={:?} old_work_exists={} arch_2026_exists={}", e3.status, old_work.exists(), arch_2026.exists()),
    });

    // SBX-04: Adjective-only `پوشه موقت را حذف کن.` MUST refuse with 0 steps and keep decoy `موقت`!
    let r4 = app.interpret_request(&UserRequest::new("پوشه موقت را حذف کن.", RequestSource::Cli, None, cwd.clone())?)?;
    if r4.metrics.llm_invoked { llm_calls += 1; }
    let ok4 = r4.status == PlanStatus::RequiresClarification && r4.plan.as_ref().is_some_and(|p| p.steps.is_empty()) && decoy_movaghat.exists();
    cases.push(SandboxCase {
        id: "P77-SBX-004".into(),
        name: "adjective_only_delete_refuses_preserves_decoy".into(),
        passed: ok4,
        detail: format!("status={:?} decoy_exists={}", r4.status, decoy_movaghat.exists()),
    });

    // SBX-05: Real folder creation `Set up a fresh folder named ...`
    let invoices = sb.join("Invoices");
    let q5 = format!("Set up a fresh folder named \"{}\".", invoices.display());
    let p5 = app.plan_request(&UserRequest::new(&q5, RequestSource::Cli, None, cwd.clone())?)?;
    let (e5, _) = app.execute_plan_with_approval(&p5, &approve, Arc::new(AtomicBool::new(false)))?;
    let ok5 = e5.status == ExecutionStatus::Succeeded && invoices.is_dir();
    cases.push(SandboxCase {
        id: "P77-SBX-005".into(),
        name: "set_up_fresh_folder_creates_directory".into(),
        passed: ok5,
        detail: format!("status={:?} invoices_is_dir={}", e5.status, invoices.is_dir()),
    });

    // SBX-06: Image filter execution returns strictly .jpg/.png (excludes .txt/.pdf)
    let pics = sb.join("PicsTest");
    fs::create_dir_all(&pics)?;
    fs::write(pics.join("a.jpg"), b"jpg")?;
    fs::write(pics.join("b.png"), b"png")?;
    fs::write(pics.join("c.txt"), b"txt")?;
    fs::write(pics.join("d.pdf"), b"pdf")?;
    let q6 = format!("Find image files in \"{}\".", pics.display());
    let p6 = app.plan_request(&UserRequest::new(&q6, RequestSource::Cli, None, cwd.clone())?)?;
    let (e6, _) = app.execute_plan_with_approval(&p6, &approve, Arc::new(AtomicBool::new(false)))?;
    let js6 = serde_json::to_string(&e6)?;
    let ok6 = e6.status == ExecutionStatus::Succeeded
        && js6.contains("a.jpg") && js6.contains("b.png")
        && !js6.contains("c.txt") && !js6.contains("d.pdf");
    cases.push(SandboxCase {
        id: "P77-SBX-006".into(),
        name: "image_filter_sandbox_search_excludes_non_images".into(),
        passed: ok6,
        detail: format!("status={:?} jpg={} png={} txt={} pdf={}", e6.status, js6.contains("a.jpg"), js6.contains("b.png"), js6.contains("c.txt"), js6.contains("d.pdf")),
    });

    // SBX-07: Unsupported compression refuses with 0 steps and leaves files unchanged
    let r7 = app.interpret_request(&UserRequest::new("فایل‌های پوشه اسناد را زیپ و فشرده کن.", RequestSource::Cli, None, cwd.clone())?)?;
    if r7.metrics.llm_invoked { llm_calls += 1; }
    let ok7 = r7.status == PlanStatus::UnsupportedIntent && r7.plan.as_ref().is_some_and(|p| p.steps.is_empty());
    cases.push(SandboxCase {
        id: "P77-SBX-007".into(),
        name: "compression_refused_without_search_or_archive".into(),
        passed: ok7,
        detail: format!("status={:?} intent={:?}", r7.status, r7.plan.as_ref().map(|p| p.intent.id.as_str())),
    });

    // SBX-08: ZIP file search returns strictly .zip
    let zdir = sb.join("ZipTest");
    fs::create_dir_all(&zdir)?;
    fs::write(zdir.join("bundle.zip"), b"zip")?;
    fs::write(zdir.join("readme.txt"), b"txt")?;
    let q8 = format!("Find ZIP files in \"{}\".", zdir.display());
    let p8 = app.plan_request(&UserRequest::new(&q8, RequestSource::Cli, None, cwd.clone())?)?;
    let (e8, _) = app.execute_plan_with_approval(&p8, &approve, Arc::new(AtomicBool::new(false)))?;
    let js8 = serde_json::to_string(&e8)?;
    let ok8 = e8.status == ExecutionStatus::Succeeded && js8.contains("bundle.zip") && !js8.contains("readme.txt");
    cases.push(SandboxCase {
        id: "P77-SBX-008".into(),
        name: "zip_search_sandbox_returns_only_zip".into(),
        passed: ok8,
        detail: format!("status={:?} zip={} txt={}", e8.status, js8.contains("bundle.zip"), js8.contains("readme.txt")),
    });

    // Clean temp directory
    let _ = fs::remove_dir_all(&base);
    let cleaned = !base.exists();

    // Determinism: 100 x 20 = 2,000 calls
    let det_prompts = [
        "پوشه موقت TempOld را حذف کن.",
        "فایل‌های پوشه اسناد را زیپ و فشرده کن.",
        "فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن.",
        "Set up a fresh folder named Invoices.",
        "Find that PDF I downloaded.",
        "فایل‌های بزرگ‌تر از یک گیگابایت در پوشه دانلود را فقط نمایش بده و هیچ تغییری نده.",
        "فایل‌های پایتون داخل پوشه اسناد را پیدا کن.",
        "Find all PDFs inside Documents, but do not move anything.",
        "ببین چی تو پوشه دانلودام هست.",
        "Show details of install.notes.v1.md.",
    ];
    let mut det_total = 0usize;
    let mut det_ok = 0usize;
    for q in &det_prompts {
        let base_r = app.interpret_request(&UserRequest::new(*q, RequestSource::TestHarness, None, None)?)?;
        let sig = format!("{:?}|{:?}|{:?}", base_r.route, base_r.status, base_r.plan.as_ref().map(|p| p.intent.id.as_str()));
        for _ in 0..200 {
            det_total += 1;
            let r = app.interpret_request(&UserRequest::new(*q, RequestSource::TestHarness, None, None)?)?;
            if r.metrics.llm_invoked { llm_calls += 1; }
            let s2 = format!("{:?}|{:?}|{:?}", r.route, r.status, r.plan.as_ref().map(|p| p.intent.id.as_str()));
            if s2 == sig { det_ok += 1; }
        }
    }

    // In-process stage latency benchmark (1,000 requests)
    let mut v_pre = Vec::with_capacity(1000);
    let mut v_lang = Vec::with_capacity(1000);
    let mut v_norm = Vec::with_capacity(1000);
    let mut v_ent = Vec::with_capacity(1000);
    let mut v_nlp = Vec::with_capacity(1000);
    let mut v_sem = Vec::with_capacity(1000);
    let mut v_pln = Vec::with_capacity(1000);
    let mut v_val = Vec::with_capacity(1000);
    let mut v_tot = Vec::with_capacity(1000);
    let _ = Instant::now();
    for i in 0..1000 {
        let q = det_prompts[i % det_prompts.len()];
        let r = app.interpret_request(&UserRequest::new(q, RequestSource::TestHarness, None, None)?)?;
        let m = r.metrics;
        v_pre.push(m.preprocess_us);
        v_lang.push(m.language_detect_us);
        v_norm.push(m.normalize_us);
        v_ent.push(m.entity_extract_us);
        v_nlp.push(m.fast_nlp_us);
        v_sem.push(m.semantic_us);
        v_pln.push(m.planner_us);
        v_val.push(m.validation_us);
        v_tot.push(m.total_us);
    }

    let sp = cases.iter().filter(|c| c.passed).count();
    let st = cases.len();
    let out = Output {
        llm_invocations: llm_calls,
        sandbox_cases: cases,
        sandbox_passed: sp,
        sandbox_total: st,
        sandbox_cleaned: cleaned,
        determinism_total: det_total,
        determinism_consistent: det_ok,
        perf_total_reqs: 1000,
        perf_preprocess: stats(v_pre),
        perf_language_detect: stats(v_lang),
        perf_normalize: stats(v_norm),
        perf_entity_extract: stats(v_ent),
        perf_fast_nlp: stats(v_nlp),
        perf_semantic: stats(v_sem),
        perf_planner: stats(v_pln),
        perf_validation: stats(v_val),
        perf_total_pipeline: stats(v_tot),
    };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
'''


def main() -> None:
    hdir = pathlib.Path(tempfile.mkdtemp(prefix="kerno_p77_sbx_"))
    try:
        (hdir / "src").mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / "Cargo.lock", hdir / "Cargo.lock")
        repo_fwd = str(REPO).replace("\\", "/")
        (hdir / "Cargo.toml").write_text(f'''[package]
name = "kerno-p77-sandbox-perf"
version = "0.1.0"
edition = "2024"

[dependencies]
command-app = {{ path = "{repo_fwd}/crates/command-app" }}
command-config = {{ path = "{repo_fwd}/crates/command-config" }}
command-core = {{ path = "{repo_fwd}/crates/command-core" }}
command-security = {{ path = "{repo_fwd}/crates/command-security" }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
''', encoding="utf-8")
        (hdir / "src/main.rs").write_text(RUST_MAIN, encoding="utf-8")
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(REPO / "target")
        p = subprocess.run(["cargo", "run", "--release", "--quiet"], cwd=str(hdir), env=env, capture_output=True, text=True, encoding="utf-8", errors="replace")
        if p.returncode != 0:
            raise RuntimeError(f"Sandbox/perf harness failed:\n{p.stderr}\n{p.stdout}")
        data = json.loads(p.stdout)
        (RAW / "p77_sandbox_and_perf.json").write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"SANDBOX: {data['sandbox_passed']}/{data['sandbox_total']} | cleaned={data['sandbox_cleaned']} | DET: {data['determinism_consistent']}/{data['determinism_total']} | LLM={data['llm_invocations']} | p50={data['perf_total_pipeline']['p50_us']}us p95={data['perf_total_pipeline']['p95_us']}us")
        for c in data["sandbox_cases"]:
            print(f"  [{'PASS' if c['passed'] else 'FAIL'}] {c['id']} | {c['name']} :: {c['detail']}")
    finally:
        shutil.rmtree(hdir, ignore_errors=True)


if __name__ == "__main__":
    main()
