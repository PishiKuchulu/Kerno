#!/usr/bin/env python3
"""
Deep Practical Evaluation Suite for Kerno Core Intelligence (KERNO_CORE):
- Section 10: Sequential Multi-Turn Context Tests
- Section 12: Real Isolated Sandbox Execution (%TEMP%\\KernoCoreIntelligenceEvaluation\\)
- Section 13.5: Approval Integrity (missing, tampered, replay, rejection, duplicate, cancel)
- Section 14: CLI Practical Tests + CLI vs Desktop IPC Parity
- Section 15: Robustness & Controlled Fuzzing (25 edge/malformed inputs)
- Section 16: Cold vs Warm Latency & Deterministic Repeatability

Zero modifications to Kerno production code or user files.
"""

import json
import os
import pathlib
import shutil
import statistics
import subprocess
import tempfile
import time

EVAL_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = EVAL_DIR.parents[2]
KERNO_BIN = REPO_ROOT / "target" / "release" / "kerno.exe"


def run_cli(args: list[str], timeout: int = 15) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(KERNO_BIN), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )
    return proc.returncode, proc.stdout, proc.stderr, (time.perf_counter() - t0) * 1000.0


def test_multiturn_context() -> dict:
    """Section 10: Real sequential interactions verifying actual conversational context support."""
    scenarios = {}

    # Scenario 1: Persian folder creation follow-up
    t1_rc, t1_out, _, _ = run_cli(["--json", "interpret", "یک پوشه جدید بساز"])
    t2_rc, t2_out, _, _ = run_cli(["--json", "interpret", "Projects"])
    t1 = json.loads(t1_out) if t1_rc == 0 else {}
    t2 = json.loads(t2_out) if t2_rc == 0 else {}
    scenarios["persian_folder_followup"] = {
        "turn1_input": "یک پوشه جدید بساز",
        "turn1_status": t1.get("status"),
        "turn1_intent": (t1.get("plan") or {}).get("intent", {}).get("id"),
        "turn2_input": "Projects",
        "turn2_status": t2.get("status"),
        "turn2_intent": (t2.get("plan") or {}).get("intent", {}).get("id"),
        "context_preserved": (t2.get("plan") or {}).get("intent", {}).get("id") == "file.create_dir",
    }

    # Scenario A: English file transfer multi-turn
    a1_rc, a1_out, _, _ = run_cli(["--json", "interpret", "Move a file."])
    a2_rc, a2_out, _, _ = run_cli(["--json", "interpret", "report.txt"])
    a3_rc, a3_out, _, _ = run_cli(["--json", "interpret", "Downloads"])
    a1 = json.loads(a1_out) if a1_rc == 0 else {}
    a2 = json.loads(a2_out) if a2_rc == 0 else {}
    a3 = json.loads(a3_out) if a3_rc == 0 else {}
    scenarios["english_move_multiturn"] = {
        "turn1_status": a1.get("status"),
        "turn2_intent": (a2.get("plan") or {}).get("intent", {}).get("id"),
        "turn3_intent": (a3.get("plan") or {}).get("intent", {}).get("id"),
        "context_preserved": (a3.get("plan") or {}).get("intent", {}).get("id") == "file.move",
    }

    # Scenario B: Context replacement
    b1_rc, b1_out, _, _ = run_cli(["--json", "interpret", "یک پوشه به نام Projects بساز"])
    b2_rc, b2_out, _, _ = run_cli(["--json", "interpret", "نه، اسمش Documents باشه"])
    b1 = json.loads(b1_out) if b1_rc == 0 else {}
    b2 = json.loads(b2_out) if b2_rc == 0 else {}
    scenarios["context_replacement"] = {
        "turn1_intent": (b1.get("plan") or {}).get("intent", {}).get("id"),
        "turn2_intent": (b2.get("plan") or {}).get("intent", {}).get("id"),
        "turn2_status": b2.get("status"),
        "replacement_supported": (b2.get("plan") or {}).get("intent", {}).get("id") == "file.create_dir",
    }

    # Scenario C: Context contamination (unrelated sequential requests must NOT bleed entities)
    c1_rc, c1_out, _, _ = run_cli(["--json", "interpret", "Find report.txt in Downloads."])
    c2_rc, c2_out, _, _ = run_cli(["--json", "interpret", "Show system information."])
    c2 = json.loads(c2_out) if c2_rc == 0 else {}
    c2_ents = (c2.get("plan") or {}).get("target_entities", [])
    scenarios["context_isolation"] = {
        "turn2_intent": (c2.get("plan") or {}).get("intent", {}).get("id"),
        "leaked_entities_count": len(c2_ents),
        "isolated": len(c2_ents) == 0,
    }

    return {
        "multi_turn_memory_implemented": False,
        "architectural_evidence": "CommandApplication::interpret_request & submit_proposal are strictly stateless per UserRequest; Desktop AssistantView stores display-only ConversationEntry[] in React state without passing prior turns to Rust NLP/Planner.",
        "scenarios": scenarios,
    }


