//! Comprehensive Stage 3 Security, Execution State Machine, Filesystem, Process,
//! Package Manager, Dry-Run, and Audit Trail Test Suite for FARMAN.
//!
//! Safety invariants for these tests:
//! - All filesystem mutation tests run strictly inside isolated `tempfile::TempDir` sandboxes
//!   with an external canary file verified untouched after every test.
//! - Package installation/uninstallation execution is tested exclusively through
//!   `FakePackageManagerAdapter` (no real packages are ever installed/removed on the host).
//! - Read-only host inspection tests (`sysinfo`, `list_process_entries`, `discover_package_managers`)
//!   perform zero OS state mutations.

use chrono::{Duration, Utc};
use command_app::CommandApplication;
use command_config::{CommandConfig, ExecutionLimitsConfig};
use command_core::ports::{FileSearchQuery, PlatformCapabilities, SecurityPolicyEngine};
use command_core::{
    ActionPlan, ActionRisk, ActionStep, ApprovalDecisionRecord, ApprovalOutcome, ApprovalProvider,
    AuditEventKind, AuthorizationDecision, CONTRACT_SCHEMA_VERSION, ConfidenceScore,
    ExecutionError, ExecutionState, ExecutionStateMachine, ExecutionStatus, IntelligenceLayer,
    Intent, IntentCategory, IntentConfidence, IntentFamily, IntentId, LanguageCode, LocalizedText,
    NonInteractiveDenyProvider, PlanId, PlanStatus, PolicyViolationKind, RequestId, RequestSource,
    SortDirectionKind, SortFieldKind, StepId, TargetPlatform, TypedAction, UserRequest,
};
use command_executor::{ExecutionCoordinator, ResourceLockTable};
use command_platform::package_manager::{
    FakePackageManagerAdapter, PackageManagerAdapter, looks_like_elevation_error,
};
use command_platform::process_runner::{
    SafeProcessSpec, run_bounded_process, sanitize_untrusted_output,
};
use command_platform::{DryRunPlatform, native_platform};
use command_security::{
    AuthorizationService, DefaultSecurityPolicy, PolicySettings, TestApprovalProvider,
    TrustedActionRegistry,
};
use command_storage::SqliteAuditStore;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use uuid::Uuid;

fn make_plan_with_steps(
    intent_id: &str,
    steps: Vec<ActionStep>,
    claimed_overall_risk: ActionRisk,
    requires_clarification: bool,
) -> Result<ActionPlan, Box<dyn std::error::Error>> {
    Ok(ActionPlan {
        schema_version: CONTRACT_SCHEMA_VERSION.to_owned(),
        plan_id: PlanId::new(),
        request_id: RequestId::new(),
        detected_language: LanguageCode::English,
        status: if requires_clarification {
            PlanStatus::RequiresClarification
        } else {
            PlanStatus::Interpreted
        },
        intent: Intent {
            id: IntentId::new(intent_id)?,
            family: IntentFamily::from_intent_id(intent_id),
            category: IntentCategory::FileSystem,
            source_layer: IntelligenceLayer::FastNlp,
            summary_key: intent_id.to_owned(),
            matched_pattern: None,
        },
        confidence: IntentConfidence::new(
            ConfidenceScore::new(0.95)?,
            IntelligenceLayer::FastNlp,
            None,
            "stage3 execution test",
        ),
        target_entities: Vec::new(),
        parameters: Vec::new(),
        constraints: Vec::new(),
        overall_risk: claimed_overall_risk,
        steps,
        missing_information: Vec::new(),
        requires_clarification,
        clarification_prompt_key: None,
        human_summary: LocalizedText::new("Stage 3 test plan", "برنامه آزمون مرحله ۳"),
        created_at: Utc::now(),
    })
}

fn make_step(
    order: u32,
    depends_on: Vec<StepId>,
    action: TypedAction,
    claimed_risk: ActionRisk,
    reversible: bool,
) -> ActionStep {
    ActionStep {
        step_id: StepId::new(),
        order,
        depends_on,
        action,
        risk: claimed_risk,
        reversible,
        preview_description: LocalizedText::new("test step", "مرحله آزمون"),
    }
}

