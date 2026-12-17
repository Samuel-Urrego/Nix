mod support;

use nix_core::review::{
    acknowledge_review, assess_review_risk, begin_judgment_fix, begin_review_correction,
    create_judgment_day, create_review_transaction, freeze_review_candidate,
    record_judgment_clean_report, record_judgment_findings, record_judgment_rejudgment,
    record_review_finding, review_next_step, review_state, validate_review_finding,
    FindingSeverity, JudgeSide, JudgmentDayStore, JudgmentOutcome, JudgmentStatus,
    NewJudgeResolution, NewJudgmentFinding, ReviewLens, ReviewNextStep, ReviewRiskTier,
    ReviewState, ReviewStore,
};
use support::test_context;

fn frozen_review() -> nix_core::review::ReviewTransaction {
    let record = create_review_transaction("Harden contract").unwrap();
    let record =
        freeze_review_candidate(&record, "branch:feat", "abc123", "crate:nix-core").unwrap();
    assess_review_risk(
        &record,
        ReviewRiskTier::High,
        &[3, 6],
        "Public CLI contract changed.",
        Some(&[ReviewLens::Risk, ReviewLens::Readability]),
    )
    .unwrap()
}

#[test]
fn review_freezes_once_assesses_risk_and_derives_next_steps() {
    let record = create_review_transaction("  ").unwrap_err();
    assert!(record.to_string().contains("title"));

    let record = create_review_transaction("Harden contract").unwrap();
    assert_eq!(review_state(&record), ReviewState::Working);
    assert_eq!(review_next_step(&record), ReviewNextStep::FreezeCandidate);

    let record = freeze_review_candidate(&record, "branch:feat", "abc123", "target").unwrap();
    assert_eq!(review_next_step(&record), ReviewNextStep::AssessRisk);
    assert!(freeze_review_candidate(&record, "other", "def", "target").is_err());

    let record =
        assess_review_risk(&record, ReviewRiskTier::High, &[3], "Public contract", None).unwrap();
    assert_eq!(record.lenses.len(), 4);
    assert_eq!(review_next_step(&record), ReviewNextStep::Acknowledge);
    assert_eq!(review_state(&record), ReviewState::Ready);
    assert!(assess_review_risk(&record, ReviewRiskTier::Medium, &[], "again", None).is_err());
    assert!(assess_review_risk(
        &freeze_review_candidate(&create_review_transaction("x").unwrap(), "l", "r", "t").unwrap(),
        ReviewRiskTier::Medium,
        &[7],
        "bad item",
        None
    )
    .is_err());
}

#[test]
fn review_correction_is_bounded_and_requires_validation() {
    let record = frozen_review();
    let (record, finding_id) = record_review_finding(
        &record,
        FindingSeverity::Critical,
        ReviewLens::Risk,
        "src/lib.rs:10",
        "Credential can leak in error output.",
        "deterministic",
        false,
    )
    .unwrap();
    assert_eq!(finding_id, "F1");
    assert_eq!(review_next_step(&record), ReviewNextStep::ApplyCorrection);

    let (record, pre_existing) = record_review_finding(
        &record,
        FindingSeverity::Blocker,
        ReviewLens::Risk,
        "src/legacy.rs:2",
        "Pre-existing issue outside candidate.",
        "assertion",
        true,
    )
    .unwrap();
    assert_eq!(pre_existing, "F2");
    assert_eq!(review_next_step(&record), ReviewNextStep::ApplyCorrection);

    assert!(record_review_finding(
        &record,
        FindingSeverity::Warning,
        ReviewLens::Reliability,
        "src/lib.rs:1",
        "Lens not selected.",
        "assertion",
        false
    )
    .is_err());

    let record =
        begin_review_correction(&record, "Escape output and add regression test.").unwrap();
    assert_eq!(record.corrections_used, 1);
    assert_eq!(
        review_next_step(&record),
        ReviewNextStep::ValidateCorrection
    );
    assert!(begin_review_correction(&record, "second batch").is_err());

    let reopened = validate_review_finding(&record, "F1", false, "still leaks").unwrap();
    assert_eq!(review_next_step(&reopened), ReviewNextStep::NeedsDecision);
    assert_eq!(review_state(&reopened), ReviewState::NeedsDecision);
    assert!(acknowledge_review(&reopened).is_err());

    let verified = validate_review_finding(&record, "F1", true, "test asserts redaction").unwrap();
    assert_eq!(review_next_step(&verified), ReviewNextStep::Acknowledge);
    let acknowledged = acknowledge_review(&verified).unwrap();
    assert!(acknowledged.acknowledgement_token.as_ref().unwrap().len() == 64);
    assert_eq!(review_next_step(&acknowledged), ReviewNextStep::Complete);
    assert!(acknowledge_review(&acknowledged).is_err());
    assert!(validate_review_finding(&acknowledged, "F1", true, "again").is_err());
    assert!(begin_review_correction(&acknowledged, "nope").is_err());
}

