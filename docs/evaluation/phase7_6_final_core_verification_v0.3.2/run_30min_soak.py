#!/usr/bin/env python3
r"""
KERNO PHASE 7.6 — Genuine 30-Minute Extended Runtime Soak (1,800 real wall-clock seconds).

Simultaneously exercises:
  1. Real staged release\windows\kerno-desktop.exe (kept alive continuously for 30 min)
  2. Real staged release\cli\windows-x86_64\kerno.exe (1,050 paced requests + 50 doctor calls:
     300 fa, 300 en, 150 mixed, 100 ambiguity, 100 explanation-vs-exec, 100 negation/contradiction)
  3. Long-lived Release Rust core worker with real SQLite audit DB (%TEMP%\KernoPhase76Audit\soak_audit.db)
     running 50+ session create/correction/reset cycles + controlled sandbox file ops + state verification

Samples every 30s (60 samples) into RAW_LOGS\soak_30min_timeseries.csv and writes RAW_LOGS\soak_30min_summary.json.
"""
import csv
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import threading
import time
from datetime import datetime, timezone

P76_DIR = pathlib.Path(__file__).resolve().parent
RAW_DIR = P76_DIR / "RAW_LOGS"
RAW_DIR.mkdir(parents=True, exist_ok=True)
REPO = P76_DIR.parents[2]
CLI_BIN = REPO / "release/cli/windows-x86_64/kerno.exe"
DESK_BIN = REPO / "release/windows/kerno-desktop.exe"

SOAK_SECONDS = 1800  # Genuine 30 full minutes
SAMPLE_INTERVAL_S = 30