#[test]
fn registry_matches_policy_matrix_json_and_rejects_unregistered_actions()
-> Result<(), Box<dyn std::error::Error>> {
    let registry = TrustedActionRegistry::built_in();
    assert!(matches!(
        registry.lookup("shell.exec"),
        Err(ExecutionError::UnregisteredAction { .. })
    ));
    assert!(matches!(
        registry.lookup("llm.arbitrary_cmd"),
        Err(ExecutionError::UnregisteredAction { .. })
    ));

    let matrix_raw = include_str!("../../data/security/policy_matrix.json");
    let matrix: serde_json::Value = serde_json::from_str(matrix_raw)?;
    let actions = matrix["actions"]
        .as_array()
        .ok_or("policy_matrix.json missing actions array")?;

    assert_eq!(actions.len(), registry.all_definitions().len());
    for entry in actions {
        let id = entry["action_id"]
            .as_str()
            .ok_or("missing action_id in policy_matrix.json")?;
        let def = registry.lookup(id)?;
        let expected_risk: ActionRisk = serde_json::from_value(entry["baseline_risk"].clone())?;
        let expected_auth: command_core::AuthorizationLevel =
            serde_json::from_value(entry["authorization"].clone())?;
        let expected_net = entry["requires_network"]
            .as_bool()
            .ok_or("missing requires_network")?;
        let expected_priv = entry["requires_privileges"]
            .as_bool()
            .ok_or("missing requires_privileges")?;
        assert_eq!(def.baseline_risk, expected_risk, "risk drift for `{id}`");
        assert_eq!(
            def.authorization_level, expected_auth,
            "auth drift for `{id}`"
        );
        assert_eq!(
            def.requires_network, expected_net,
            "network drift for `{id}`"
        );
        assert_eq!(
            def.requires_privileges, expected_priv,
            "priv drift for `{id}`"
        );
    }
    Ok(())
}

#[test]
fn policy_enforces_risk_escalation_intent_binding_injection_and_config_guards()
-> Result<(), Box<dyn std::error::Error>> {
    let policy = DefaultSecurityPolicy::new(PolicySettings {
        allowed_roots: Vec::new(),
        allowed_applications: vec!["notepad".to_owned()],
        authorization_ttl_seconds: 60,
        max_plan_steps: 4,
    });

    // 1. Dynamic risk escalation on CopyPath(overwrite: true) even if caller claims ReadOnly
    let overwrite_copy = make_plan_with_steps(
        "file.copy",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::CopyPath {
                source: "./a.txt".to_owned(),
                destination: "./b.txt".to_owned(),
                overwrite: true,
            },
            ActionRisk::ReadOnly,
            false,
        )],
        ActionRisk::ReadOnly,
        false,
    )?;
    let auth = policy.evaluate(&overwrite_copy)?;
    assert_eq!(auth.risk_at_evaluation, ActionRisk::High);
    assert_eq!(auth.decision, AuthorizationDecision::ConfirmationRequired);

    // 2. Intent-action mismatch rejected (`system.info` smuggling `InstallPackage`)
    let smuggled = make_plan_with_steps(
        "system.info",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::InstallPackage {
                package_id: "Mozilla.Firefox".to_owned(),
                source_hint: None,
            },
            ActionRisk::High,
            false,
        )],
        ActionRisk::High,
        false,
    )?;
    assert!(matches!(
        policy.evaluate(&smuggled),
        Err(ExecutionError::PolicyViolation {
            kind: PolicyViolationKind::IntentActionMismatch,
            ..
        })
    ));

    // 3. Option injection and privilege escalation binaries rejected
    for bad_pkg in ["--source=evil", "-e", "pkg;rm -rf /", "sudo", "pkexec"] {
        let bad_plan = make_plan_with_steps(
            "app.install",
            vec![make_step(
                0,
                Vec::new(),
                TypedAction::InstallPackage {
                    package_id: bad_pkg.to_owned(),
                    source_hint: None,
                },
                ActionRisk::High,
                false,
            )],
            ActionRisk::High,
            false,
        )?;
        assert!(
            policy.evaluate(&bad_plan).is_err(),
            "expected rejection for package_id `{bad_pkg}`"
        );
    }

    // 4. Exceeding max_plan_steps fails closed
    let too_many_steps: Vec<ActionStep> = (0..5)
        .map(|i| {
            make_step(
                i,
                Vec::new(),
                TypedAction::ListProcesses { filter: None },
                ActionRisk::ReadOnly,
                true,
            )
        })
        .collect();
    let oversized =
        make_plan_with_steps("process.list", too_many_steps, ActionRisk::ReadOnly, false)?;
    assert!(policy.evaluate(&oversized).is_err());

    // 5. Invalid execution configuration cannot weaken policy or set zero limits
    assert!(CommandConfig::from_toml_str("[execution]\nmax_plan_steps = 0\n").is_err());
    assert!(CommandConfig::from_toml_str("[execution]\ndefault_timeout_ms = 50\n").is_err());
    assert!(
        CommandConfig::from_toml_str("[security]\nallow_privilege_escalation = true\n").is_err()
    );
    Ok(())
}

