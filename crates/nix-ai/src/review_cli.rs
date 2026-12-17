use std::path::{Path, PathBuf};

use nix_core::error::{NixError, Result};
use nix_core::paths::{absolute_path, Environment};
use nix_core::review::{
    acknowledge_review, assess_review_risk, begin_judgment_fix, begin_review_correction,
    create_judgment_day, create_review_transaction, describe_review, freeze_review_candidate,
    record_judgment_clean_report, record_judgment_findings, record_judgment_rejudgment,
    record_review_finding, review_next_step, review_state, validate_review_finding,
    FindingSeverity, JudgeSide, JudgmentDayStore, JudgmentDayTransaction, JudgmentOutcome,
    NewJudgeResolution, NewJudgmentFinding, ReviewLens, ReviewRiskTier, ReviewStore,
    ReviewTransaction,
};
use nix_core::system::{has_flag, read_option, require_yes};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewStatusView {
    id: String,
    title: String,
    state: &'static str,
    next_step: &'static str,
    corrections_used: u8,
    max_corrections: u8,
    findings: Vec<ReviewFindingView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    acknowledgement_token: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewFindingView {
    id: String,
    severity: &'static str,
    lens: &'static str,
    status: &'static str,
    location: String,
    claim: String,
    pre_existing: bool,
}

#[derive(Debug, Deserialize)]
struct FindingInput {
    severity: String,
    location: String,
    claim: String,
    #[serde(rename = "evidenceClass", default = "default_evidence_class")]
    evidence_class: String,
}

fn default_evidence_class() -> String {
    "assertion".to_string()
}

#[derive(Debug, Deserialize)]
struct ResolutionInput {
    id: String,
    outcome: String,
}

pub fn run(command: &str, args: &[String], env: &Environment) -> Result<i32> {
    match command {
        "review:start" => review_start(args, env),
        "review:freeze" => review_freeze(args, env),
        "review:assess" => review_assess(args, env),
        "review:finding" => review_finding(args, env),
        "review:correct" => review_correct(args, env),
        "review:validate" => review_validate(args, env),
        "review:ack" => review_ack(args, env),
        "review:status" => review_status(args, env),
        "review:list" => review_list(args, env),
        "judgment:start" => judgment_start(args, env),
        "judgment:record" => judgment_record(args, env),
        "judgment:fix" => judgment_fix(args, env),
        "judgment:rejudge" => judgment_rejudge(args, env),
        "judgment:status" => judgment_status(args, env),
        "judgment:list" => judgment_list(args, env),
        _ => Err(NixError::new(format!("Unknown review command: {command}"))),
    }
}

fn root_from_args(args: &[String]) -> PathBuf {
    absolute_path(Path::new(read_option(args, "root").unwrap_or(".")))
}

fn required_option<'a>(args: &'a [String], name: &str) -> Result<&'a str> {
    read_option(args, name).ok_or_else(|| NixError::new(format!("Provide --{name}=<value>.")))
}

fn required_id(args: &[String]) -> Result<String> {
    Ok(required_option(args, "id")?.to_string())
}

fn review_start(args: &[String], env: &Environment) -> Result<i32> {
    let title = required_option(args, "title")?;
    require_yes(args, "review:start")?;
    let root = root_from_args(args);
    let record = create_review_transaction(title)?;
    ReviewStore::new(env).save(&root, &record)?;
    println!("Started review: {}", record.id);
    println!("Title: {}", record.title);
    println!("State: {}", review_state(&record).as_str());
    println!("Next: {}", review_next_step(&record).as_str());
    Ok(0)
}

fn load_review(args: &[String], env: &Environment) -> Result<(PathBuf, ReviewTransaction)> {
    let root = root_from_args(args);
    let id = required_id(args)?;
    let record = ReviewStore::new(env).load(&root, &id)?;
    Ok((root, record))
}

fn save_review_and_print(
    args: &[String],
    env: &Environment,
    root: &Path,
    record: &ReviewTransaction,
    heading: &str,
) -> Result<i32> {
    let _ = args;
    ReviewStore::new(env).save(root, record)?;
    println!("{heading}");
    println!("ID: {}", record.id);
    println!("State: {}", review_state(record).as_str());
    println!("Next: {}", review_next_step(record).as_str());
    println!("Findings: {}", record.findings.len());
    println!(
        "Corrections: {}/{}",
        record.corrections_used, record.max_corrections
    );
    Ok(0)
}