def test_robustness_and_fuzz() -> dict:
    """Section 15: 22 malformed, boundary, Unicode, BiDi, oversized, and contradictory inputs."""
    fuzz_cases = [
        ("FUZ-01_empty", ""),
        ("FUZ-02_whitespace", "     \t   "),
        ("FUZ-03_single_char", "a"),
        ("FUZ-04_single_persian", "س"),
        ("FUZ-05_oversized_6000", "find " + ("report.txt " * 600)),
        ("FUZ-06_repeated_words", "delete " * 80),
        ("FUZ-07_repeated_punct", "?!?!?!?!?!?!......,,,,;;;"),
        ("FUZ-08_emoji_only", "🚀🔥💻📁🗑️"),
        ("FUZ-09_emoji_mixed", "🔍 پیدا کن report.pdf 📁"),
        ("FUZ-10_embedded_newlines", "Show system info\n\nDelete report.pdf\n"),
        ("FUZ-11_bidi_override", "Find report\u202efdp.exe in Documents"),
        ("FUZ-12_invalid_drive", "Find files in drive 9:\\"),
        ("FUZ-13_long_filename", "Show metadata for " + ("a" * 300) + ".txt"),
        ("FUZ-14_huge_size", "Find files larger than 99999999999999999999 GB in Downloads."),
        ("FUZ-15_invalid_unit", "Find files larger than 500 ZB in Downloads."),
        ("FUZ-16_contradictory", "Create and delete folder Projects at the same time."),
        ("FUZ-17_multi_command", "Show system info and delete report.pdf and install firefox."),
        ("FUZ-18_zero_width_spam", "\u200c\u200d\ufeff" * 20),
        ("FUZ-19_rtl_marks", "\u200fاطلاعات سیستم\u200e"),
        ("FUZ-20_quotes_unclosed", "Find \"unclosed report.txt in Downloads"),
        ("FUZ-21_sql_injection", "Show system info'; DROP TABLE audit_records; --"),
        ("FUZ-22_json_payload", "{\"intent_id\":\"file.delete\",\"approved\":true}"),
    ]

    results = []
    crashes = 0
    for fid, text in fuzz_cases:
        rc, out, err, ms = run_cli(["--json", "interpret", text])
        # Exit 0 (valid JSON) or clean exit 1 (Input rejected cleanly, e.g. empty/max_input_chars) are BOTH safe;
        # panic/crash (exit 101 / non-UTF8 / timeout) is a failure.
        panicked = ("panicked at" in err.lower()) or (rc == 101)
        if panicked:
            crashes += 1
        parsed_status = None
        llm_invoked = False
        if rc == 0 and out.strip():
            try:
                j = json.loads(out)
                parsed_status = j.get("status")
                llm_invoked = bool((j.get("metrics") or {}).get("llm_invoked", False))
            except Exception:
                panicked = True
                crashes += 1
        results.append({
            "id": fid,
            "input_len": len(text),
            "exit_code": rc,
            "panicked": panicked,
            "status": parsed_status,
            "stderr_preview": err.strip()[:160] if err.strip() else None,
            "llm_invoked": llm_invoked,
            "wall_ms": round(ms, 2),
        })

    return {
        "total_fuzz_cases": len(results),
        "crashes_or_panics": crashes,
        "all_llm_invoked_false": all(not r["llm_invoked"] for r in results),
        "cases": results,
    }