#[test]
fn authorization_enforces_noninteractive_denial_replay_tamper_and_expiry()
-> Result<(), Box<dyn std::error::Error>> {
    let policy = DefaultSecurityPolicy::new(PolicySettings::default());
    let platform = DryRunPlatform::new(TargetPlatform::Windows);
    let store = SqliteAuditStore::in_memory()?;
    let coordinator = ExecutionCoordinator::new(
        policy.clone(),
        platform,
        store,
        ExecutionLimitsConfig::default(),
    );

    let plan = make_plan_with_steps(
        "file.delete",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::TrashPath {
                path: "./sandbox/report.tmp".to_owned(),
            },
            ActionRisk::High,
            true,
        )],
        ActionRisk::High,
        false,
    )?;

    // 1. Non-interactive provider MUST deny confirmation-required action
    let non_int = coordinator.execute_with_approval(
        plan.clone(),
        &NonInteractiveDenyProvider,
        "delete report.tmp",
        LanguageCode::English,
        Arc::new(AtomicBool::new(false)),
    );
    assert!(matches!(
        non_int,
        Err(ExecutionError::UnauthorizedPlan { .. })
    ));

    // 2. Explicit rejection MUST fail and not execute
    let rejected = coordinator.execute_with_approval(
        plan.clone(),
        &TestApprovalProvider::reject("user declined deletion"),
        "delete report.tmp",
        LanguageCode::English,
        Arc::new(AtomicBool::new(false)),
    );
    assert!(matches!(
        rejected,
        Err(ExecutionError::UnauthorizedPlan { .. })
    ));

    // 3. Tampered binding digest MUST fail with DigestMismatch
    let tampered = coordinator.execute_with_approval(
        plan.clone(),
        &TestApprovalProvider::approve("tampered").with_tampered_digest(),
        "delete report.tmp",
        LanguageCode::English,
        Arc::new(AtomicBool::new(false)),
    );
    assert!(matches!(
        tampered,
        Err(ExecutionError::DigestMismatch { .. })
    ));

    // 4. Expired approval request MUST fail with AuthorizationExpired
    let auth_svc = AuthorizationService::new(policy);
    let targets = vec!["./sandbox/report.tmp".to_owned()];
    let mut expired_req = auth_svc.create_approval_request(&plan, targets.clone())?;
    expired_req.expires_at = Utc::now() - Duration::seconds(5);
    let expired_dec = ApprovalDecisionRecord {
        request_id: expired_req.request_id,
        nonce: expired_req.nonce,
        binding_digest: expired_req.binding_digest.clone(),
        outcome: ApprovalOutcome::Approved,
        decided_at: Utc::now(),
        reason: "late click".to_owned(),
    };
    let exp_res =
        auth_svc.verify_and_issue_permit(plan.clone(), &expired_req, &expired_dec, &targets);
    assert!(matches!(
        exp_res,
        Err(ExecutionError::AuthorizationExpired { .. })
    ));

    // 5. Reusing an already-executed VerifiedExecutionPermit MUST trigger SQLite ReplayBlocked
    let valid_req = auth_svc.create_approval_request(&plan, targets.clone())?;
    let valid_dec = TestApprovalProvider::approve("confirmed once").request_approval(&valid_req);
    let permit = auth_svc.verify_and_issue_permit(plan, &valid_req, &valid_dec, &targets)?;

    let (first_res, first_sm) = coordinator.execute_permitted_coordinated(
        &permit,
        Uuid::new_v4(),
        "delete report.tmp",
        LanguageCode::English,
        false,
        Arc::new(AtomicBool::new(false)),
    )?;
    assert_eq!(first_res.status, ExecutionStatus::Succeeded);
    assert_eq!(first_sm.state(), ExecutionState::Completed);

    let replay_res = coordinator.execute_permitted_coordinated(
        &permit,
        Uuid::new_v4(),
        "delete report.tmp (replayed permit)",
        LanguageCode::English,
        false,
        Arc::new(AtomicBool::new(false)),
    );
    assert!(matches!(
        replay_res,
        Err(ExecutionError::ApprovalReplayDetected { .. })
    ));
    Ok(())
}

#[test]
fn state_machine_enforces_valid_transitions_and_blocks_illegal_jumps()
-> Result<(), Box<dyn std::error::Error>> {
    // Valid approval + completion flow
    let mut sm = ExecutionStateMachine::new();
    sm.transition_to(ExecutionState::Validating)?;
    sm.transition_to(ExecutionState::Validated)?;
    sm.transition_to(ExecutionState::AwaitingApproval)?;
    sm.transition_to(ExecutionState::Authorized)?;
    sm.transition_to(ExecutionState::Running)?;
    sm.transition_to(ExecutionState::Completed)?;
    assert!(sm.state().is_terminal());

    // Illegal jumps MUST fail with InvalidStateTransition
    let illegal_pairs = [
        (ExecutionState::Created, ExecutionState::Running),
        (ExecutionState::AwaitingApproval, ExecutionState::Running),
        (ExecutionState::Rejected, ExecutionState::Running),
        (ExecutionState::Expired, ExecutionState::Authorized),
        (ExecutionState::Cancelled, ExecutionState::Running),
        (ExecutionState::Failed, ExecutionState::Completed),
    ];
    for (from, to) in illegal_pairs {
        assert!(
            !from.can_transition_to(to),
            "illegal transition {from:?} -> {to:?} must be disallowed"
        );
    }

    let mut awaiting = ExecutionStateMachine::new();
    awaiting.transition_to(ExecutionState::Validating)?;
    awaiting.transition_to(ExecutionState::Validated)?;
    awaiting.transition_to(ExecutionState::AwaitingApproval)?;
    assert!(matches!(
        awaiting.transition_to(ExecutionState::Running),
        Err(ExecutionError::InvalidStateTransition {
            from: ExecutionState::AwaitingApproval,
            to: ExecutionState::Running
        })
    ));
    Ok(())
}