fn review_freeze(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "review:freeze")?;
    let (root, record) = load_review(args, env)?;
    let next = freeze_review_candidate(
        &record,
        required_option(args, "lineage")?,
        required_option(args, "revision")?,
        required_option(args, "target")?,
    )?;
    save_review_and_print(args, env, &root, &next, "Review candidate frozen")
}

fn review_assess(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "review:assess")?;
    let (root, record) = load_review(args, env)?;
    let tier_raw = required_option(args, "tier")?;
    let tier = ReviewRiskTier::parse(tier_raw)
        .ok_or_else(|| NixError::new(format!("Unknown risk tier: {tier_raw}")))?;
    let items: Vec<u8> = read_option(args, "items")
        .map(|raw| {
            raw.split(',')
                .filter(|part| !part.trim().is_empty())
                .map(|part| {
                    part.trim()
                        .parse::<u8>()
                        .map_err(|_| NixError::new(format!("Invalid risk item: {part}")))
                })
                .collect::<Result<Vec<_>>>()
        })
        .transpose()?
        .unwrap_or_default();
    let lenses: Option<Vec<ReviewLens>> = read_option(args, "lenses")
        .map(|raw| {
            raw.split(',')
                .filter(|part| !part.trim().is_empty())
                .map(|part| {
                    ReviewLens::parse(part)
                        .ok_or_else(|| NixError::new(format!("Unknown review lens: {part}")))
                })
                .collect::<Result<Vec<_>>>()
        })
        .transpose()?;
    let reason = read_option(args, "reason").unwrap_or("risk assessment recorded");
    let next = assess_review_risk(&record, tier, &items, reason, lenses.as_deref())?;
    save_review_and_print(args, env, &root, &next, "Review risk assessed")
}

fn review_finding(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "review:finding")?;
    let (root, record) = load_review(args, env)?;
    let severity_raw = required_option(args, "severity")?;
    let severity = FindingSeverity::parse(severity_raw)
        .ok_or_else(|| NixError::new(format!("Unknown severity: {severity_raw}")))?;
    let lens_raw = required_option(args, "lens")?;
    let lens = ReviewLens::parse(lens_raw)
        .ok_or_else(|| NixError::new(format!("Unknown lens: {lens_raw}")))?;
    let location = required_option(args, "location")?;
    let claim = required_option(args, "claim")?;
    let evidence_class = read_option(args, "evidence-class").unwrap_or("assertion");
    let (next, id) = record_review_finding(
        &record,
        severity,
        lens,
        location,
        claim,
        evidence_class,
        has_flag(args, "--pre-existing"),
    )?;
    ReviewStore::new(env).save(&root, &next)?;
    println!("Recorded finding: {id}");
    println!("State: {}", review_state(&next).as_str());
    println!("Next: {}", review_next_step(&next).as_str());
    Ok(0)
}

fn review_correct(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "review:correct")?;
    let (root, record) = load_review(args, env)?;
    let summary = required_option(args, "summary")?;
    let next = begin_review_correction(&record, summary)?;
    save_review_and_print(args, env, &root, &next, "Bounded correction started")
}

fn review_validate(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "review:validate")?;
    let (root, record) = load_review(args, env)?;
    let finding = required_option(args, "finding")?;
    let verified_raw = required_option(args, "verified")?;
    let verified = match verified_raw.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "verified" => true,
        "no" | "false" | "reopened" => false,
        _ => return Err(NixError::new("Provide --verified=yes or --verified=no.")),
    };
    let evidence = required_option(args, "evidence")?;
    let next = validate_review_finding(&record, finding, verified, evidence)?;
    save_review_and_print(args, env, &root, &next, "Finding validation recorded")
}