#[test]
fn review_store_persists_records_and_rejects_invalid_ids() {
    let ctx = test_context();
    let record = frozen_review();
    let store = ReviewStore::new(&ctx.env);
    let path = store.save(&ctx.root, &record).unwrap();
    assert!(std::path::Path::new(&path).exists());
    assert_eq!(store.load(&ctx.root, &record.id).unwrap(), record);
    let listed = store.list(&ctx.root).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, record.id);
    assert!(store.load(&ctx.root, "../escape").is_err());
    assert!(store
        .list(&ctx.root)
        .unwrap()
        .iter()
        .all(|item| !item.id.is_empty()));
}

fn severe_finding() -> NewJudgmentFinding {
    NewJudgmentFinding {
        severity: FindingSeverity::Critical,
        location: "src/cli.rs:10".to_string(),
        claim: "Command accepts unvalidated path.".to_string(),
        evidence_class: "deterministic".to_string(),
    }
}

#[test]
fn judgment_day_runs_blind_discovery_fixes_rejudgment_and_escalates() {
    let record = create_judgment_day("Split billing").unwrap();
    assert_eq!(record.status, JudgmentStatus::Collecting);
    let record = record_judgment_findings(&record, JudgeSide::A, &[severe_finding()]).unwrap();
    assert_eq!(record.findings[0].id, "JD-A-001");
    assert_eq!(record.status, JudgmentStatus::Collecting);
    let record = record_judgment_clean_report(&record, JudgeSide::B).unwrap();
    assert_eq!(record.status, JudgmentStatus::AwaitingFix);

    let record = begin_judgment_fix(&record, "Validate path and add test.").unwrap();
    assert_eq!(record.fix_rounds_used, 1);
    assert_eq!(record.round, 2);
    assert_eq!(record.status, JudgmentStatus::Rejudging);

    let record = record_judgment_rejudgment(
        &record,
        JudgeSide::A,
        &[NewJudgeResolution {
            id: "JD-A-001".to_string(),
            outcome: JudgmentOutcome::Verified,
        }],
    )
    .unwrap();
    assert_eq!(record.status, JudgmentStatus::Rejudging);
    let record = record_judgment_rejudgment(
        &record,
        JudgeSide::B,
        &[NewJudgeResolution {
            id: "JD-A-001".to_string(),
            outcome: JudgmentOutcome::Regression,
        }],
    )
    .unwrap();
    assert_eq!(record.status, JudgmentStatus::AwaitingFix);

    let record = begin_judgment_fix(&record, "Second scoped fix.").unwrap();
    assert_eq!(record.fix_rounds_used, 2);
    assert_eq!(record.round, 3);
    let verified = [NewJudgeResolution {
        id: "JD-A-001".to_string(),
        outcome: JudgmentOutcome::Verified,
    }];
    let record = record_judgment_rejudgment(&record, JudgeSide::A, &verified).unwrap();
    assert_eq!(record.status, JudgmentStatus::Rejudging);
    let record = record_judgment_rejudgment(&record, JudgeSide::B, &verified).unwrap();
    assert_eq!(record.status, JudgmentStatus::Completed);
}

#[test]
fn judgment_day_clean_and_exhausted_rounds_and_store() {
    let clean = create_judgment_day("Clean change").unwrap();
    let clean = record_judgment_clean_report(&clean, JudgeSide::A).unwrap();
    let clean = record_judgment_clean_report(&clean, JudgeSide::B).unwrap();
    assert_eq!(clean.status, JudgmentStatus::Completed);

    let ctx = test_context();
    let store = JudgmentDayStore::new(&ctx.env);
    let record = create_judgment_day("Persisted").unwrap();
    store.save(&ctx.root, &record).unwrap();
    assert_eq!(store.load(&ctx.root, &record.id).unwrap(), record);
    assert_eq!(store.list(&ctx.root).unwrap().len(), 1);

    let mut record = create_judgment_day("Exhaust").unwrap();
    record = record_judgment_findings(&record, JudgeSide::A, &[severe_finding()]).unwrap();
    record = record_judgment_clean_report(&record, JudgeSide::B).unwrap();
    for round in 1..=2 {
        record = begin_judgment_fix(&record, &format!("fix {round}")).unwrap();
        let resolutions = [NewJudgeResolution {
            id: "JD-A-001".to_string(),
            outcome: JudgmentOutcome::Corroborated,
        }];
        record = record_judgment_rejudgment(&record, JudgeSide::A, &resolutions).unwrap();
        record = record_judgment_rejudgment(&record, JudgeSide::B, &resolutions).unwrap();
    }
    assert_eq!(record.status, JudgmentStatus::NeedsDecision);
    assert!(begin_judgment_fix(&record, "third fix").is_err());
    assert!(record_judgment_findings(&record, JudgeSide::A, &[severe_finding()]).is_err());
    assert!(record_judgment_clean_report(&record, JudgeSide::A).is_err());
}