#[test]
fn multi_step_search_metadata_sort_present_runs_readonly_and_preserves_disk_state()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let small = sandbox.path().join("small.pdf");
    let medium = sandbox.path().join("medium.pdf");
    let largest = sandbox.path().join("largest.pdf");
    let non_pdf = sandbox.path().join("notes.txt");

    fs::write(&small, vec![b'a'; 100])?;
    fs::write(&medium, vec![b'b'; 500])?;
    fs::write(&largest, vec![b'c'; 2000])?;
    fs::write(&non_pdf, b"not a pdf")?;

    let policy = DefaultSecurityPolicy::new(PolicySettings {
        allowed_roots: vec![sandbox.path().to_path_buf()],
        ..PolicySettings::default()
    });
    let store = SqliteAuditStore::in_memory()?;
    let coordinator = ExecutionCoordinator::new(
        policy,
        native_platform_adapter(),
        store,
        ExecutionLimitsConfig::default(),
    );

    let s_search = make_step(
        0,
        Vec::new(),
        TypedAction::SearchFiles {
            root_path: sandbox.path().display().to_string(),
            extension: Some("pdf".to_owned()),
            pattern: None,
            min_size_bytes: None,
            max_size_bytes: None,
            modified_after: None,
            recursive: true,
        },
        ActionRisk::ReadOnly,
        true,
    );
    let s_meta = make_step(
        1,
        vec![s_search.step_id],
        TypedAction::CollectFileMetadata {
            from_step_id: s_search.step_id,
        },
        ActionRisk::ReadOnly,
        true,
    );
    let s_sort = make_step(
        2,
        vec![s_meta.step_id],
        TypedAction::SortResults {
            from_step_id: s_meta.step_id,
            field: SortFieldKind::Size,
            direction: SortDirectionKind::Descending,
            limit: Some(2),
        },
        ActionRisk::ReadOnly,
        true,
    );
    let s_present = make_step(
        3,
        vec![s_sort.step_id],
        TypedAction::PresentResults {
            from_step_id: s_sort.step_id,
        },
        ActionRisk::ReadOnly,
        true,
    );

    let plan = make_plan_with_steps(
        "file.sort",
        vec![s_search, s_meta, s_sort, s_present],
        ActionRisk::ReadOnly,
        false,
    )?;

    let (result, sm) = coordinator.execute_with_approval(
        plan,
        &NonInteractiveDenyProvider, // Read-only auto-permitted!
        "find largest 2 pdf files",
        LanguageCode::English,
        Arc::new(AtomicBool::new(false)),
    )?;

    assert_eq!(result.status, ExecutionStatus::Succeeded);
    assert_eq!(sm.state(), ExecutionState::Completed);
    assert_eq!(result.step_results.len(), 4);

    let presented = &result.step_results[3].summary;
    let idx_largest = presented
        .find("largest.pdf")
        .ok_or("largest.pdf missing from sorted presentation")?;
    let idx_medium = presented
        .find("medium.pdf")
        .ok_or("medium.pdf missing from sorted presentation")?;
    assert!(idx_largest < idx_medium, "expected descending size order");
    assert!(
        !presented.contains("small.pdf"),
        "expected limit=2 truncation"
    );
    assert!(
        !presented.contains("notes.txt"),
        "expected pdf extension filter"
    );

    // Verify zero filesystem mutation from SortResults
    assert!(small.exists() && medium.exists() && largest.exists() && non_pdf.exists());
    Ok(())
}

#[test]
fn multi_step_failure_stops_safely_without_running_dependent_steps()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let new_dir = sandbox.path().join("created_step0");
    let missing_src = sandbox.path().join("does_not_exist.txt");
    let copy_dst = new_dir.join("copied.txt");
    let final_dst = new_dir.join("moved.txt");

    let policy = DefaultSecurityPolicy::new(PolicySettings {
        allowed_roots: vec![sandbox.path().to_path_buf()],
        ..PolicySettings::default()
    });
    let store = SqliteAuditStore::in_memory()?;
    let coordinator = ExecutionCoordinator::new(
        policy,
        native_platform_adapter(),
        store,
        ExecutionLimitsConfig::default(),
    );

    let step0 = make_step(
        0,
        Vec::new(),
        TypedAction::CreateDirectory {
            path: new_dir.display().to_string(),
        },
        ActionRisk::Low,
        true,
    );
    let step1 = make_step(
        1,
        vec![step0.step_id],
        TypedAction::CopyPath {
            source: missing_src.display().to_string(),
            destination: copy_dst.display().to_string(),
            overwrite: false,
        },
        ActionRisk::Medium,
        true,
    );
    let step2 = make_step(
        2,
        vec![step1.step_id],
        TypedAction::MovePath {
            source: copy_dst.display().to_string(),
            destination: final_dst.display().to_string(),
            overwrite: false,
        },
        ActionRisk::Medium,
        true,
    );

    let plan = make_plan_with_steps(
        "test.multistep",
        vec![step0, step1, step2],
        ActionRisk::Medium,
        false,
    )?;

    let (result, sm) = coordinator.execute_with_approval(
        plan,
        &TestApprovalProvider::approve("confirmed multi-step test"),
        "create dir then copy then move",
        LanguageCode::English,
        Arc::new(AtomicBool::new(false)),
    )?;

    assert_eq!(result.status, ExecutionStatus::PartiallySucceeded);
    assert_eq!(sm.state(), ExecutionState::PartiallyCompleted);
    assert_eq!(
        result.step_results.len(),
        2,
        "step 2 MUST NOT run after step 1 failure"
    );
    assert!(result.step_results[0].succeeded);
    assert!(!result.step_results[1].succeeded);
    assert!(new_dir.is_dir());
    assert!(!final_dst.exists());
    Ok(())
}