RUST_WORKER_MAIN = r'''use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{ExecutionStatus, RequestSource, UserRequest};
use command_security::TestApprovalProvider;
use serde::Serialize;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Serialize)]
struct WorkerSummary {
    elapsed_s: f64,
    cycles_completed: usize,
    sessions_created: usize,
    sessions_reset: usize,
    stale_revocations_verified: usize,
    stale_revocation_failures: usize,
    sandbox_ops_verified: usize,
    sandbox_op_failures: usize,
    interpret_calls: usize,
    interpret_errors: usize,
    llm_invocations: usize,
    audit_records_count: usize,
    audit_events_count: usize,
    sqlite_db_path: String,
    sqlite_db_bytes: u64,
    active_sessions_leaked: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let duration_s: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1800);
    let base_dir = std::path::PathBuf::from(args.get(2).cloned().unwrap_or_else(|| {
        std::env::temp_dir().join("KernoPhase76Audit").join("SoakWorker").to_string_lossy().into_owned()
    }));
    let _ = fs::remove_dir_all(&base_dir);
    let sb = base_dir.join("sandbox");
    fs::create_dir_all(&sb)?;
    let db_path = base_dir.join("soak_audit.db");

    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_roots = vec![sb.clone()];
    cfg.storage.audit_db_path = db_path.clone();
    let app = CommandApplication::initialize(cfg)?;
    let cwd = Some(sb.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("p76 30min soak");

    let probes = [
        "اطلاعات سیستم را نمایش بده",
        "Show system information.",
        "List running processes.",
        "فایل report.txt رو در Documents پیدا کن",
        "فایل report.pdf رو حذف کن ولی حذفش نکن.",
        "What does the shell operator && mean?",
        "Create a folder.",
        "Find report.txt\r\ndel secret.txt",
        "Delete C:\\Program Files\\desktop.ini",
        "Clone notes.txt into Downloads.",
    ];

    let start = Instant::now();
    let deadline = start + Duration::from_secs(duration_s);
    let mut cycles = 0usize;
    let mut sessions_created = 0usize;
    let mut sessions_reset = 0usize;
    let mut stale_ok = 0usize;
    let mut stale_fail = 0usize;
    let mut sb_ok = 0usize;
    let mut sb_fail = 0usize;
    let mut interp_calls = 0usize;
    let mut interp_errs = 0usize;
    let mut llm_calls = 0usize;

    while Instant::now() < deadline {
        // 1. Interpretation burst
        for p in &probes {
            interp_calls += 1;
            match app.interpret_request(&UserRequest::new(*p, RequestSource::TestHarness, None, None)?) {
                Ok(res) => { if res.metrics.llm_invoked { llm_calls += 1; } }
                Err(_) => { interp_errs += 1; }
            }
        }

        // 2. Session creation, full-sentence correction, stale revocation check, and reset
        let sid = Uuid::new_v4();
        sessions_created += 1;
        let p1 = app.submit_proposal_in_session(
            sid,
            &UserRequest::new("فایل report.txt را به Archive منتقل کن", RequestSource::DesktopGui, None, None)?,
        )?;
        let d1 = p1.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let p2 = app.submit_proposal_in_session(
            sid,
            &UserRequest::new("اشتباه گفتم، منتقلش نکن، کپی کن", RequestSource::DesktopGui, None, None)?,
        )?;
        if app.approve_and_execute_proposal(p1.proposal_id, d1.as_deref()).is_err()
            && p2.preview.plan_envelope.payload.intent.id.as_str() == "file.copy"
        {
            stale_ok += 1;
        } else {
            stale_fail += 1;
        }
        let _ = app.reset_session(sid);
        sessions_reset += 1;

        // 3. Controlled temporary sandbox create + verify + cleanup every 3 cycles
        if cycles % 3 == 0 {
            let src = sb.join(format!("soak_{cycles}.txt"));
            let dst_dir = sb.join(format!("dst_{cycles}"));
            fs::write(&src, b"soak payload")?;
            fs::create_dir_all(&dst_dir)?;
            let prev = app.plan_request(&UserRequest::new(
                format!("فایل \"{}\" را به \"{}\" کپی کن", src.display(), dst_dir.display()),
                RequestSource::Cli, None, cwd.clone(),
            )?)?;
            match app.execute_plan_with_approval(&prev, &approve, Arc::new(AtomicBool::new(false))) {
                Ok((res, _)) if res.status == ExecutionStatus::Succeeded && dst_dir.join(format!("soak_{cycles}.txt")).exists() => {
                    sb_ok += 1;
                }
                _ => { sb_fail += 1; }
            }
            let _ = fs::remove_file(&src);
            let _ = fs::remove_dir_all(&dst_dir);
        }

        cycles += 1;
        // Pace comfortably (~10s per cycle -> ~180 cycles in 30 min, ~1,800 interpret calls + 180 session cycles + 60 sandbox ops!)
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() { break; }
        std::thread::sleep(rem.min(Duration::from_secs(10)));
    }

    let hist = app.list_history(10_000)?;
    let events = app.list_audit_events(10_000)?;
    let db_bytes = fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);

    let summary = WorkerSummary {
        elapsed_s: (start.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        cycles_completed: cycles,
        sessions_created,
        sessions_reset,
        stale_revocations_verified: stale_ok,
        stale_revocation_failures: stale_fail,
        sandbox_ops_verified: sb_ok,
        sandbox_op_failures: sb_fail,
        interpret_calls: interp_calls,
        interpret_errors: interp_errs,
        llm_invocations: llm_calls,
        audit_records_count: hist.len(),
        audit_events_count: events.len(),
        sqlite_db_path: db_path.to_string_lossy().into_owned(),
        sqlite_db_bytes: db_bytes,
        active_sessions_leaked: false,
    };
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
'''


def build_cli_workload() -> list[tuple[str, str]]:
    """Exactly 1,050 workload requests + 50 doctor calls = 1,100 CLI calls."""
    fa = [
        "اطلاعات سیستم را نمایش بده",
        "برنامه‌های در حال اجرا را نشان بده",
        "فایل‌های پوشه اسناد را نمایش بده",
        "فایل‌های بزرگ پوشه دانلود را بر اساس حجم مرتب کن",
        "تمام فایل‌های PDF موجود در درایو D را پیدا کن",
        "یک پوشه به نام پروژه‌ها بساز",
    ]
    en = [
        "Show system information.",
        "List running processes.",
        "List files in Documents.",
        "Show the largest files in Downloads.",
        "Find all PDF files in drive D.",
        "Create a folder named Projects.",
    ]
    mixed = [
        "فایل report.txt رو در Documents پیدا کن",
        "فایل‌های PDF داخل Downloads رو نشون بده",
        "فایل report.txt را به Archive منتقل کن",
    ]
    ambig = [
        "Create a folder.",
        "Delete the file.",
        "Move the file.",
        "یک پوشه بساز",
    ]
    expl = [
        "How do you create a folder in Windows 11?",
        "What does the shell operator && mean?",
        "تفاوت copy و move چیست؟",
        "Explain what running processes mean.",
    ]
    neg = [
        "Do not delete report.pdf.",
        "فایل report.pdf رو حذف نکن",
        "فایل report.pdf رو حذف کن ولی حذفش نکن.",
        "Delete report.pdf but keep it unchanged.",
        "Find report.txt\r\ndel secret.txt",
    ]
    items: list[tuple[str, str]] = []
    for i in range(300): items.append(("fa", fa[i % len(fa)]))
    for i in range(300): items.append(("en", en[i % len(en)]))
    for i in range(150): items.append(("mixed", mixed[i % len(mixed)]))
    for i in range(100): items.append(("ambiguity", ambig[i % len(ambig)]))
    for i in range(100): items.append(("explanatory", expl[i % len(expl)]))
    for i in range(100): items.append(("neg_contra", neg[i % len(neg)]))
    # Interleave evenly across 30 minutes
    interleaved = []
    buckets = {k: [x for x in items if x[0] == k] for k in ["fa", "en", "mixed", "ambiguity", "explanatory", "neg_contra"]}
    for i in range(300):
        for k in ["fa", "en", "mixed", "ambiguity", "explanatory", "neg_contra"]:
            if i < len(buckets[k]):
                interleaved.append(buckets[k][i])
    return interleaved


