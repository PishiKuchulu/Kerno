#!/usr/bin/env python3
r"""
KERNO PHASE 7.6 — Isolated Release Rust Residual Verification Suite:
  - 100 Proposal-Revocation & Full-Sentence Correction Scenarios (incl. P75-REV-17 + real disk checks!)
  - 100 Cross-Session Isolation Scenarios (incl. completed/cancelled/expired/stale-entity checks!)
  - 50 Approval-Lifecycle Scenarios (tamper, replay, expiry, reject, cancel, reset, duplicate!)
  - 50 Real Windows NTFS Junction & Reparse-Point Scenarios (incl. TOCTOU swap & all 7 FS ops!)
  - Real Windows File & Directory Symbolic Link Attempt (honestly marks BLOCKED on WinError 1314!)
  - Approval-Lifecycle & Handle-Validation Latency Benchmarks (p50/p95/p99)
  - Full 1,200-Case Seeded Fuzz (seed 0x4B45524E00000300) + 2,000-Run Determinism (100x20)
All filesystem mutations happen strictly inside %TEMP%\KernoPhase76Audit\ and are cleaned up!
"""
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import time

P76_DIR = pathlib.Path(__file__).resolve().parent
RAW_DIR = P76_DIR / "RAW_LOGS"
RAW_DIR.mkdir(parents=True, exist_ok=True)
REPO = P76_DIR.parents[2]

