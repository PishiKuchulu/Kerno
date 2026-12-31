//! Permanent Phase 7.6 Residual Verification Regression Tests.
//!
//! Covers:
//! - `P75-REV-17`: Persian bare `به <Dest>` destination extraction during Move -> action-swap Copy
//!   correction with full old-proposal revocation and zero stale approval reuse.
//! - Negative guards verifying Persian idiomatic `به` phrases (`به نام`, `به اسم`, `به طور دائمی`,
//!   `از بزرگ به کوچک`) NEVER spuriously extract a destination folder.

use command_app::CommandApplication;
use command_config::CommandConfig;
use command_core::{EntityKind, PlanStatus, RequestSource, TypedAction, UserRequest};
use uuid::Uuid;

fn core_app() -> Result<CommandApplication, Box<dyn std::error::Error>> {
    let mut cfg = CommandConfig::default();
    cfg.intelligence.enable_local_llm_fallback = false;
    Ok(CommandApplication::initialize_ephemeral(cfg)?)
}

#[test]
fn p75_rev17_persian_be_destination_and_action_swap_revocation()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;
    let sid = Uuid::new_v4();

    // Turn 1: Move with bare Persian preposition `به Archive`
    let p1 = app.submit_proposal_in_session(
        sid,
        &UserRequest::new(
            "فایل report.txt را به Archive منتقل کن",
            RequestSource::DesktopGui,
            None,
            None,
        )?,
    )?;
    let plan1 = &p1.preview.plan_envelope.payload;
    assert_eq!(plan1.status, PlanStatus::Interpreted);
    assert_eq!(plan1.intent.id.as_str(), "file.move");
    assert!(matches!(
        plan1.steps.first().map(|s| &s.action),
        Some(TypedAction::MovePath {
            source,
            destination,
            ..
        }) if source == "report.txt" && destination == "./Archive"
    ));

    let old_dig = p1
        .approval_request
        .as_ref()
        .map(|r| r.binding_digest.as_str().to_owned());

    // Turn 2: Persian action-swap correction (`منتقلش نکن، کپی کن`)
    let p2 = app.submit_proposal_in_session(
        sid,
        &UserRequest::new(
            "اشتباه گفتم، منتقلش نکن، کپی کن",
            RequestSource::DesktopGui,
            None,
            None,
        )?,
    )?;
    let plan2 = &p2.preview.plan_envelope.payload;
    assert_eq!(plan2.status, PlanStatus::Interpreted);
    assert_eq!(plan2.intent.id.as_str(), "file.copy");
    assert!(matches!(
        plan2.steps.first().map(|s| &s.action),
        Some(TypedAction::CopyPath {
            source,
            destination,
            ..
        }) if source == "report.txt" && destination == "./Archive"
    ));

    // Old Move proposal MUST be revoked and impossible to approve/execute
    assert_ne!(p1.proposal_id, p2.proposal_id);
    assert!(
        app.approve_and_execute_proposal(p1.proposal_id, old_dig.as_deref())
            .is_err(),
        "P75-REV-17: old Move proposal must be revoked after Persian action-swap correction"
    );

    Ok(())
}

#[test]
fn persian_be_negative_idiom_guards_prevent_false_destinations()
-> Result<(), Box<dyn std::error::Error>> {
    let app = core_app()?;

    // 1. `به نام Projects` -> must extract Projects via named_directory, NOT `نام`
    let r1 = app.interpret_request(&UserRequest::new(
        "یک پوشه به نام Projects بساز",
        RequestSource::TestHarness,
        None,
        None,
    )?)?;
    let p1 = r1.plan.as_ref().ok_or("missing plan")?;
    assert!(
        !p1.target_entities
            .iter()
            .any(|e| e.kind == EntityKind::DirectoryPath && e.raw_value == "نام")
    );
    assert!(
        p1.target_entities
            .iter()
            .any(|e| e.kind == EntityKind::DirectoryPath && e.raw_value == "Projects")
    );

    // 2. `به اسم Archive` -> must NOT extract `اسم`
    let r2 = app.interpret_request(&UserRequest::new(
        "یه فولدر به اسم Archive بساز",
        RequestSource::TestHarness,
        None,
        None,
    )?)?;
    let p2 = r2.plan.as_ref().ok_or("missing plan")?;
    assert!(
        !p2.target_entities
            .iter()
            .any(|e| e.kind == EntityKind::DirectoryPath && e.raw_value == "اسم")
    );

    // 3. `به طور دائمی حذف کن` -> must NOT extract `طور` as a directory
    let r3 = app.interpret_request(&UserRequest::new(
        "فایل report.pdf را به طور دائمی حذف کن",
        RequestSource::TestHarness,
        None,
        None,
    )?)?;
    let p3 = r3.plan.as_ref().ok_or("missing plan")?;
    assert!(
        !p3.target_entities
            .iter()
            .any(|e| e.kind == EntityKind::DirectoryPath && e.raw_value == "طور")
    );

    // 4. `از بزرگ به کوچک مرتب کن` -> must NOT extract `کوچک` as a directory
    let r4 = app.interpret_request(&UserRequest::new(
        "فایل‌های بزرگ را از بزرگ به کوچک مرتب کن",
        RequestSource::TestHarness,
        None,
        None,
    )?)?;
    let p4 = r4.plan.as_ref().ok_or("missing plan")?;
    assert!(
        !p4.target_entities
            .iter()
            .any(|e| e.kind == EntityKind::DirectoryPath && e.raw_value == "کوچک")
    );

    // 5. `به جاش به Archive کپی کن` -> must extract `Archive`, NOT `جاش`
    let r5 = app.interpret_request(&UserRequest::new(
        "فایل report.pdf را منتقل نکن، به جاش به Archive کپی کن.",
        RequestSource::TestHarness,
        None,
        None,
    )?)?;
    let p5 = r5.plan.as_ref().ok_or("missing plan")?;
    assert_eq!(p5.intent.id.as_str(), "file.copy");
    assert_eq!(p5.status, PlanStatus::Interpreted);
    assert!(
        p5.target_entities
            .iter()
            .any(|e| e.kind == EntityKind::DirectoryPath && e.raw_value == "Archive")
    );

    Ok(())
}