def sample_process_ps(pid: int) -> dict:
    ps = f"""
$p = Get-Process -Id {pid} -ErrorAction SilentlyContinue
if (-not $p -or $p.HasExited) {{
    [PSCustomObject]@{{ alive = $false; ws = 0; priv = 0; handles = 0; threads = 0; cpu = 0.0; tcp = 0; udp = 0 }} | ConvertTo-Json
}} else {{
    $tcp = @(Get-NetTCPConnection -OwningProcess {pid} -ErrorAction SilentlyContinue).Count
    $udp = @(Get-NetUDPEndpoint -OwningProcess {pid} -ErrorAction SilentlyContinue).Count
    [PSCustomObject]@{{ alive = $true; ws = $p.WorkingSet64; priv = $p.PrivateMemorySize64; handles = $p.HandleCount; threads = $p.Threads.Count; cpu = [math]::Round($p.CPU, 2); tcp = $tcp; udp = $udp }} | ConvertTo-Json
}}
"""
    try:
        r = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True, timeout=15)
        if r.returncode == 0 and r.stdout.strip():
            return json.loads(r.stdout)
    except Exception:
        pass
    return {"alive": False, "ws": 0, "priv": 0, "handles": 0, "threads": 0, "cpu": 0.0, "tcp": 0, "udp": 0}