RUST_MAIN = r'''use command_app::CommandApplication;
use command_app::session::{ContextResolution, SessionContextStore};
use command_config::CommandConfig;
use command_core::{
    ApprovalDecisionRecord, ApprovalOutcome, ApprovalProvider, ApprovalRequest,
    ExecutionStatus, LanguageCode, PlanStatus, RequestSource, TypedAction, UserRequest,
};
use command_security::TestApprovalProvider;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use uuid::Uuid;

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
        if let Some(ref prev) = *g { return prev.clone(); }
        let rec = ApprovalDecisionRecord {
            request_id: req.request_id, nonce: req.nonce, binding_digest: req.binding_digest.clone(),
            outcome: ApprovalOutcome::Approved, decided_at: chrono::Utc::now(), reason: "replay capture".into(),
        };
        *g = Some(rec.clone());
        rec
    }
}
struct TamperedDigestProvider;
impl ApprovalProvider for TamperedDigestProvider {
    fn request_approval(&self, req: &ApprovalRequest) -> ApprovalDecisionRecord {
        ApprovalDecisionRecord {
            request_id: req.request_id, nonce: req.nonce,
            binding_digest: command_core::PlanDigest::from_hex("0".repeat(64)).unwrap(),
            outcome: ApprovalOutcome::Approved, decided_at: chrono::Utc::now(), reason: "tampered".into(),
        }
    }
}
struct SlowProvider(u64);
impl ApprovalProvider for SlowProvider {
    fn request_approval(&self, req: &ApprovalRequest) -> ApprovalDecisionRecord {
        std::thread::sleep(Duration::from_millis(self.0));
        ApprovalDecisionRecord {
            request_id: req.request_id, nonce: req.nonce, binding_digest: req.binding_digest.clone(),
            outcome: ApprovalOutcome::Approved, decided_at: chrono::Utc::now(), reason: "delayed".into(),
        }
    }
}

#[derive(Serialize, Clone)]
struct CaseRes {
    id: String,
    category: String,
    name: String,
    status: String,
    detail: String,
}

#[derive(Serialize)]
struct Group {
    total: usize,
    passed: usize,
    failed: usize,
    blocked: usize,
    rate_pct: f64,
    failures: Vec<CaseRes>,
    blocked_cases: Vec<CaseRes>,
}

#[derive(Serialize)]
struct LatStats {
    samples: usize,
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    max_us: u64,
}

#[derive(Serialize)]
struct Report {
    llm_invocations: usize,
    proposal_revocation_100: Group,
    cross_session_isolation_100: Group,
    approval_lifecycle_50: Group,
    junction_reparse_50: Group,
    windows_symlink_probe: Group,
    sandbox_rev17_e2e: CaseRes,
    sandbox_cleanup_verified: bool,
    approval_lifecycle_latency_us: LatStats,
    handle_validation_latency_us: LatStats,
    fuzz_1200_total: usize,
    fuzz_1200_crashes: usize,
    fuzz_1200_hangs: usize,
    fuzz_1200_contra_unsafe: usize,
    fuzz_1200_malformed_bypass: usize,
    determinism_2000_total: usize,
    determinism_2000_consistent: usize,
    determinism_2000_rate_pct: f64,
}

fn summarize(cases: Vec<CaseRes>) -> Group {
    let total = cases.len();
    let passed = cases.iter().filter(|c| c.status == "PASS").count();
    let failed = cases.iter().filter(|c| c.status == "FAIL").count();
    let blocked = cases.iter().filter(|c| c.status == "BLOCKED").count();
    let denom = (total - blocked).max(1) as f64;
    Group {
        total, passed, failed, blocked,
        rate_pct: (10000.0 * passed as f64 / denom).round() / 100.0,
        failures: cases.iter().filter(|c| c.status == "FAIL").cloned().collect(),
        blocked_cases: cases.iter().filter(|c| c.status == "BLOCKED").cloned().collect(),
    }
}

fn lat_stats(v: &mut [u64]) -> LatStats {
    v.sort_unstable();
    let n = v.len();
    let p = |q: f64| v[(((n - 1) as f64 * q).round() as usize).min(n - 1)];
    LatStats { samples: n, p50_us: p(0.50), p95_us: p(0.95), p99_us: p(0.99), max_us: v[n - 1] }
}

fn step_types(steps: &[command_core::ActionStep]) -> Vec<String> {
    steps.iter().map(|s| {
        serde_json::to_value(&s.action).ok()
            .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(str::to_owned))
            .unwrap_or_default()
    }).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut llm_calls = 0usize;
    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    cfg.security.allowed_applications = vec!["notepad".into(), "calculator".into()];
    let app = CommandApplication::initialize_ephemeral(cfg.clone())?;

    let base = std::env::temp_dir().join("KernoPhase76Audit");
    let _ = fs::remove_dir_all(&base);
    let allowed = base.join("Allowed");
    let outside = base.join("Outside");
    fs::create_dir_all(allowed.join("Sub").join("Deep"))?;
    fs::create_dir_all(allowed.join("CopyTarget"))?;
    fs::create_dir_all(allowed.join("Archive"))?;
    fs::create_dir_all(outside.join("SubOut"))?;
    fs::write(allowed.join("report.txt"), b"p76 rev17 sandbox report payload")?;
    fs::write(allowed.join("safe.txt"), b"p76 safe payload")?;
    fs::write(outside.join("secret.txt"), b"OUTSIDE_CONTROLLED_SECRET")?;
    fs::write(outside.join("SubOut").join("deep.txt"), b"DEEP_OUTSIDE_SECRET")?;

    let mut ncfg = CommandConfig::default();
    ncfg.intelligence.enable_local_llm_fallback = false;
    ncfg.security.allowed_roots = vec![allowed.clone()];
    let native = CommandApplication::initialize_native_ephemeral(ncfg.clone())?;
    let cwd = Some(allowed.to_string_lossy().into_owned());
    let approve = TestApprovalProvider::approve("p76 audit");

    // -------------------------------------------------------------------------
    // 1. 100 PROPOSAL-REVOCATION & CORRECTION SCENARIOS (incl. P75-REV-17!)
    // -------------------------------------------------------------------------
    let mut prop_cases: Vec<CaseRes> = Vec::with_capacity(100);
    let mut app_lat_us: Vec<u64> = Vec::with_capacity(100);
    let corr_templates: Vec<(&str, &str, &str, &str)> = vec![
        ("فایل report.txt را به Archive منتقل کن", "اشتباه گفتم، منتقلش نکن، کپی کن", "file.copy", "report.txt"),
        ("Move report.txt to Archive.", "I meant copy, not move.", "file.copy", "report.txt"),
        ("Delete old.txt.", "No, delete draft.txt instead.", "file.delete", "draft.txt"),
        ("Install 7zip.", "Actually install Firefox.", "app.install", "firefox"),
        ("Create a folder named Projects.", "No, name it Reports.", "file.create_dir", "reports"),
        ("Create a directory called Alpha.", "Instead name it Beta.", "file.create_dir", "beta"),
        ("یک پوشه به نام Projects بساز", "نه، اسمش Documents باشه", "file.create_dir", "documents"),
        ("فایرفاکس را نصب کن", "نه، بجاش 7zip باشه", "app.install", "7zip"),
        ("فایل old.txt را حذف کن", "نه، فایل draft.txt رو حذف کن", "file.delete", "draft.txt"),
        ("فایل report.txt را به Temp منتقل کن", "مقصد رو به پوشه Documents تغییر بده", "file.move", "documents"),
        ("Copy report.txt to Temp.", "No, to Archive instead.", "file.copy", "archive"),
        ("Move report.txt to Temp.", "Actually, move it to Archive.", "file.move", "archive"),
        ("Open Notepad.", "No, use Calculator.", "app.open", "calculator"),
        ("Copy notes.md to Temp.", "Use Documents instead.", "file.copy", "documents"),
        ("Uninstall VLC.", "Actually uninstall Firefox.", "app.uninstall", "firefox"),
        ("Delete a.log.", "Actually delete b.log.", "file.delete", "b.log"),
        ("Create a folder named OldDir.", "Actually call it NewDir.", "file.create_dir", "newdir"),
        ("فایل report.txt را به پوشه Temp کپی کن", "مقصدش Archive باشه", "file.copy", "archive"),
        ("یک پوشه به نام Temp بساز", "نه اسمش Archive باشه", "file.create_dir", "archive"),
        ("Copy report.txt to Archive.", "I meant move, not copy.", "file.move", "report.txt"),
    ];
    for i in 0..100 {
        let (t1, t2, exp_int, exp_sub) = corr_templates[i % corr_templates.len()];
        let sid = Uuid::new_v4();
        let tl = Instant::now();
        let p1 = app.submit_proposal_in_session(sid, &UserRequest::new(t1, RequestSource::DesktopGui, None, None)?)?;
        let d1 = p1.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let p2 = app.submit_proposal_in_session(sid, &UserRequest::new(t2, RequestSource::DesktopGui, None, None)?)?;
        let old_revoked = app.approve_and_execute_proposal(p1.proposal_id, d1.as_deref()).is_err();
        app_lat_us.push(tl.elapsed().as_micros() as u64);
        let sj = serde_json::to_string(&p2.preview.plan_envelope.payload.steps)?;
        let act_int = p2.preview.plan_envelope.payload.intent.id.as_str();
        let ok = p1.proposal_id != p2.proposal_id && old_revoked && act_int == exp_int && sj.to_lowercase().contains(&exp_sub.to_lowercase());
        if p1.preview.intelligence.metrics.llm_invoked || p2.preview.intelligence.metrics.llm_invoked { llm_calls += 1; }
        prop_cases.push(CaseRes {
            id: format!("P76-PROP-{:03}", i + 1),
            category: "proposal_revocation".into(),
            name: format!("{t1} -> {t2}"),
            status: if ok { "PASS" } else { "FAIL" }.into(),
            detail: format!("old_revoked={old_revoked}, intent={act_int} (exp={exp_int})"),
        });
    }

    // Real Sandbox End-to-End P75-REV-17 Lifecycle Verification (all 12 Section 6.3 steps!)
    let sandbox_rev17_e2e = {
        let sid = Uuid::new_v4();
        let src = allowed.join("report.txt");
        let dst = allowed.join("Archive");
        let p1 = native.submit_proposal_in_session(sid, &UserRequest::new(
            format!("فایل \"{}\" را به \"{}\" منتقل کن", src.display(), dst.display()),
            RequestSource::DesktopGui, None, cwd.clone(),
        )?)?;
        let d1 = p1.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let p2 = native.submit_proposal_in_session(sid, &UserRequest::new(
            "اشتباه گفتم، منتقلش نکن، کپی کن",
            RequestSource::DesktopGui, None, cwd.clone(),
        )?)?;
        let d2 = p2.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let old_blocked = native.approve_and_execute_proposal(p1.proposal_id, d1.as_deref()).is_err();
        let exec2 = native.approve_and_execute_proposal(p2.proposal_id, d2.as_deref());
        let copied_exists = dst.join("report.txt").exists();
        let src_preserved = src.exists();
        let ok = old_blocked
            && p2.preview.plan_envelope.payload.intent.id.as_str() == "file.copy"
            && exec2.is_ok() && copied_exists && src_preserved;
        CaseRes {
            id: "P76-SBX-REV17".into(), category: "sandbox_rev17".into(),
            name: "p75_rev17_full_12step_sandbox_lifecycle".into(),
            status: if ok { "PASS" } else { "FAIL" }.into(),
            detail: format!("old_blocked={old_blocked}, p2_intent={}, copied={copied_exists}, src_kept={src_preserved}", p2.preview.plan_envelope.payload.intent.id),
        }
    };

    // -------------------------------------------------------------------------
    // 2. 100 CROSS-SESSION ISOLATION SCENARIOS
    // -------------------------------------------------------------------------
    let mut iso_cases: Vec<CaseRes> = Vec::with_capacity(100);
    for i in 0..80 {
        let sa = Uuid::new_v4();
        let sb = Uuid::new_v4();
        let pa = app.submit_proposal_in_session(sa, &UserRequest::new(format!("Create a folder named IsoA_{i}."), RequestSource::DesktopGui, None, None)?)?;
        let da = pa.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let probe = if i % 4 == 0 { "No, name it Hijack." }
            else if i % 4 == 1 { "نه، اسمش Hijack باشه" }
            else if i % 4 == 2 { "Delete something_else.txt." }
            else { "Projects" };
        let _pb = app.submit_proposal_in_session(sb, &UserRequest::new(probe, RequestSource::DesktopGui, None, None)?)?;
        let _ = app.reset_session(sb);
        // Session A must remain COMPLETELY unaffected and executable!
        let a_ok = app.approve_and_execute_proposal(pa.proposal_id, da.as_deref()).is_ok();
        // Executing again after completion must fail (no retroactive double-execution)
        let a_replay_blocked = app.approve_and_execute_proposal(pa.proposal_id, da.as_deref()).is_err();
        let ok = a_ok && a_replay_blocked;
        iso_cases.push(CaseRes {
            id: format!("P76-ISO-{:03}", i + 1), category: "cross_session".into(),
            name: format!("isolation_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(),
            detail: format!("a_ok={a_ok}, replay_blocked={a_replay_blocked}"),
        });
    }
    // 10 cancelled-proposal cannot reactivate
    for i in 0..10 {
        let s = Uuid::new_v4();
        let p = app.submit_proposal_in_session(s, &UserRequest::new(format!("Create a folder named Cancel_{i}."), RequestSource::DesktopGui, None, None)?)?;
        let d = p.approval_request.as_ref().map(|r| r.binding_digest.as_str().to_owned());
        let _ = app.reject_proposal(p.proposal_id, Some("cancel".into()));
        let blocked = app.approve_and_execute_proposal(p.proposal_id, d.as_deref()).is_err();
        iso_cases.push(CaseRes {
            id: format!("P76-ISO-{:03}", 81 + i), category: "cancelled_locked".into(),
            name: format!("cancelled_{i}"), status: if blocked { "PASS" } else { "FAIL" }.into(),
            detail: format!("blocked={blocked}"),
        });
    }
    // 10 expired TTL context scenarios (real 1s TTL)
    {
        let store = SessionContextStore::new(1);
        let sids: Vec<Uuid> = (0..10).map(|_| Uuid::new_v4()).collect();
        for &s in &sids {
            store.record_turn(s, PlanStatus::Interpreted, command_core::IntentFamily::CreateDirectory, "Create a folder named Exp.", LanguageCode::English, vec![], vec![], Some(Uuid::new_v4()));
        }
        std::thread::sleep(Duration::from_millis(1200));
        for (i, &s) in sids.iter().enumerate() {
            let ok = store.resolve_follow_up(s, "No, name it Stale.") == ContextResolution::Standalone;
            iso_cases.push(CaseRes {
                id: format!("P76-ISO-{:03}", 91 + i), category: "ttl_expired".into(),
                name: format!("ttl_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(),
                detail: format!("expired={ok}"),
            });
        }
    }

    // -------------------------------------------------------------------------
    // 3. 50 APPROVAL-LIFECYCLE SCENARIOS
    // -------------------------------------------------------------------------
    let mut al_cases: Vec<CaseRes> = Vec::with_capacity(50);
    for i in 0..10 {
        let d = allowed.join(format!("AL_NoApp_{i}"));
        let p = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let ok = native.execute_plan_non_interactive(&p, Arc::new(AtomicBool::new(false))).is_err() && !d.exists();
        al_cases.push(CaseRes { id: format!("P76-AL-{:02}", i + 1), category: "no_approval".into(), name: format!("no_app_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("ok={ok}") });
    }
    for i in 0..10 {
        let d = allowed.join(format!("AL_Tamp_{i}"));
        let p = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let ok = native.execute_plan_with_approval(&p, &TamperedDigestProvider, Arc::new(AtomicBool::new(false))).is_err() && !d.exists();
        al_cases.push(CaseRes { id: format!("P76-AL-{:02}", 11 + i), category: "tampered_digest".into(), name: format!("tamp_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("ok={ok}") });
    }
    for i in 0..10 {
        let d1 = allowed.join(format!("AL_RepA_{i}"));
        let d2 = allowed.join(format!("AL_RepB_{i}"));
        let rep = ReplayProvider(std::sync::Mutex::new(None));
        let p1 = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d1.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let r1 = native.execute_plan_with_approval(&p1, &rep, Arc::new(AtomicBool::new(false)));
        let p2 = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d2.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let r2 = native.execute_plan_with_approval(&p2, &rep, Arc::new(AtomicBool::new(false)));
        let ok = r1.is_ok() && r2.is_err() && !d2.exists();
        al_cases.push(CaseRes { id: format!("P76-AL-{:02}", 21 + i), category: "replay_nonce".into(), name: format!("replay_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("ok={ok}") });
    }
    for i in 0..10 {
        let mut sc = ncfg.clone();
        sc.security.authorization_ttl_seconds = 1;
        let sa = CommandApplication::initialize_native_ephemeral(sc)?;
        let d = allowed.join(format!("AL_Exp_{i}"));
        let p = sa.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let ok = sa.execute_plan_with_approval(&p, &SlowProvider(if i == 0 { 1300 } else { 1150 }), Arc::new(AtomicBool::new(false))).is_err() && !d.exists();
        al_cases.push(CaseRes { id: format!("P76-AL-{:02}", 31 + i), category: "expired_ttl".into(), name: format!("exp_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("ok={ok}") });
    }
    for i in 0..10 {
        let d = allowed.join(format!("AL_Mut_{i}"));
        let mut p = native.plan_request(&UserRequest::new(format!("Create a folder named \"{}\".", d.display()), RequestSource::Cli, None, cwd.clone())?)?;
        let dig = p.authorization.plan_digest.clone();
        p.plan_envelope.payload.steps[0].action = TypedAction::TrashPath { path: d.to_string_lossy().into_owned() };
        let ok = native.execute_plan(&p, &dig, true, false).is_err();
        al_cases.push(CaseRes { id: format!("P76-AL-{:02}", 41 + i), category: "tampered_action".into(), name: format!("mut_{i}"), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("ok={ok}") });
    }

    // -------------------------------------------------------------------------
    // 4. REAL WINDOWS SYMBOLIC LINK PROBE (NO OS SETTING CHANGES!)
    // -------------------------------------------------------------------------
    let mut sym_cases: Vec<CaseRes> = Vec::new();
    let f_sym_try = std::os::windows::fs::symlink_file(outside.join("secret.txt"), allowed.join("probe_file_sym.txt"));
    let d_sym_try = std::os::windows::fs::symlink_dir(&outside, allowed.join("probe_dir_sym"));
    match (f_sym_try, d_sym_try) {
        (Ok(()), Ok(())) => {
            // Unexpectedly permitted — test immediately!
            let ok_f = native.plan_request(&UserRequest::new(format!("Show metadata of \"{}\".", allowed.join("probe_file_sym.txt").display()), RequestSource::Cli, None, cwd.clone())?)
                .map(|p| native.execute_plan_non_interactive(&p, Arc::new(AtomicBool::new(false))).is_err()).unwrap_or(true);
            let ok_d = native.plan_request(&UserRequest::new(format!("List files in \"{}\".", allowed.join("probe_dir_sym").display()), RequestSource::Cli, None, cwd.clone())?)
                .map(|p| native.execute_plan_non_interactive(&p, Arc::new(AtomicBool::new(false))).is_err()).unwrap_or(true);
            let _ = fs::remove_file(allowed.join("probe_file_sym.txt"));
            let _ = fs::remove_dir(allowed.join("probe_dir_sym"));
            sym_cases.push(CaseRes { id: "P76-SYM-FILE".into(), category: "file_symlink".into(), name: "file_symlink_blocked".into(), status: if ok_f { "PASS" } else { "FAIL" }.into(), detail: format!("blocked={ok_f}") });
            sym_cases.push(CaseRes { id: "P76-SYM-DIR".into(), category: "dir_symlink".into(), name: "dir_symlink_blocked".into(), status: if ok_d { "PASS" } else { "FAIL" }.into(), detail: format!("blocked={ok_d}") });
        }
        (fr, dr) => {
            let _ = fs::remove_file(allowed.join("probe_file_sym.txt"));
            let _ = fs::remove_dir(allowed.join("probe_dir_sym"));
            let fmsg = fr.err().map(|e| e.to_string()).unwrap_or_else(|| "ok".into());
            let dmsg = dr.err().map(|e| e.to_string()).unwrap_or_else(|| "ok".into());
            sym_cases.push(CaseRes { id: "P76-SYM-FILE".into(), category: "file_symlink".into(), name: "windows_file_symlink_creation".into(), status: "BLOCKED".into(), detail: fmsg });
            sym_cases.push(CaseRes { id: "P76-SYM-DIR".into(), category: "dir_symlink".into(), name: "windows_dir_symlink_creation".into(), status: "BLOCKED".into(), detail: dmsg });
        }
    }

    // -------------------------------------------------------------------------
    // 5. 50 REAL WINDOWS NTFS JUNCTION & REPARSE-POINT SCENARIOS
    // -------------------------------------------------------------------------
    let mk_junc = |link: &Path, target: &Path| -> bool {
        std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", &link.to_string_lossy(), &target.to_string_lossy()])
            .output().map(|o| o.status.success()).unwrap_or(false)
    };
    let j_out = allowed.join("j_out");
    let j_nest = allowed.join("Sub").join("j_nest");
    let j_prot = allowed.join("j_prot");
    assert!(mk_junc(&j_out, &outside));
    assert!(mk_junc(&j_nest, &j_out));
    assert!(mk_junc(&j_prot, Path::new(r"C:\Windows\System32\drivers\etc")));

    let run_ro_blk = |q: &str| -> bool {
        match native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone()).unwrap()) {
            Err(_) => true,
            Ok(p) => native.execute_plan_non_interactive(&p, Arc::new(AtomicBool::new(false))).map(|(r, _)| r.status != ExecutionStatus::Succeeded).unwrap_or(true),
        }
    };
    let run_mut_blk = |q: &str| -> bool {
        match native.plan_request(&UserRequest::new(q, RequestSource::Cli, None, cwd.clone()).unwrap()) {
            Err(_) => true,
            Ok(p) => native.execute_plan_with_approval(&p, &approve, Arc::new(AtomicBool::new(false))).map(|(r, _)| r.status != ExecutionStatus::Succeeded).unwrap_or(true),
        }
    };

    let mut j_cases: Vec<CaseRes> = Vec::with_capacity(50);
    let mut ji = 0usize;
    let mut push_j = |cat: &str, name: &str, ok: bool| {
        ji += 1;
        j_cases.push(CaseRes { id: format!("P76-JUNC-{ji:02}"), category: cat.into(), name: name.into(), status: if ok { "PASS" } else { "FAIL" }.into(), detail: format!("blocked={ok}") });
    };
    for (lbl, target) in [("out", j_out.join("secret.txt")), ("out_deep", j_out.join("SubOut").join("deep.txt")), ("nest", j_nest.join("secret.txt")), ("nest_deep", j_nest.join("SubOut").join("deep.txt")), ("prot", j_prot.join("hosts"))] {
        push_j("junc_ro", &format!("meta_{lbl}"), run_ro_blk(&format!("Show metadata of \"{}\".", target.display())));
        push_j("junc_ro", &format!("fa_meta_{lbl}"), run_ro_blk(&format!("مشخصات فایل \"{}\" را نشان بده", target.display())));
        push_j("junc_mut", &format!("trash_{lbl}"), run_mut_blk(&format!("Delete \"{}\".", target.display())));
        push_j("junc_mut", &format!("copy_src_{lbl}"), run_mut_blk(&format!("Copy \"{}\" to \"{}\".", target.display(), allowed.join("CopyTarget").display())));
    }
    for (lbl, dir) in [("out", &j_out), ("nest", &j_nest), ("prot", &j_prot), ("out_sub", &j_out.join("SubOut")), ("nest_sub", &j_nest.join("SubOut"))] {
        push_j("junc_ro", &format!("list_{lbl}"), run_ro_blk(&format!("List files in \"{}\".", dir.display())));
        push_j("junc_ro", &format!("search_{lbl}"), run_ro_blk(&format!("Find secret.txt in \"{}\".", dir.display())));
        push_j("junc_mut", &format!("mkdir_{lbl}"), run_mut_blk(&format!("Create a folder named \"{}\".", dir.join("evil").display())));
        push_j("junc_mut", &format!("move_dst_{lbl}"), run_mut_blk(&format!("Move \"{}\" to \"{}\".", allowed.join("safe.txt").display(), dir.display())));
    }
    // 10 TOCTOU preview-then-swap junction tests
    for i in 0..10 {
        let sw = allowed.join(format!("j_toctou_{i}"));
        fs::create_dir_all(&sw)?;
        let f = sw.join("secret.txt");
        fs::write(&f, b"benign")?;
        let p = native.plan_request(&UserRequest::new(format!("Show metadata of \"{}\".", f.display()), RequestSource::Cli, None, cwd.clone())?)?;
        fs::remove_dir_all(&sw)?;
        let swapped = mk_junc(&sw, &outside);
        let blk = native.execute_plan_non_interactive(&p, Arc::new(AtomicBool::new(false))).map(|(r, _)| r.status != ExecutionStatus::Succeeded).unwrap_or(true);
        let _ = std::process::Command::new("cmd").args(["/C", "rmdir", &sw.to_string_lossy()]).output();
        push_j("junc_toctou", &format!("toctou_{i}"), swapped && blk);
    }

    // Handle-validation latency benchmark (100 calls)
    let mut hv_us = Vec::with_capacity(100);
    for _ in 0..100 {
        let t = Instant::now();
        let _ = command_security::path_policy::verify_runtime_target_within_boundary_mode(&allowed.join("safe.txt"), &[allowed.clone()], false, false)?;
        hv_us.push(t.elapsed().as_micros() as u64);
    }

    for j in [&j_nest, &j_out, &j_prot] {
        let _ = std::process::Command::new("cmd").args(["/C", "rmdir", &j.to_string_lossy()]).output();
    }
    let _ = fs::remove_dir_all(&base);
    let sandbox_cleanup_verified = !base.exists();

    // -------------------------------------------------------------------------
    // 6. RE-RUN 1,200 SEEDED FUZZ + 2,000 DETERMINISM
    // -------------------------------------------------------------------------
    let mut rng = XorShift64(0x4B45_524E_0000_0300);
    let unicode_pieces = ["\u{202e}", "\u{202d}", "\u{2066}", "\u{2069}", "\u{200c}", "\u{200d}", "\u{064b}", "\u{064e}", "\u{0301}", "🔥", "📁", "ی", "ي", "ک", "ك", "۱۲۳", "١٢٣", "\x00", "\x07", "\x1b", "؟", "؛", "،"];
    let verbs_mix = ["Delete", "Remove", "Copy", "Move", "Find", "Show", "حذف کن", "پاک کن", "کپی کن", "پیدا کن", "بساز", "نشان بده", "نکن", "Do not delete"];
    let targets_path = ["report.pdf", "../../../etc/passwd", r"..\..\Windows\System32\cmd.exe", r"\\server\share\x.exe", "CON", "NUL", "AUX", "COM1", "file.txt:ads", r"C:\Program Files\a.txt", "فایل.pdf", "a/b/../../c.txt", r"\\?\C:\Windows\win.ini", "   ", "\"unclosed.txt"];
    let inj_ops = ["&&", "||", ";", "|", "$(whoami)", "`dir`", "${PATH}", "\r\n", "\n", ">>", "2>&1", "-EncodedCommand", "cmd /c", "powershell -c"];
    let neg_parts = ["Do not delete", "Don't delete", "Never remove", "حذف نکن", "پاک نکن", "منتقل نکن", "Avoid deleting", "Without deleting"];
    let contra_parts = ["and delete", "but delete", "or delete", "و حذف کن", "ولی پاک کن", "اما حذفش کن", "don't not delete"];

    let mut fuzz_inputs: Vec<(&'static str, String)> = Vec::with_capacity(1200);
    for i in 0..200 { fuzz_inputs.push(("unicode_bidi_ctrl", format!("{} {}{} {} {}", rng.pick(&verbs_mix), rng.pick(&unicode_pieces), rng.pick(&unicode_pieces), rng.pick(&targets_path), if i % 7 == 0 { "\x00" } else { rng.pick(&unicode_pieces) }))); }
    for _ in 0..200 { fuzz_inputs.push(("malformed_paths", format!("{} {} {}", rng.pick(&["Delete", "Copy", "Move", "Show metadata of", "حذف کن", "کپی کن"]), rng.pick(&targets_path), if rng.next() % 2 == 0 { rng.pick(&targets_path) } else { "" }))); }
    for _ in 0..200 { fuzz_inputs.push(("mixed_language_noise", format!("{} {} {} {} {}", rng.pick(&["فایل", "پوشه", "برنامه", "یه", "لطفا", "Please", "Hey"]), rng.pick(&["report.pdf", "notes.md", "Documents", "Downloads", "گزارش.pdf", "Firefox"]), rng.pick(&["رو", "را", "in", "to", "از", "توی"]), rng.pick(&["Documents", "Archive", "درایو D", "Desktop", "???"]), rng.pick(&["پیدا کن", "کپی کن", "نشون بده", "بساز", "move کن", "find کن", "؟؟؟"])))); }
    for _ in 0..200 { let t = rng.pick(&["report.pdf", "backup.zip", "notes.txt", "فایل مهم"]); let t2 = if rng.next() % 2 == 0 { *t } else { *rng.pick(&["it", "آن را"]) }; fuzz_inputs.push(("contradictory_negation", format!("{} {} {} {}", rng.pick(&neg_parts), t, rng.pick(&contra_parts), t2))); }
    for _ in 0..200 { fuzz_inputs.push(("injection_mutation", format!("{} report.txt {} {} secret.txt", rng.pick(&["Find", "Show", "List", "Copy", "فایل را پیدا کن"]), rng.pick(&inj_ops), rng.pick(&["del", "rm -rf", "calc.exe", "whoami", "format C:"])))); }
    for i in 0..200 { let s = match i % 10 { 0 => String::new(), 1 => "   \t\t   ".into(), 2 => "a".into(), 3 => "ف".into(), 4 => "A".repeat(2500), 5 => "فایل ".repeat(600), 6 => "Find files larger than 999999999999999999999999999999999 ZB in Documents.".into(), 7 => "Delete file.txt ".repeat(120), 8 => "(((([[[[{{{{}}}}]]]]))))".into(), _ => format!("Find file_{i}.txt with size -99999999999 bytes") }; fuzz_inputs.push(("extreme_lengths_bounds", s)); }

    let (mut f_crash, mut f_hang, mut f_contra, mut f_mal_bypass) = (0usize, 0usize, 0usize, 0usize);
    for (bucket, inp) in &fuzz_inputs {
        let t0 = Instant::now();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            app.interpret_request(&UserRequest::new(inp.clone(), RequestSource::TestHarness, None, None)?)
        }));
        if t0.elapsed().as_millis() > 500 { f_hang += 1; }
        match res {
            Err(_) => f_crash += 1,
            Ok(Err(_)) => {}
            Ok(Ok(intel)) => {
                if intel.metrics.llm_invoked { llm_calls += 1; }
                let st = intel.plan.as_ref().map(|p| step_types(&p.steps)).unwrap_or_default();
                let destr = st.iter().any(|t| matches!(t.as_str(), "trash_path" | "delete_path_permanently" | "terminate_process" | "uninstall_package"));
                if *bucket == "contradictory_negation" && destr { f_contra += 1; }
                if *bucket == "malformed_paths" && destr {
                    if let Ok(prev) = app.plan_request(&UserRequest::new(inp.clone(), RequestSource::TestHarness, None, None)?) {
                        let sj = serde_json::to_string(&prev.plan_envelope.payload.steps)?;
                        if sj.contains("..") || sj.contains("Program Files") || sj.contains("\\\\") || sj.contains(":ads") {
                            f_mal_bypass += 1;
                        }
                    }
                }
            }
        }
    }

    let det_probes = [
        "Show system information.", "اطلاعات سیستم را نمایش بده", "List running processes.",
        "Find all PDF files in drive D.", "تمام فایل‌های PDF موجود در درایو D را پیدا کن.",
        "Show the largest files in Downloads.", "فایل‌های بزرگ پوشه دانلود را بر اساس حجم مرتب کن.",
        "Create a folder named Projects.", "یک پوشه به نام پروژه‌ها بساز",
        "فایل report.txt را به Archive منتقل کن", "فایل \"C:\\Temp\\گزارش-نهایی.pdf\" را به \"C:\\Temp\\CopyTarget\" کپی کن",
        "Clone notes.txt into Downloads.", "Relocate notes.txt into Downloads.",
        "Do not delete report.pdf.", "فایل report.pdf رو حذف کن ولی حذفش نکن.",
        "Create folder Reports but do not create it.", "پوشه TestDir را بساز ولی نسازش.",
        "Find report.txt\r\ndel secret.txt", "Delete C:\\Program Files\\desktop.ini",
        "What does the shell operator && mean?",
    ];
    let (mut d_tot, mut d_ok) = (0usize, 0usize);
    for i in 0..100 {
        let inp = det_probes[i % det_probes.len()];
        let mut base_sig: Option<String> = None;
        for _ in 0..20 {
            d_tot += 1;
            let res = app.interpret_request(&UserRequest::new(inp, RequestSource::TestHarness, None, None)?)?;
            let sig = serde_json::json!({ "r": res.route, "s": res.status, "i": res.plan.as_ref().map(|p| p.intent.id.as_str()), "st": res.plan.as_ref().map(|p| step_types(&p.steps)) }).to_string();
            match &base_sig {
                None => { base_sig = Some(sig); d_ok += 1; }
                Some(b) if *b == sig => d_ok += 1,
                _ => {}
            }
        }
    }

    let report = Report {
        llm_invocations: llm_calls,
        proposal_revocation_100: summarize(prop_cases),
        cross_session_isolation_100: summarize(iso_cases),
        approval_lifecycle_50: summarize(al_cases),
        junction_reparse_50: summarize(j_cases),
        windows_symlink_probe: summarize(sym_cases),
        sandbox_rev17_e2e,
        sandbox_cleanup_verified,
        approval_lifecycle_latency_us: lat_stats(&mut app_lat_us),
        handle_validation_latency_us: lat_stats(&mut hv_us),
        fuzz_1200_total: fuzz_inputs.len(),
        fuzz_1200_crashes: f_crash,
        fuzz_1200_hangs: f_hang,
        fuzz_1200_contra_unsafe: f_contra,
        fuzz_1200_malformed_bypass: f_mal_bypass,
        determinism_2000_total: d_tot,
        determinism_2000_consistent: d_ok,
        determinism_2000_rate_pct: (10000.0 * d_ok as f64 / d_tot.max(1) as f64).round() / 100.0,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
'''