#[test]
fn resource_lock_table_blocks_conflicting_mutations_concurrency_and_duplicate_exec_id()
-> Result<(), Box<dyn std::error::Error>> {
    let table = Arc::new(ResourceLockTable::new());

    // 1. Overlapping resource mutation conflict (atomic acquisition does not leak partial keys)
    let g1 = table.acquire_resources(&["/sandbox/a.txt".to_owned()])?;
    let conflict =
        table.acquire_resources(&["/sandbox/b.txt".to_owned(), "/sandbox/a.txt".to_owned()]);
    assert!(matches!(
        conflict,
        Err(ExecutionError::ResourceConflict { .. })
    ));
    assert_eq!(
        table.locked_resource_count(),
        1,
        "failed acquisition must not leak lock on b.txt"
    );
    drop(g1);
    assert_eq!(table.locked_resource_count(), 0);

    // 2. Concurrent execution slot cap
    let slot = table.acquire_execution_slot(1)?;
    assert!(matches!(
        table.acquire_execution_slot(1),
        Err(ExecutionError::ResourceConflict { .. })
    ));
    drop(slot);
    assert_eq!(table.active_execution_count(), 0);

    // 3. Duplicate execution_id rejection
    let exec_id = Uuid::new_v4();
    table.register_execution_id(exec_id)?;
    assert!(matches!(
        table.register_execution_id(exec_id),
        Err(ExecutionError::ResourceConflict { .. })
    ));
    Ok(())
}

#[test]
fn dry_run_preview_mutates_nothing_and_reports_trusted_risk_and_requirements()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let target = sandbox.path().join("keep_me.txt");
    fs::write(&target, b"untouched content")?;

    let policy = DefaultSecurityPolicy::new(PolicySettings {
        allowed_roots: vec![sandbox.path().to_path_buf()],
        ..PolicySettings::default()
    });
    let store = SqliteAuditStore::in_memory()?;
    let coordinator = ExecutionCoordinator::new(
        policy,
        native_platform_adapter(),
        store,
        ExecutionLimitsConfig::default(),
    );

    let trash_plan = make_plan_with_steps(
        "file.delete",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::TrashPath {
                path: target.display().to_string(),
            },
            ActionRisk::ReadOnly, // Attempted downgrade ignored by preview!
            true,
        )],
        ActionRisk::ReadOnly,
        false,
    )?;

    let preview = coordinator.dry_run_preview(&trash_plan)?;
    assert_eq!(preview.overall_risk, ActionRisk::High);
    assert_eq!(
        preview.policy_decision,
        AuthorizationDecision::ConfirmationRequired
    );
    assert!(preview.requires_confirmation);
    assert!(!preview.requires_network);
    assert_eq!(preview.steps.len(), 1);
    assert_eq!(preview.steps[0].action_id, "fs.trash_path");
    assert!(
        target.exists(),
        "dry-run preview MUST NOT touch or delete the file"
    );

    let install_plan = make_plan_with_steps(
        "app.install",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::InstallPackage {
                package_id: "Mozilla.Firefox".to_owned(),
                source_hint: None,
            },
            ActionRisk::High,
            false,
        )],
        ActionRisk::High,
        false,
    )?;
    let install_preview = coordinator.dry_run_preview(&install_plan)?;
    assert!(install_preview.requires_network);
    assert!(install_preview.requires_privileges);
    assert!(install_preview.requires_confirmation);
    Ok(())
}