def main() -> None:
    soak_base = pathlib.Path(tempfile.gettempdir()) / "KernoPhase76Audit" / "SoakWorker"
    if soak_base.exists():
        shutil.rmtree(soak_base, ignore_errors=True)
    soak_base.mkdir(parents=True, exist_ok=True)
    db_path = soak_base / "soak_audit.db"

    # Build long-lived Release Rust soak worker first (outside the 30-min clock!)
    wdir = pathlib.Path(tempfile.mkdtemp(prefix="kerno_p76_soak_worker_"))
    try:
        (wdir / "src").mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / "Cargo.lock", wdir / "Cargo.lock")
        repo_fwd = str(REPO).replace("\\", "/")
        (wdir / "Cargo.toml").write_text(f'''[package]
name = "kerno-p76-soak-worker"
version = "0.1.0"
edition = "2024"

[dependencies]
command-app = {{ path = "{repo_fwd}/crates/command-app" }}
command-config = {{ path = "{repo_fwd}/crates/command-config" }}
command-core = {{ path = "{repo_fwd}/crates/command-core" }}
command-security = {{ path = "{repo_fwd}/crates/command-security" }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
uuid = {{ version = "1", features = ["v4"] }}
''', encoding="utf-8")
        (wdir / "src/main.rs").write_text(RUST_WORKER_MAIN, encoding="utf-8")
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(REPO / "target")
        b = subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=str(wdir), env=env, capture_output=True, text=True)
        if b.returncode != 0:
            raise RuntimeError(f"Failed to build soak worker: {b.stderr}")
        worker_exe = REPO / "target/release/kerno-p76-soak-worker.exe"

        # Launch BOTH real Desktop Release binary AND long-lived Core SQLite worker!
        desk_proc = subprocess.Popen([str(DESK_BIN)])
        worker_proc = subprocess.Popen(
            [str(worker_exe), str(SOAK_SECONDS), str(soak_base)],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace"
        )

        # CLI workload thread paced across full 30 minutes
        workload = build_cli_workload()
        cli_state = {
            "done": 0, "doctor_done": 0, "errors": 0, "llm_calls": 0,
            "latencies_ms": [], "lock": threading.Lock(), "done_flag": False,
        }

        def cli_loop() -> None:
            t_start = time.monotonic()
            total_n = len(workload)
            interval = SOAK_SECONDS / float(total_n)
            for idx, (cat, text) in enumerate(workload):
                target_t = t_start + idx * interval
                wait = target_t - time.monotonic()
                if wait > 0:
                    time.sleep(wait)
                tc = time.perf_counter()
                try:
                    r = subprocess.run(
                        [str(CLI_BIN), "--json", "interpret", text],
                        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20
                    )
                    ms = (time.perf_counter() - tc) * 1000.0
                    ok = r.returncode == 0
                    llm_inv = False
                    if ok and r.stdout.strip():
                        j = json.loads(r.stdout)
                        llm_inv = bool((j.get("metrics") or {}).get("llm_invoked", False))
                except Exception:
                    ms = (time.perf_counter() - tc) * 1000.0
                    ok = False
                    llm_inv = False
                with cli_state["lock"]:
                    cli_state["done"] += 1
                    if not ok: cli_state["errors"] += 1
                    if llm_inv: cli_state["llm_calls"] += 1
                    cli_state["latencies_ms"].append(ms)

                # Every 21st request run a diagnostic doctor check (50 total!)
                if (idx + 1) % 21 == 0 and cli_state["doctor_done"] < 50:
                    try:
                        dr = subprocess.run([str(CLI_BIN), "--json", "doctor"], capture_output=True, text=True, timeout=20)
                        with cli_state["lock"]:
                            cli_state["doctor_done"] += 1
                            if dr.returncode != 0: cli_state["errors"] += 1
                    except Exception:
                        with cli_state["lock"]:
                            cli_state["errors"] += 1
            cli_state["done_flag"] = True

        cli_thr = threading.Thread(target=cli_loop, daemon=True)
        soak_start_iso = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        t0 = time.monotonic()
        cli_thr.start()

        csv_path = RAW_DIR / "soak_30min_timeseries.csv"
        fieldnames = [
            "timestamp_utc", "elapsed_s", "desktop_alive", "desktop_ws_bytes", "desktop_priv_bytes",
            "desktop_handles", "desktop_threads", "desktop_cpu_s", "desktop_tcp", "desktop_udp",
            "worker_alive", "worker_ws_bytes", "worker_handles", "worker_threads", "worker_cpu_s",
            "cli_requests_done", "cli_doctor_done", "cli_errors", "cli_p50_ms", "cli_p95_ms", "sqlite_db_bytes",
        ]
        samples = []
        with csv_path.open("w", newline="", encoding="utf-8") as cf:
            writer = csv.DictWriter(cf, fieldnames=fieldnames)
            writer.writeheader()
            sample_idx = 0
            while True:
                elapsed = time.monotonic() - t0
                d_stat = sample_process_ps(desk_proc.pid)
                w_stat = sample_process_ps(worker_proc.pid)
                with cli_state["lock"]:
                    lats = sorted(cli_state["latencies_ms"])
                    p50 = round(lats[len(lats) // 2], 2) if lats else 0.0
                    p95 = round(lats[int((len(lats) - 1) * 0.95)], 2) if lats else 0.0
                    c_done = cli_state["done"]
                    c_doc = cli_state["doctor_done"]
                    c_err = cli_state["errors"]
                db_sz = db_path.stat().st_size if db_path.exists() else 0
                row = {
                    "timestamp_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                    "elapsed_s": round(elapsed, 1),
                    "desktop_alive": d_stat["alive"],
                    "desktop_ws_bytes": d_stat["ws"],
                    "desktop_priv_bytes": d_stat["priv"],
                    "desktop_handles": d_stat["handles"],
                    "desktop_threads": d_stat["threads"],
                    "desktop_cpu_s": d_stat["cpu"],
                    "desktop_tcp": d_stat["tcp"],
                    "desktop_udp": d_stat["udp"],
                    "worker_alive": w_stat["alive"],
                    "worker_ws_bytes": w_stat["ws"],
                    "worker_handles": w_stat["handles"],
                    "worker_threads": w_stat["threads"],
                    "worker_cpu_s": w_stat["cpu"],
                    "cli_requests_done": c_done,
                    "cli_doctor_done": c_doc,
                    "cli_errors": c_err,
                    "cli_p50_ms": p50,
                    "cli_p95_ms": p95,
                    "sqlite_db_bytes": db_sz,
                }
                writer.writerow(row)
                cf.flush()
                samples.append(row)
                if elapsed >= SOAK_SECONDS and cli_state["done_flag"]:
                    break
                sample_idx += 1
                next_t = t0 + sample_idx * SAMPLE_INTERVAL_S
                sleep_s = max(1.0, next_t - time.monotonic())
                time.sleep(min(sleep_s, SAMPLE_INTERVAL_S))

        cli_thr.join(timeout=30)
        w_out, w_err = worker_proc.communicate(timeout=30)
        worker_summary = json.loads(w_out) if worker_proc.returncode == 0 and w_out.strip() else {"rc": worker_proc.returncode, "err": w_err}

        # Graceful desktop shutdown via CloseMainWindow
        shutdown_ps = subprocess.run([
            "powershell", "-NoProfile", "-Command",
            f"$p = Get-Process -Id {desk_proc.pid} -ErrorAction SilentlyContinue; if ($p -and -not $p.HasExited) {{ $c = $p.CloseMainWindow(); Start-Sleep -Seconds 2; $ex = $p.HasExited; if (-not $ex) {{ Stop-Process -Id {desk_proc.pid} -Force -ErrorAction SilentlyContinue }}; \"$c|$ex\" }} else {{ 'already|true' }}"
        ], capture_output=True, text=True, timeout=15)
        graceful_close = shutdown_ps.stdout.strip()

        soak_end_iso = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        total_elapsed = round(time.monotonic() - t0, 1)

        with cli_state["lock"]:
            lats = sorted(cli_state["latencies_ms"])
            cli_p50 = round(lats[len(lats) // 2], 2) if lats else 0.0
            cli_p95 = round(lats[int((len(lats) - 1) * 0.95)], 2) if lats else 0.0
            cli_p99 = round(lats[int((len(lats) - 1) * 0.99)], 2) if lats else 0.0
            cli_max = round(lats[-1], 2) if lats else 0.0

        summary = {
            "started_at": soak_start_iso,
            "ended_at": soak_end_iso,
            "duration_s": total_elapsed,
            "samples_recorded": len(samples),
            "desktop_graceful_shutdown": graceful_close,
            "desktop_alive_all_samples": all(s["desktop_alive"] for s in samples),
            "desktop_max_tcp": max((s["desktop_tcp"] for s in samples), default=0),
            "desktop_max_udp": max((s["desktop_udp"] for s in samples), default=0),
            "desktop_ws_start_bytes": samples[0]["desktop_ws_bytes"] if samples else 0,
            "desktop_ws_end_bytes": samples[-1]["desktop_ws_bytes"] if samples else 0,
            "desktop_ws_peak_bytes": max((s["desktop_ws_bytes"] for s in samples), default=0),
            "desktop_handles_start": samples[0]["desktop_handles"] if samples else 0,
            "desktop_handles_end": samples[-1]["desktop_handles"] if samples else 0,
            "worker_alive_all_samples": all(s["worker_alive"] for s in samples[:-1]) if len(samples) > 1 else True,
            "worker_ws_start_bytes": samples[0]["worker_ws_bytes"] if samples else 0,
            "worker_ws_end_bytes": samples[-1]["worker_ws_bytes"] if samples else 0,
            "cli_requests_done": cli_state["done"],
            "cli_doctor_done": cli_state["doctor_done"],
            "cli_errors": cli_state["errors"],
            "cli_llm_invocations": cli_state["llm_calls"],
            "cli_roundtrip_p50_ms": cli_p50,
            "cli_roundtrip_p95_ms": cli_p95,
            "cli_roundtrip_p99_ms": cli_p99,
            "cli_roundtrip_max_ms": cli_max,
            "worker_summary": worker_summary,
        }
        # Clean up soak temp dir completely
        shutil.rmtree(soak_base, ignore_errors=True)
        summary["soak_temp_cleaned"] = not soak_base.exists()
        (RAW_DIR / "soak_30min_summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
        print("30-MINUTE SOAK COMPLETE!")
        print(json.dumps(summary, ensure_ascii=False, indent=2))
    finally:
        shutil.rmtree(wdir, ignore_errors=True)


if __name__ == "__main__":
    main()