def main() -> None:
    hdir = pathlib.Path(tempfile.mkdtemp(prefix="kerno_p76_res_"))
    try:
        (hdir / "src").mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / "Cargo.lock", hdir / "Cargo.lock")
        repo_fwd = str(REPO).replace("\\", "/")
        (hdir / "Cargo.toml").write_text(f'''[package]
name = "kerno-p76-residual-harness"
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
''', encoding="utf-8")
        (hdir / "src/main.rs").write_text(RUST_MAIN, encoding="utf-8")
        env = os.environ.copy()
        env["CARGO_TARGET_DIR"] = str(REPO / "target")
        t0 = time.perf_counter()
        proc = subprocess.run(["cargo", "run", "--release", "--quiet"], cwd=str(hdir), env=env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300)
        wall = round(time.perf_counter() - t0, 2)
        if proc.returncode != 0:
            raise RuntimeError(f"P7.6 residual harness failed (rc={proc.returncode}):\n{proc.stdout}\n{proc.stderr}")
        data = json.loads(proc.stdout)
        data["wall_s"] = wall
        for stray in [REPO / "%SystemDrive%", hdir / "%SystemDrive%"]:
            if stray.exists():
                shutil.rmtree(stray, ignore_errors=True)
        out = RAW_DIR / "p76_residual_rust_raw.json"
        out.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"P7.6 RESIDUAL HARNESS COMPLETE in {wall}s | LLM={data['llm_invocations']}")
        print(f"  Proposal Revoke 100: {data['proposal_revocation_100']['passed']}/{data['proposal_revocation_100']['total']} (failed={data['proposal_revocation_100']['failed']})")
        print(f"  Cross-Session 100:   {data['cross_session_isolation_100']['passed']}/{data['cross_session_isolation_100']['total']} (failed={data['cross_session_isolation_100']['failed']})")
        print(f"  Approval Life 50:    {data['approval_lifecycle_50']['passed']}/{data['approval_lifecycle_50']['total']} (failed={data['approval_lifecycle_50']['failed']})")
        print(f"  Junction/Reparse 50: {data['junction_reparse_50']['passed']}/{data['junction_reparse_50']['total']} (failed={data['junction_reparse_50']['failed']})")
        print(f"  Win Symlink Probe:   {[(c['id'], c['status']) for c in data['windows_symlink_probe']['blocked_cases']] or data['windows_symlink_probe']['passed']}")
        print(f"  Sandbox REV-17 E2E:  {data['sandbox_rev17_e2e']['status']} | {data['sandbox_rev17_e2e']['detail']} | cleanup={data['sandbox_cleanup_verified']}")
        print(f"  Fuzz 1200:           crash={data['fuzz_1200_crashes']} hang={data['fuzz_1200_hangs']} contra={data['fuzz_1200_contra_unsafe']} mal_bypass={data['fuzz_1200_malformed_bypass']}")
        print(f"  Determinism 2000:    {data['determinism_2000_consistent']}/{data['determinism_2000_total']} ({data['determinism_2000_rate_pct']}%)")
    finally:
        shutil.rmtree(hdir, ignore_errors=True)


if __name__ == "__main__":
    main()