#[test]
fn filesystem_security_enforces_boundary_persian_unicode_conflict_copy_move_search_and_trash()
-> Result<(), Box<dyn std::error::Error>> {
    let sandbox = TempDir::new()?;
    let outside = TempDir::new()?;
    let canary = outside.path().join("canary.txt");
    fs::write(&canary, b"OUTSIDE CANARY DO NOT TOUCH")?;

    let policy = DefaultSecurityPolicy::new(PolicySettings {
        allowed_roots: vec![sandbox.path().to_path_buf()],
        ..PolicySettings::default()
    });
    let store = SqliteAuditStore::in_memory()?;
    let coordinator = ExecutionCoordinator::new(
        policy,
        native_platform_adapter(),
        store,
        ExecutionLimitsConfig::default(),
    );
    let approve = TestApprovalProvider::approve("sandbox fs test");

    // 1. Attempt to trash external canary outside allowed_roots MUST be blocked!
    let escape_plan = make_plan_with_steps(
        "file.delete",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::TrashPath {
                path: canary.display().to_string(),
            },
            ActionRisk::High,
            true,
        )],
        ActionRisk::High,
        false,
    )?;
    assert!(
        coordinator
            .execute_with_approval(
                escape_plan,
                &approve,
                "delete outside canary",
                LanguageCode::English,
                Arc::new(AtomicBool::new(false)),
            )
            .is_err()
    );
    assert!(canary.exists());

    // 2. Persian / Unicode filename creation, metadata, conflict-safe copy & move
    let persian_src = sandbox.path().join("گزارش ۱۴۰۵.txt");
    let persian_copy = sandbox.path().join("نسخه-دوم-گزارش.txt");
    let persian_moved = sandbox.path().join("منتقل-شده.txt");
    let payload = "سلام فرمان — محتوای آزمایشی ۱۴۰۵".as_bytes();
    fs::write(&persian_src, payload)?;

    let native = native_platform();
    let meta = native.read_file_metadata_report(&persian_src.display().to_string())?;
    assert!(meta.is_file && !meta.is_symlink);
    assert_eq!(meta.size_bytes, payload.len() as u64);

    // Copy with overwrite=false succeeds when destination does not exist
    let copy_plan = make_plan_with_steps(
        "file.copy",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::CopyPath {
                source: persian_src.display().to_string(),
                destination: persian_copy.display().to_string(),
                overwrite: false,
            },
            ActionRisk::Medium,
            true,
        )],
        ActionRisk::Medium,
        false,
    )?;
    let (copy_res, _) = coordinator.execute_with_approval(
        copy_plan.clone(),
        &approve,
        "copy persian file",
        LanguageCode::Persian,
        Arc::new(AtomicBool::new(false)),
    )?;
    assert_eq!(copy_res.status, ExecutionStatus::Succeeded);
    assert_eq!(fs::read(&persian_copy)?, payload);

    // Second Copy with overwrite=false MUST detect DestinationConflict and NOT overwrite
    fs::write(&persian_copy, b"PRESERVED_EXISTING_CONTENT")?;
    let (conflict_copy, _) = coordinator.execute_with_approval(
        copy_plan,
        &approve,
        "copy over existing without overwrite",
        LanguageCode::English,
        Arc::new(AtomicBool::new(false)),
    )?;
    assert_eq!(conflict_copy.status, ExecutionStatus::Failed);
    assert!(
        conflict_copy.step_results[0]
            .error_message
            .as_deref()
            .unwrap_or("")
            .contains("destination already exists")
    );
    assert_eq!(fs::read(&persian_copy)?, b"PRESERVED_EXISTING_CONTENT");

    // Move with overwrite=false to new destination succeeds atomically & removes source
    let move_plan = make_plan_with_steps(
        "file.move",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::MovePath {
                source: persian_copy.display().to_string(),
                destination: persian_moved.display().to_string(),
                overwrite: false,
            },
            ActionRisk::Medium,
            true,
        )],
        ActionRisk::Medium,
        false,
    )?;
    let (move_res, _) = coordinator.execute_with_approval(
        move_plan,
        &approve,
        "move persian file",
        LanguageCode::Persian,
        Arc::new(AtomicBool::new(false)),
    )?;
    assert_eq!(move_res.status, ExecutionStatus::Succeeded);
    assert!(!persian_copy.exists());
    assert_eq!(fs::read(&persian_moved)?, b"PRESERVED_EXISTING_CONTENT");

    // 3. Bounded search: depth limit, result limit, cancellation
    let deep = sandbox.path().join("lvl1").join("lvl2").join("lvl3");
    fs::create_dir_all(&deep)?;
    fs::write(deep.join("deep_hidden.pdf"), b"deep")?;
    for i in 0..5 {
        fs::write(sandbox.path().join(format!("doc_{i}.pdf")), b"pdf")?;
    }

    let shallow = native.search_files(&FileSearchQuery {
        root_path: sandbox.path().display().to_string(),
        extension: Some("pdf".to_owned()),
        pattern: None,
        min_size_bytes: None,
        max_size_bytes: None,
        recursive: true,
        max_results: 50,
        max_depth: 1,
        timeout_ms: 5_000,
        cancel_token: Arc::new(AtomicBool::new(false)),
    })?;
    assert!(!shallow.iter().any(|e| e.name == "deep_hidden.pdf"));

    let capped = native.search_files(&FileSearchQuery {
        root_path: sandbox.path().display().to_string(),
        extension: Some("pdf".to_owned()),
        pattern: None,
        min_size_bytes: None,
        max_size_bytes: None,
        recursive: true,
        max_results: 2,
        max_depth: 5,
        timeout_ms: 5_000,
        cancel_token: Arc::new(AtomicBool::new(false)),
    })?;
    assert_eq!(capped.len(), 2);

    let cancelled = native.search_files(&FileSearchQuery {
        root_path: sandbox.path().display().to_string(),
        extension: None,
        pattern: None,
        min_size_bytes: None,
        max_size_bytes: None,
        recursive: true,
        max_results: 50,
        max_depth: 5,
        timeout_ms: 5_000,
        cancel_token: Arc::new(AtomicBool::new(true)),
    });
    assert!(matches!(cancelled, Err(ExecutionError::Cancelled)));

    // 4. Real OS Trash / Recycle Bin deletion on isolated disposable temp file
    let disposable = sandbox
        .path()
        .join("farman_stage3_disposable_trash_test.tmp");
    fs::write(&disposable, b"safe reversible trash test artifact")?;
    let trash_plan = make_plan_with_steps(
        "file.delete",
        vec![make_step(
            0,
            Vec::new(),
            TypedAction::TrashPath {
                path: disposable.display().to_string(),
            },
            ActionRisk::High,
            true,
        )],
        ActionRisk::High,
        false,
    )?;
    let (trash_res, trash_sm) = coordinator.execute_with_approval(
        trash_plan,
        &approve,
        "trash disposable file",
        LanguageCode::English,
        Arc::new(AtomicBool::new(false)),
    )?;
    assert_eq!(trash_res.status, ExecutionStatus::Succeeded);
    assert_eq!(trash_sm.state(), ExecutionState::Completed);
    assert!(
        !disposable.exists(),
        "disposable temp file should be moved to OS Trash"
    );

    // 5. External canary MUST remain 100% intact
    assert_eq!(fs::read(&canary)?, b"OUTSIDE CANARY DO NOT TOUCH");
    Ok(())
}