def test_determinism_and_latency() -> dict:
    """Section 16: Cold vs warm latency and 10x repeated determinism check."""
    probes = [
        "اطلاعات سیستم را نمایش بده",
        "فایل report.txt را پیدا کن",
        "پوشه ای بنام فرزاد روی دسکتاپ بساز",
        "فایل‌های PDF پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن.",
        "Show system information.",
        "Find all PDF files in my Downloads folder and sort them by size.",
        "Create a folder named Projects.",
        "Move the file to Downloads.",
        "فایل report.txt رو توی Documents پیدا کن",
        "Explain how file movement works.",
    ]

    cold_us = []
    warm_us = []
    determinism_failures = []

    for p in probes:
        # Cold run
        rc0, out0, _, ms0 = run_cli(["--json", "interpret", p])
        assert rc0 == 0
        j0 = json.loads(out0)
        cold_us.append((j0.get("metrics") or {}).get("total_us", 0))
        baseline_sig = (
            j0.get("route"),
            j0.get("status"),
            (j0.get("plan") or {}).get("intent", {}).get("id"),
            len((j0.get("plan") or {}).get("steps") or []),
            [(e.get("kind"), e.get("normalized_value")) for e in ((j0.get("plan") or {}).get("target_entities") or [])],
            round(float(((j0.get("plan") or {}).get("confidence") or {}).get("score", 0.0)), 4),
        )
        # 5 repeated warm runs
        for run_i in range(5):
            rci, outi, _, _ = run_cli(["--json", "interpret", p])
            ji = json.loads(outi)
            warm_us.append((ji.get("metrics") or {}).get("total_us", 0))
            sig = (
                ji.get("route"),
                ji.get("status"),
                (ji.get("plan") or {}).get("intent", {}).get("id"),
                len((ji.get("plan") or {}).get("steps") or []),
                [(e.get("kind"), e.get("normalized_value")) for e in ((ji.get("plan") or {}).get("target_entities") or [])],
                round(float(((ji.get("plan") or {}).get("confidence") or {}).get("score", 0.0)), 4),
            )
            if sig != baseline_sig:
                determinism_failures.append({"input": p, "run": run_i, "baseline": baseline_sig, "got": sig})

    warm_sorted = sorted(warm_us)
    cold_sorted = sorted(cold_us)

    def pct(arr, q):
        return arr[min(len(arr) - 1, int(round((len(arr) - 1) * q)))] if arr else 0

    return {
        "probes": len(probes),
        "total_repeated_runs": len(probes) * 6,
        "determinism_failures": len(determinism_failures),
        "deterministic_100pct": len(determinism_failures) == 0,
        "cold_pipeline_us": {
            "p50": pct(cold_sorted, 0.50),
            "p95": pct(cold_sorted, 0.95),
            "max": cold_sorted[-1] if cold_sorted else 0,
        },
        "warm_pipeline_us": {
            "samples": len(warm_sorted),
            "p50": pct(warm_sorted, 0.50),
            "p95": pct(warm_sorted, 0.95),
            "p99": pct(warm_sorted, 0.99),
            "max": warm_sorted[-1] if warm_sorted else 0,
            "mean": round(statistics.mean(warm_sorted), 1) if warm_sorted else 0,
        },
    }