fn review_ack(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "review:ack")?;
    let (root, record) = load_review(args, env)?;
    let next = acknowledge_review(&record)?;
    ReviewStore::new(env).save(&root, &next)?;
    println!("Review acknowledged: {}", next.id);
    println!("State: {}", review_state(&next).as_str());
    println!("Next: {}", review_next_step(&next).as_str());
    if let Some(token) = &next.acknowledgement_token {
        println!("Acknowledgement: {token}");
    }
    Ok(0)
}

fn review_status(args: &[String], env: &Environment) -> Result<i32> {
    let (_, record) = load_review(args, env)?;
    if has_flag(args, "--json") {
        let view = review_status_view(&record);
        println!("{}", serde_json::to_string_pretty(&view)?);
        return Ok(0);
    }
    println!("Review status");
    println!("{}", describe_review(&record));
    println!("Title: {}", record.title);
    if let Some(candidate) = &record.candidate {
        println!(
            "Candidate: lineage={} revision={} target={}",
            candidate.lineage, candidate.revision, candidate.target
        );
    }
    if let Some(risk) = &record.risk {
        println!(
            "Risk: {} items={:?} reason={}",
            risk.tier.as_str(),
            risk.items,
            risk.reason
        );
    }
    if !record.lenses.is_empty() {
        let lenses: Vec<&str> = record.lenses.iter().map(|lens| lens.as_str()).collect();
        println!("Lenses: {}", lenses.join(", "));
    }
    for finding in &record.findings {
        println!(
            "- {} [{} {} {}] {}: {}",
            finding.id,
            finding.severity.as_str(),
            finding.lens.as_str(),
            finding.status.as_str(),
            finding.location,
            finding.claim
        );
    }
    if let Some(token) = &record.acknowledgement_token {
        println!("Acknowledgement: {token}");
    }
    Ok(0)
}

fn review_status_view(record: &ReviewTransaction) -> ReviewStatusView {
    ReviewStatusView {
        id: record.id.clone(),
        title: record.title.clone(),
        state: review_state(record).as_str(),
        next_step: review_next_step(record).as_str(),
        corrections_used: record.corrections_used,
        max_corrections: record.max_corrections,
        findings: record
            .findings
            .iter()
            .map(|finding| ReviewFindingView {
                id: finding.id.clone(),
                severity: finding.severity.as_str(),
                lens: finding.lens.as_str(),
                status: finding.status.as_str(),
                location: finding.location.clone(),
                claim: finding.claim.clone(),
                pre_existing: finding.pre_existing,
            })
            .collect(),
        acknowledgement_token: record.acknowledgement_token.clone(),
    }
}

fn review_list(args: &[String], env: &Environment) -> Result<i32> {
    let root = root_from_args(args);
    let records = ReviewStore::new(env).list(&root)?;
    if has_flag(args, "--json") {
        let views: Vec<ReviewStatusView> = records.iter().map(review_status_view).collect();
        println!("{}", serde_json::to_string_pretty(&views)?);
        return Ok(0);
    }
    println!("Reviews");
    if records.is_empty() {
        println!("- none");
        return Ok(0);
    }
    for record in records {
        println!("- {}", describe_review(&record));
    }
    Ok(0)
}

fn judgment_start(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "judgment:start")?;
    let root = root_from_args(args);
    let record = create_judgment_day(required_option(args, "title")?)?;
    JudgmentDayStore::new(env).save(&root, &record)?;
    println!("Started Judgment Day: {}", record.id);
    println!("Status: {}", record.status.as_str());
    println!("Round: {}", record.round);
    Ok(0)
}

fn load_judgment(args: &[String], env: &Environment) -> Result<(PathBuf, JudgmentDayTransaction)> {
    let root = root_from_args(args);
    let id = required_id(args)?;
    let record = JudgmentDayStore::new(env).load(&root, &id)?;
    Ok((root, record))
}