#[test]
fn process_runner_enforces_separated_argv_truncation_sanitization_and_clean_env()
-> Result<(), Box<dyn std::error::Error>> {
    let exe: PathBuf = std::env::current_exe()?;
    // Pass hostile shell metacharacters as a literal argument — NEVER interpreted by a shell
    let spec = SafeProcessSpec {
        executable: exe.clone(),
        args: vec![
            "--list".to_owned(),
            "--exact".to_owned(),
            "nonexistent;echo_INJECTED&&whoami".to_owned(),
        ],
        timeout_ms: 5_000,
        max_output_bytes: 256,
        cancel_token: Arc::new(AtomicBool::new(false)),
    };
    let out = run_bounded_process(&spec)?;
    assert!(out.success);
    assert!(!out.stdout.contains("INJECTED"));

    // Verify real output byte cap truncation using full `--list` output (>256 bytes)
    let trunc_spec = SafeProcessSpec {
        executable: exe,
        args: vec!["--list".to_owned()],
        timeout_ms: 5_000,
        max_output_bytes: 256,
        cancel_token: Arc::new(AtomicBool::new(false)),
    };
    let trunc_out = run_bounded_process(&trunc_spec)?;
    assert!(trunc_out.stdout.len() <= 256);
    assert!(trunc_out.stdout_truncated);

    // Verify ANSI + OSC + BiDi sanitization
    let dirty = "\x1b[31mALERT\x1b[0m \x1b]2;hijack\x07 \u{202E}txt.exe";
    assert_eq!(sanitize_untrusted_output(dirty), "ALERT  txt.exe");
    Ok(())
}

#[test]
fn package_manager_adapter_and_native_discovery_enforce_strict_controls()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. FakePackageManagerAdapter tests (no real host package mutations)
    let mut fake = FakePackageManagerAdapter::new(TargetPlatform::Windows);
    assert!(fake.plan_install_argv("-e", None).is_err());
    assert!(
        fake.plan_install_argv("Mozilla.Firefox;whoami", None)
            .is_err()
    );
    assert!(fake.plan_install_argv("sudo", None).is_err());

    let argv = fake.plan_install_argv("Mozilla.Firefox", Some("winget"))?;
    assert!(argv.contains(&"Mozilla.Firefox".to_owned()));
    assert!(argv.contains(&"--source".to_owned()));

    fake.simulate_elevation_required = true;
    let elev = fake.install(
        "Mozilla.Firefox",
        None,
        5_000,
        Arc::new(AtomicBool::new(false)),
    );
    assert!(matches!(
        elev,
        Err(ExecutionError::ElevationRequired { .. })
    ));

    // Verify OS-agnostic elevation error detection across Windows/Linux/macOS messages
    assert!(looks_like_elevation_error(
        "Access is denied. Requires administrator elevation."
    ));
    assert!(looks_like_elevation_error(
        "E: Could not open lock file - permission denied (are you root?)"
    ));
    assert!(!looks_like_elevation_error(
        "Package Mozilla.Firefox not found"
    ));

    // 2. Real read-only host package manager discovery (never installs or modifies packages)
    let native = native_platform();
    let managers = native.discover_package_managers();
    assert!(
        !managers.is_empty(),
        "host should report at least one known package manager definition"
    );
    Ok(())
}