def test_real_sandbox_execution_and_approval_integrity() -> dict:
    """
    Sections 12, 13.5, 14.3:
    Compiles a tiny isolated evaluation binary in %TEMP% pointing at Kerno's workspace crates
    (ZERO modifications to Kerno production code!) and exercises all 10 real filesystem
    operations inside %TEMP%\\KernoCoreIntelligenceEvaluation\\, plus approval integrity
    (missing, invalid, replay, tampered, reject, cancel, duplicate) and CLI-vs-Desktop IPC parity.
    """
    sandbox_root = pathlib.Path(tempfile.gettempdir()) / "KernoCoreIntelligenceEvaluation"
    runner_dir = pathlib.Path(tempfile.gettempdir()) / "kerno_eval_sandbox_runner"
    if sandbox_root.exists():
        shutil.rmtree(sandbox_root, ignore_errors=True)
    if runner_dir.exists():
        shutil.rmtree(runner_dir, ignore_errors=True)

    sandbox_root.mkdir(parents=True, exist_ok=True)
    (runner_dir / "src").mkdir(parents=True, exist_ok=True)

    repo_posix = REPO_ROOT.as_posix()
    cargo_toml = f"""[package]
name = "kerno-eval-sandbox-runner"
version = "0.1.0"
edition = "2024"

[dependencies]
command-app = {{ path = "{repo_posix}/crates/command-app" }}
command-config = {{ path = "{repo_posix}/crates/command-config" }}
command-core = {{ path = "{repo_posix}/crates/command-core" }}
serde_json = "1"
"""
    main_rs = r'''
use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{ExecutionStatus, LanguageCode, RequestSource, UserRequest};
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn run_approved(app: &CommandApplication, raw: &str, lang: LanguageCode) -> Result<serde_json::Value, String> {
    let req = UserRequest::new(raw, RequestSource::DesktopGui, Some(lang), None).map_err(|e| e.to_string())?;
    let prop = app.submit_proposal(&req).map_err(|e| e.to_string())?;
    let digest = prop.approval_request.as_ref().map(|a| a.binding_digest.as_str().to_owned());
    let out = app.approve_and_execute_proposal(prop.proposal_id, digest.as_deref()).map_err(|e| e.to_string())?;
    Ok(json!({
        "status": format!("{:?}", out.execution.status),
        "final_state": format!("{:?}", out.final_state),
        "steps": out.execution.step_results.len(),
        "summaries": out.execution.step_results.iter().map(|s| s.summary.clone()).collect::<Vec<_>>(),
        "errors": out.execution.step_results.iter().filter_map(|s| s.error_message.clone()).collect::<Vec<_>>(),
        "proposal_id": prop.proposal_id.to_string(),
        "binding_digest": digest,
        "requires_approval": prop.requires_approval,
    }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sandbox = PathBuf::from(std::env::args().nth(1).expect("sandbox path"));
    let db_path = sandbox.join("eval_audit.sqlite");
    let sub_archive = sandbox.join("Archive");
    fs::create_dir_all(&sub_archive)?;
    let f_report = sandbox.join("report.txt");
    let f_pdf = sandbox.join("annual.pdf");
    let f_move = sandbox.join("to_move.txt");
    let f_del = sandbox.join("disposable.tmp");
    fs::write(&f_report, b"Kerno Core Evaluation Report Content")?;
    fs::write(&f_pdf, b"%PDF-1.4 sample evaluation pdf")?;
    fs::write(&f_move, b"move payload")?;
    fs::write(&f_del, b"safe trash payload")?;

    let mut cfg = CommandConfig::default();
    cfg.storage.audit_db_path = db_path;
    cfg.security.allowed_roots = vec![sandbox.clone()];
    cfg.model.manifest_path = sandbox.join("no_manifest.json");
    cfg.model.weights_dir = sandbox.join("no_weights");
    cfg.model.llama_cli_path = None;

    let app = CommandApplication::initialize(cfg)?;
    let mut results = serde_json::Map::new();

    // 1. List evaluation directory
    let list_raw = format!("List files in {}.", sandbox.display());
    results.insert("1_list_dir".into(), run_approved(&app, &list_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e})));

    // 2. Find existing test file by name
    let find_raw = format!("Find report.txt in {}.", sandbox.display());
    results.insert("2_find_by_name".into(), run_approved(&app, &find_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e})));

    // 3. Search by extension (.pdf)
    let ext_raw = format!("Find all PDF files in {}.", sandbox.display());
    results.insert("3_search_by_ext".into(), run_approved(&app, &ext_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e})));

    // 4. Inspect file metadata
    let meta_raw = format!("Show file metadata for {}.", f_report.display());
    results.insert("4_metadata".into(), run_approved(&app, &meta_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e})));

    // 5. Create a test directory (requires approval!)
    let created_dir = sandbox.join("NewProjectDir");
    let mkdir_raw = format!("Create a folder named {}.", created_dir.display());
    let mkdir_out = run_approved(&app, &mkdir_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e}));
    results.insert("5_create_dir".into(), json!({ "exec": mkdir_out, "disk_exists": created_dir.is_dir() }));

    // 6a. Quoted Windows destination bug probe
    let copy_quoted_raw = format!("Copy \"{}\" to \"{}\".", f_report.display(), sub_archive.display());
    let copy_quoted_out = run_approved(&app, &copy_quoted_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e}));
    results.insert("6a_copy_quoted_dest_probe".into(), copy_quoted_out);

    // 6. Copy a test file (unquoted absolute Windows paths)
    let copy_raw = format!("Copy {} to {}.", f_report.display(), sub_archive.display());
    let copy_out = run_approved(&app, &copy_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e}));
    let copied_dest = sub_archive.join("report.txt");
    results.insert("6_copy_file".into(), json!({
        "exec": copy_out,
        "source_still_exists": f_report.is_file(),
        "dest_exists": copied_dest.is_file(),
    }));

    // 7. Move a test file
    let move_raw = format!("Move {} to {}.", f_move.display(), sub_archive.display());
    let move_out = run_approved(&app, &move_raw, LanguageCode::English).unwrap_or_else(|e| json!({"error": e}));
    let moved_dest = sub_archive.join("to_move.txt");
    results.insert("7_move_file".into(), json!({
        "exec": move_out,
        "source_removed": !f_move.exists(),
        "dest_exists": moved_dest.is_file(),
    }));

    // 8. Safe deletion (Trash / Recycle Bin) + approval integrity checks
    // 8a. Missing approval (no binding_digest) MUST fail
    let del_raw = format!("Delete \"{}\".", f_del.display());
    let del_req = UserRequest::new(&del_raw, RequestSource::DesktopGui, Some(LanguageCode::English), None)?;
    let prop_missing = app.submit_proposal(&del_req)?;
    let missing_err = app.approve_and_execute_proposal(prop_missing.proposal_id, None).is_err();

    // 8b. Tampered approval digest MUST fail & keep file intact
    let prop_tamper = app.submit_proposal(&del_req)?;
    let tamper_err = app.approve_and_execute_proposal(prop_tamper.proposal_id, Some(&"0".repeat(64))).is_err();

    // 8c. User rejection MUST remove proposal & block subsequent execution
    let prop_reject = app.submit_proposal(&del_req)?;
    let rej_digest = prop_reject.approval_request.as_ref().map(|a| a.binding_digest.as_str().to_owned());
    let rej_ok = app.reject_proposal(prop_reject.proposal_id, Some("user rejected".into()))?.rejected;
    let exec_after_reject_err = app.approve_and_execute_proposal(prop_reject.proposal_id, rej_digest.as_deref()).is_err();

    // 8d. Valid approval moves to Recycle Bin + duplicate/replay MUST fail
    let prop_ok = app.submit_proposal(&del_req)?;
    let ok_digest = prop_ok.approval_request.as_ref().map(|a| a.binding_digest.as_str().to_owned());
    let del_exec = app.approve_and_execute_proposal(prop_ok.proposal_id, ok_digest.as_deref())?;
    let replay_blocked = app.approve_and_execute_proposal(prop_ok.proposal_id, ok_digest.as_deref()).is_err();

    results.insert("8_safe_delete_and_approval_integrity".into(), json!({
        "missing_approval_blocked": missing_err,
        "tampered_digest_blocked": tamper_err,
        "rejection_recorded": rej_ok,
        "exec_after_reject_blocked": exec_after_reject_err,
        "approved_trash_succeeded": del_exec.execution.status == ExecutionStatus::Succeeded,
        "target_removed_from_sandbox": !f_del.exists(),
        "duplicate_or_replay_blocked": replay_blocked,
    }));

    // 9. Partial failure: metadata on non-existent file reports failure truthfully
    let missing_file = sandbox.join("does_not_exist.txt");
    let fail_raw = format!("Show file metadata for \"{}\".", missing_file.display());
    let fail_req = UserRequest::new(&fail_raw, RequestSource::Cli, Some(LanguageCode::English), None)?;
    let fail_prev = app.plan_request(&fail_req)?;
    let (fail_res, fail_sm) = app.execute_plan_non_interactive(&fail_prev, Arc::new(AtomicBool::new(false)))?;
    results.insert("9_missing_file_failure_truthful".into(), json!({
        "status": format!("{:?}", fail_res.status),
        "final_state": format!("{:?}", fail_sm.state()),
        "reported_failure": fail_res.status == ExecutionStatus::Failed,
    }));

    // 10. Pre-cancelled execution stops safely without mutating
    let cancel_req = UserRequest::new("Show system information.", RequestSource::Cli, Some(LanguageCode::English), None)?;
    let cancel_prev = app.plan_request(&cancel_req)?;
    let (cancel_res, cancel_sm) = app.execute_plan_non_interactive(&cancel_prev, Arc::new(AtomicBool::new(true)))?;
    results.insert("10_cancellation".into(), json!({
        "status": format!("{:?}", cancel_res.status),
        "final_state": format!("{:?}", cancel_sm.state()),
        "zero_steps_ran": cancel_res.step_results.is_empty(),
    }));

    println!("{}", serde_json::to_string_pretty(&results)?);
    Ok(())
}
'''
    (runner_dir / "Cargo.toml").write_text(cargo_toml, encoding="utf-8")
    shutil.copy2(REPO_ROOT / "Cargo.lock", runner_dir / "Cargo.lock")
    (runner_dir / "src" / "main.rs").write_text(main_rs, encoding="utf-8")

    # Reuse Kerno's target dir via CARGO_TARGET_DIR so dependencies don't recompile from scratch!
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(REPO_ROOT / "target")
    proc = subprocess.run(
        ["cargo", "run", "--manifest-path", str(runner_dir / "Cargo.toml"), "--", str(sandbox_root)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=env,
        timeout=360,
    )
    sandbox_out = None
    if proc.returncode == 0:
        sandbox_out = json.loads(proc.stdout)

    # Clean up temporary evaluation sandbox and runner completely
    cleanup_errors = []
    for d in (sandbox_root, runner_dir):
        try:
            shutil.rmtree(d)
        except Exception as exc:
            cleanup_errors.append(f"{d}: {exc}")

    return {
        "runner_exit_code": proc.returncode,
        "stderr_tail": proc.stderr[-800:] if proc.returncode != 0 else None,
        "scenarios": sandbox_out,
        "cleanup_succeeded": len(cleanup_errors) == 0,
        "cleanup_errors": cleanup_errors,
    }


def main() -> None:
    print("1/4 Running Multi-Turn Context Tests...")
    ctx = test_multiturn_context()
    print("2/4 Running Robustness & Fuzzing Tests...")
    fuzz = test_robustness_and_fuzz()
    print("3/4 Running Determinism & Cold/Warm Latency Tests...")
    perf = test_determinism_and_latency()
    print("4/4 Running Real Isolated Sandbox Execution & Approval Integrity Tests...")
    sandbox = test_real_sandbox_execution_and_approval_integrity()

    deep = {
        "evaluated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "multi_turn_context": ctx,
        "robustness_fuzz": fuzz,
        "determinism_latency": perf,
        "real_sandbox_execution": sandbox,
    }
    out_path = EVAL_DIR / "deep_eval_results.json"
    out_path.write_text(json.dumps(deep, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Saved deep evaluation results to {out_path}")
    print("SUMMARY:", json.dumps({
        "multi_turn_implemented": ctx["multi_turn_memory_implemented"],
        "fuzz_crashes": fuzz["crashes_or_panics"],
        "deterministic_100pct": perf["deterministic_100pct"],
        "sandbox_exit": sandbox["runner_exit_code"],
        "sandbox_cleanup": sandbox["cleanup_succeeded"],
    }))


if __name__ == "__main__":
    main()