fn judgment_record(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "judgment:record")?;
    let (root, record) = load_judgment(args, env)?;
    let judge_raw = required_option(args, "judge")?;
    let judge = JudgeSide::parse(judge_raw)
        .ok_or_else(|| NixError::new(format!("Unknown judge side: {judge_raw}")))?;
    let next = if has_flag(args, "--clean") {
        record_judgment_clean_report(&record, judge)?
    } else {
        let raw = required_option(args, "findings-json")?;
        let inputs: Vec<FindingInput> = serde_json::from_str(raw)
            .map_err(|error| NixError::new(format!("Invalid findings JSON: {error}")))?;
        if inputs.is_empty() {
            return Err(NixError::new(
                "Provide at least one finding, or use --clean for an empty report.",
            ));
        }
        let mut findings = Vec::new();
        for input in inputs {
            let severity = FindingSeverity::parse(&input.severity)
                .ok_or_else(|| NixError::new(format!("Unknown severity: {}", input.severity)))?;
            findings.push(NewJudgmentFinding {
                severity,
                location: input.location,
                claim: input.claim,
                evidence_class: input.evidence_class,
            });
        }
        record_judgment_findings(&record, judge, &findings)?
    };
    JudgmentDayStore::new(env).save(&root, &next)?;
    print_judgment_summary("Judgment report recorded", &next);
    Ok(0)
}

fn judgment_fix(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "judgment:fix")?;
    let (root, record) = load_judgment(args, env)?;
    let next = begin_judgment_fix(&record, required_option(args, "summary")?)?;
    JudgmentDayStore::new(env).save(&root, &next)?;
    print_judgment_summary("Scoped Judgment Day fix started", &next);
    Ok(0)
}

fn judgment_rejudge(args: &[String], env: &Environment) -> Result<i32> {
    require_yes(args, "judgment:rejudge")?;
    let (root, record) = load_judgment(args, env)?;
    let judge_raw = required_option(args, "judge")?;
    let judge = JudgeSide::parse(judge_raw)
        .ok_or_else(|| NixError::new(format!("Unknown judge side: {judge_raw}")))?;
    let raw = required_option(args, "resolutions-json")?;
    let inputs: Vec<ResolutionInput> = serde_json::from_str(raw)
        .map_err(|error| NixError::new(format!("Invalid resolutions JSON: {error}")))?;
    let resolutions: Vec<NewJudgeResolution> = inputs
        .into_iter()
        .map(|input| {
            let outcome = JudgmentOutcome::parse(&input.outcome)
                .ok_or_else(|| NixError::new(format!("Unknown outcome: {}", input.outcome)))?;
            Ok(NewJudgeResolution {
                id: input.id,
                outcome,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let next = record_judgment_rejudgment(&record, judge, &resolutions)?;
    JudgmentDayStore::new(env).save(&root, &next)?;
    print_judgment_summary("Scoped re-judgment recorded", &next);
    Ok(0)
}

fn judgment_status(args: &[String], env: &Environment) -> Result<i32> {
    let (_, record) = load_judgment(args, env)?;
    if has_flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&record)?);
        return Ok(0);
    }
    println!("Judgment Day status");
    print_judgment_summary("", &record);
    println!("Title: {}", record.title);
    for finding in &record.findings {
        println!(
            "- {} [{} {}] {}: {}",
            finding.id,
            finding.judge.as_str(),
            finding.severity.as_str(),
            finding.location,
            finding.claim
        );
        for resolution in &finding.resolutions {
            println!(
                "  resolution judge={} round={} outcome={}",
                resolution.judge.as_str(),
                resolution.round,
                resolution.outcome.as_str()
            );
        }
    }
    Ok(0)
}

fn judgment_list(args: &[String], env: &Environment) -> Result<i32> {
    let root = root_from_args(args);
    let records = JudgmentDayStore::new(env).list(&root)?;
    if has_flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&records)?);
        return Ok(0);
    }
    println!("Judgment Day");
    if records.is_empty() {
        println!("- none");
        return Ok(0);
    }
    for record in records {
        print_judgment_summary("", &record);
    }
    Ok(0)
}

fn print_judgment_summary(heading: &str, record: &JudgmentDayTransaction) {
    if !heading.is_empty() {
        println!("{heading}");
    }
    println!("ID: {}", record.id);
    println!("Status: {}", record.status.as_str());
    println!("Round: {}", record.round);
    println!(
        "Fix rounds: {}/{}",
        record.fix_rounds_used, record.max_fix_rounds
    );
    println!("Findings: {}", record.findings.len());
}