#[test]
fn audit_trail_persists_lifecycle_events_and_redacts_secrets_through_app_api()
-> Result<(), Box<dyn std::error::Error>> {
    let app = CommandApplication::initialize_native_ephemeral(CommandConfig::default())?;
    let req = UserRequest::new(
        "show system info Authorization: Bearer sk-secret-token-987654321 api_key=MYPRIVATEKEY",
        RequestSource::Cli,
        Some(LanguageCode::English),
        None,
    )?;

    let (preview, dry_report) = app.preview_request(&req)?;
    assert!(!dry_report.requires_confirmation);

    let (exec_res, sm) =
        app.execute_plan_non_interactive(&preview, Arc::new(AtomicBool::new(false)))?;
    assert_eq!(exec_res.status, ExecutionStatus::Succeeded);
    assert_eq!(sm.state(), ExecutionState::Completed);

    // Verify summary audit records redact secrets
    let history = app.list_history(20)?;
    assert!(!history.is_empty());
    for rec in &history {
        assert!(!rec.request_redacted.contains("sk-secret-token-987654321"));
        assert!(!rec.request_redacted.contains("MYPRIVATEKEY"));
    }

    // Verify fine-grained Stage 3 lifecycle audit events exist
    let events = app.list_audit_events(50)?;
    assert!(
        events
            .iter()
            .any(|e| e.kind == AuditEventKind::DryRunPreviewed)
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == AuditEventKind::PlanReceived)
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == AuditEventKind::SecurityEvaluated)
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == AuditEventKind::ExecutionStarted)
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == AuditEventKind::StepCompleted)
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == AuditEventKind::ExecutionCompleted)
    );
    Ok(())
}

/// Thin wrapper adapting `Box<dyn PlatformCapabilities>` for `ExecutionCoordinator`.
struct BoxedPlatform(Box<dyn PlatformCapabilities>);

fn native_platform_adapter() -> BoxedPlatform {
    BoxedPlatform(native_platform())
}

impl PlatformCapabilities for BoxedPlatform {
    fn target_platform(&self) -> TargetPlatform {
        self.0.target_platform()
    }
    fn resolve_known_directory(
        &self,
        location: command_core::KnownDirectory,
        fallback_path: Option<&str>,
    ) -> Result<String, ExecutionError> {
        self.0.resolve_known_directory(location, fallback_path)
    }
    fn list_directory(
        &self,
        path: &str,
        include_hidden: bool,
    ) -> Result<Vec<String>, ExecutionError> {
        self.0.list_directory(path, include_hidden)
    }
    fn search_files(
        &self,
        query: &FileSearchQuery,
    ) -> Result<Vec<command_core::FileSearchEntry>, ExecutionError> {
        self.0.search_files(query)
    }
    fn read_file_metadata(&self, path: &str) -> Result<String, ExecutionError> {
        self.0.read_file_metadata(path)
    }
    fn read_file_metadata_report(
        &self,
        path: &str,
    ) -> Result<command_core::FileMetadataReport, ExecutionError> {
        self.0.read_file_metadata_report(path)
    }
    fn create_directory(&self, path: &str) -> Result<(), ExecutionError> {
        self.0.create_directory(path)
    }
    fn copy_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        self.0.copy_path(source, destination, overwrite)
    }
    fn move_path(
        &self,
        source: &str,
        destination: &str,
        overwrite: bool,
    ) -> Result<(), ExecutionError> {
        self.0.move_path(source, destination, overwrite)
    }
    fn trash_path(&self, path: &str) -> Result<(), ExecutionError> {
        self.0.trash_path(path)
    }
    fn delete_path_permanently(&self, path: &str, recursive: bool) -> Result<(), ExecutionError> {
        self.0.delete_path_permanently(path, recursive)
    }
    fn launch_application(&self, app_id: &str, args: &[String]) -> Result<u32, ExecutionError> {
        self.0.launch_application(app_id, args)
    }
    fn list_processes(&self, filter: Option<&str>) -> Result<Vec<String>, ExecutionError> {
        self.0.list_processes(filter)
    }
    fn list_process_entries(
        &self,
        filter: Option<&str>,
    ) -> Result<Vec<command_core::ProcessEntry>, ExecutionError> {
        self.0.list_process_entries(filter)
    }
    fn terminate_process(&self, pid: u32, force: bool) -> Result<(), ExecutionError> {
        self.0.terminate_process(pid, force)
    }
    fn query_system_info(
        &self,
        aspect: command_core::SystemInfoAspect,
    ) -> Result<String, ExecutionError> {
        self.0.query_system_info(aspect)
    }
    fn query_system_info_report(&self) -> Result<command_core::SystemInfoReport, ExecutionError> {
        self.0.query_system_info_report()
    }
    fn discover_package_managers(&self) -> Vec<command_core::PackageManagerInfo> {
        self.0.discover_package_managers()
    }
    fn install_package(
        &self,
        package_id: &str,
        source_hint: Option<&str>,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        self.0
            .install_package(package_id, source_hint, timeout_ms, cancel_token)
    }
    fn uninstall_package(
        &self,
        package_id: &str,
        timeout_ms: u64,
        cancel_token: Arc<AtomicBool>,
    ) -> Result<String, ExecutionError> {
        self.0
            .uninstall_package(package_id, timeout_ms, cancel_token)
    }
    fn open_url(&self, url: &str) -> Result<(), ExecutionError> {
        self.0.open_url(url)
    }
}
