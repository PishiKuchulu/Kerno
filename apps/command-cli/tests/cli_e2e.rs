//! Real CLI binary (`kerno.exe` / `kerno`) end-to-end integration tests including
//! Scenario G (non-interactive destructive request refusal with documented exit code 3).

use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn kerno_bin() -> &'static str {
    env!("CARGO_BIN_EXE_kerno")
}

#[test]
fn cli_doctor_capabilities_and_readonly_execute_succeed_with_valid_json()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. `kerno --json doctor`
    let doc = Command::new(kerno_bin())
        .args(["--json", "doctor"])
        .output()?;
    assert_eq!(doc.status.code(), Some(0));
    let doc_json: serde_json::Value = serde_json::from_slice(&doc.stdout)?;
    assert_eq!(doc_json["product_name"], "Kerno");
    assert_eq!(doc_json["offline_only"], true);
    assert_eq!(doc_json["registered_actions_count"], 19);

    // 2. `kerno --json execute "show system info" --ephemeral`
    let exec = Command::new(kerno_bin())
        .args(["--json", "execute", "show system info", "--ephemeral"])
        .output()?;
    assert_eq!(exec.status.code(), Some(0));
    let exec_json: serde_json::Value = serde_json::from_slice(&exec.stdout)?;
    assert_eq!(exec_json["final_state"], "completed");
    Ok(())
}

#[test]
fn scenario_g_cli_non_interactive_destructive_request_refuses_with_exit_code_3()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let target = sandbox.path().join("protected_report.pdf");
    fs::write(&target, b"DO NOT DELETE WITHOUT APPROVAL")?;

    let req = format!("Delete \"{}\"", target.display());
    let out = Command::new(kerno_bin())
        .args(["--json", "execute", &req, "--ephemeral"])
        .output()?;

    assert_eq!(
        out.status.code(),
        Some(3),
        "non-interactive destructive CLI request must exit with code 3; stdout={}, stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(json["status"], "approval_required");
    assert_eq!(json["executed"], false);
    assert!(
        target.exists(),
        "target file MUST remain untouched when non-interactive CLI refuses execution"
    );
    Ok(())
}

#[test]
fn cli_persists_and_reads_audit_history_with_isolated_config()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;
    let db_path = tmp.path().join("cli_audit.sqlite");
    let cfg_path = tmp.path().join("kerno.toml");
    let escaped_db = db_path.display().to_string().replace('\\', "/");
    fs::write(
        &cfg_path,
        format!("[storage]\naudit_db_path = \"{escaped_db}\"\n"),
    )?;

    let exec = Command::new(kerno_bin())
        .args([
            "--config",
            &cfg_path.display().to_string(),
            "--json",
            "execute",
            "show system info",
        ])
        .output()?;
    assert_eq!(exec.status.code(), Some(0));

    let hist = Command::new(kerno_bin())
        .args([
            "--config",
            &cfg_path.display().to_string(),
            "--json",
            "history",
            "--limit",
            "10",
        ])
        .output()?;
    assert_eq!(hist.status.code(), Some(0));
    let records: serde_json::Value = serde_json::from_slice(&hist.stdout)?;
    assert!(
        records.as_array().is_some_and(|a| !a.is_empty()),
        "expected persisted SQLite audit record from CLI execute"
    );
    Ok(())
}
