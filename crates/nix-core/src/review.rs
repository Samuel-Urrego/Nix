use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{NixError, Result};
use crate::paths::{is_missing_error, iso_now, sha256_hex_str, Environment};

// ---------------------------------------------------------------------------
// Shared finding vocabulary
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindingSeverity {
    Blocker,
    Critical,
    Warning,
    Suggestion,
}

impl FindingSeverity {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "blocker" => Some(FindingSeverity::Blocker),
            "critical" => Some(FindingSeverity::Critical),
            "warning" => Some(FindingSeverity::Warning),
            "suggestion" => Some(FindingSeverity::Suggestion),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FindingSeverity::Blocker => "blocker",
            FindingSeverity::Critical => "critical",
            FindingSeverity::Warning => "warning",
            FindingSeverity::Suggestion => "suggestion",
        }
    }

    pub fn blocks(self) -> bool {
        matches!(self, FindingSeverity::Blocker | FindingSeverity::Critical)
    }
}

// ---------------------------------------------------------------------------
// RDD review transaction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewRiskTier {
    Passive,
    Medium,
    High,
}

impl ReviewRiskTier {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "passive" | "low" => Some(ReviewRiskTier::Passive),
            "medium" => Some(ReviewRiskTier::Medium),
            "high" => Some(ReviewRiskTier::High),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ReviewRiskTier::Passive => "passive",
            ReviewRiskTier::Medium => "medium",
            ReviewRiskTier::High => "high",
        }
    }

    pub fn default_lenses(self) -> Vec<ReviewLens> {
        match self {
            ReviewRiskTier::Passive => Vec::new(),
            ReviewRiskTier::Medium => vec![ReviewLens::Risk, ReviewLens::Reliability],
            ReviewRiskTier::High => vec![
                ReviewLens::Risk,
                ReviewLens::Resilience,
                ReviewLens::Readability,
                ReviewLens::Reliability,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewLens {
    Risk,
    Resilience,
    Readability,
    Reliability,
}

impl ReviewLens {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "risk" => Some(ReviewLens::Risk),
            "resilience" => Some(ReviewLens::Resilience),
            "readability" => Some(ReviewLens::Readability),
            "reliability" => Some(ReviewLens::Reliability),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ReviewLens::Risk => "risk",
            ReviewLens::Resilience => "resilience",
            ReviewLens::Readability => "readability",
            ReviewLens::Reliability => "reliability",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindingStatus {
    Open,
    AddressedPendingValidation,
    Verified,
    Dismissed,
}

impl FindingStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            FindingStatus::Open => "open",
            FindingStatus::AddressedPendingValidation => "addressed-pending-validation",
            FindingStatus::Verified => "verified",
            FindingStatus::Dismissed => "dismissed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCandidate {
    pub lineage: String,
    pub revision: String,
    pub target: String,
    pub frozen_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRiskAssessment {
    pub tier: ReviewRiskTier,
    pub items: Vec<u8>,
    pub reason: String,
    pub assessed_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFinding {
    pub id: String,
    pub lens: ReviewLens,
    pub severity: FindingSeverity,
    pub location: String,
    pub claim: String,
    pub evidence_class: String,
    pub pre_existing: bool,
    pub status: FindingStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validation_evidence: Option<String>,
    pub created_at: String,
}

impl ReviewFinding {
    pub fn blocks(&self) -> bool {
        self.severity.blocks()
            && !self.pre_existing
            && !matches!(
                self.status,
                FindingStatus::Verified | FindingStatus::Dismissed
            )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCorrection {
    pub summary: String,
    pub summary_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewState {
    Working,
    Checking,
    Ready,
    NeedsDecision,
}

impl ReviewState {
    pub fn as_str(self) -> &'static str {
        match self {
            ReviewState::Working => "working",
            ReviewState::Checking => "checking",
            ReviewState::Ready => "ready",
            ReviewState::NeedsDecision => "needs-decision",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewNextStep {
    FreezeCandidate,
    AssessRisk,
    ApplyCorrection,
    ValidateCorrection,
    Acknowledge,
    NeedsDecision,
    Complete,
}

impl ReviewNextStep {
    pub fn as_str(self) -> &'static str {
        match self {
            ReviewNextStep::FreezeCandidate => "freeze-candidate",
            ReviewNextStep::AssessRisk => "assess-risk",
            ReviewNextStep::ApplyCorrection => "apply-correction",
            ReviewNextStep::ValidateCorrection => "validate-correction",
            ReviewNextStep::Acknowledge => "acknowledge",
            ReviewNextStep::NeedsDecision => "needs-decision",
            ReviewNextStep::Complete => "complete",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTransaction {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate: Option<ReviewCandidate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk: Option<ReviewRiskAssessment>,
    pub lenses: Vec<ReviewLens>,
    pub findings: Vec<ReviewFinding>,
    pub corrections_used: u8,
    pub max_corrections: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correction: Option<ReviewCorrection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acknowledged_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acknowledgement_token: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub fn create_review_transaction(title: &str) -> Result<ReviewTransaction> {
    let normalized = title.trim();
    if normalized.is_empty() {
        return Err(NixError::new("A review title is required."));
    }
    let now = iso_now();
    Ok(ReviewTransaction {
        schema_version: 1,
        id: uuid::Uuid::new_v4().to_string(),
        title: normalized.to_string(),
        candidate: None,
        risk: None,
        lenses: Vec::new(),
        findings: Vec::new(),
        corrections_used: 0,
        max_corrections: 1,
        correction: None,
        acknowledged_at: None,
        acknowledgement_token: None,
        created_at: now.clone(),
        updated_at: now,
    })
}

fn require_open_transaction(record: &ReviewTransaction) -> Result<()> {
    if record.acknowledged_at.is_some() {
        return Err(NixError::new(
            "Review transaction is already acknowledged; its authority is burned.",
        ));
    }
    Ok(())
}

fn required_text<'a>(value: &'a str, label: &str) -> Result<&'a str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(NixError::new(format!("{label} is required.")));
    }
    Ok(trimmed)
}

pub fn freeze_review_candidate(
    record: &ReviewTransaction,
    lineage: &str,
    revision: &str,
    target: &str,
) -> Result<ReviewTransaction> {
    require_open_transaction(record)?;
    if record.candidate.is_some() {
        return Err(NixError::new(
            "Review candidate is already frozen; a transaction freezes once.",
        ));
    }
    let mut next = record.clone();
    next.candidate = Some(ReviewCandidate {
        lineage: required_text(lineage, "Candidate lineage")?.to_string(),
        revision: required_text(revision, "Candidate revision")?.to_string(),
        target: required_text(target, "Candidate target")?.to_string(),
        frozen_at: iso_now(),
    });
    next.updated_at = iso_now();
    Ok(next)
}

pub fn assess_review_risk(
    record: &ReviewTransaction,
    tier: ReviewRiskTier,
    items: &[u8],
    reason: &str,
    lenses: Option<&[ReviewLens]>,
) -> Result<ReviewTransaction> {
    require_open_transaction(record)?;
    if record.candidate.is_none() {
        return Err(NixError::new(
            "Freeze a review candidate before assessing its risk.",
        ));
    }
    if record.risk.is_some() {
        return Err(NixError::new(
            "Review risk is already assessed; start a new transaction for a new candidate.",
        ));
    }
    if items.iter().any(|item| !(1..=6).contains(item)) {
        return Err(NixError::new("Risk item numbers must be between 1 and 6."));
    }
    let mut next = record.clone();
    next.risk = Some(ReviewRiskAssessment {
        tier,
        items: items.to_vec(),
        reason: required_text(reason, "Risk assessment reason")?.to_string(),
        assessed_at: iso_now(),
    });
    next.lenses = lenses
        .map(|value| value.to_vec())
        .unwrap_or_else(|| tier.default_lenses());
    next.lenses.sort();
    next.lenses.dedup();
    next.updated_at = iso_now();
    Ok(next)
}

pub fn record_review_finding(
    record: &ReviewTransaction,
    severity: FindingSeverity,
    lens: ReviewLens,
    location: &str,
    claim: &str,
    evidence_class: &str,
    pre_existing: bool,
) -> Result<(ReviewTransaction, String)> {
    require_open_transaction(record)?;
    if record.risk.is_none() {
        return Err(NixError::new(
            "Assess review risk before recording findings.",
        ));
    }
    let location = required_text(location, "Finding location")?.to_string();
    let claim = required_text(claim, "Finding claim")?.to_string();
    let evidence_class = required_text(evidence_class, "Finding evidence class")?.to_string();
    if !record.lenses.is_empty() && !record.lenses.contains(&lens) {
        return Err(NixError::new(format!(
            "Lens {lens:?} is not selected for this transaction.",
            lens = lens.as_str()
        )));
    }
    let next_number = record
        .findings
        .iter()
        .filter_map(|finding| finding.id.strip_prefix('F')?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    let id = format!("F{next_number}");
    let mut next = record.clone();
    next.findings.push(ReviewFinding {
        id: id.clone(),
        lens,
        severity,
        location,
        claim,
        evidence_class,
        pre_existing,
        status: FindingStatus::Open,
        validation_evidence: None,
        created_at: iso_now(),
    });
    next.updated_at = iso_now();
    Ok((next, id))
}

pub fn review_blocking_findings(record: &ReviewTransaction) -> Vec<&ReviewFinding> {
    record
        .findings
        .iter()
        .filter(|finding| finding.blocks())
        .collect()
}

pub fn begin_review_correction(
    record: &ReviewTransaction,
    summary: &str,
) -> Result<ReviewTransaction> {
    require_open_transaction(record)?;
    let summary = required_text(summary, "Correction summary")?.to_string();
    if record.risk.is_none() {
        return Err(NixError::new(
            "Assess review risk before requesting a correction.",
        ));
    }
    if record.corrections_used >= record.max_corrections {
        return Err(NixError::new(
            "The bounded correction budget is already exhausted.",
        ));
    }
    let has_open = record
        .findings
        .iter()
        .any(|finding| finding.blocks() && finding.status == FindingStatus::Open);
    if !has_open {
        return Err(NixError::new(
            "No candidate-caused blocking findings are open for correction.",
        ));
    }
    let mut next = record.clone();
    next.corrections_used += 1;
    next.correction = Some(ReviewCorrection {
        summary,
        summary_at: iso_now(),
    });
    for finding in &mut next.findings {
        if finding.blocks() && finding.status == FindingStatus::Open {
            finding.status = FindingStatus::AddressedPendingValidation;
        }
    }
    next.updated_at = iso_now();
    Ok(next)
}

pub fn validate_review_finding(
    record: &ReviewTransaction,
    finding_id: &str,
    verified: bool,
    evidence: &str,
) -> Result<ReviewTransaction> {
    require_open_transaction(record)?;
    let evidence = required_text(evidence, "Validation evidence")?.to_string();
    if record.correction.is_none() {
        return Err(NixError::new(
            "No bounded correction has been started for this transaction.",
        ));
    }
    let mut next = record.clone();
    let finding = next
        .findings
        .iter_mut()
        .find(|finding| finding.id == finding_id)
        .ok_or_else(|| NixError::new(format!("Unknown review finding: {finding_id}")))?;
    if finding.status != FindingStatus::AddressedPendingValidation {
        return Err(NixError::new(format!(
            "Finding {finding_id} is not awaiting validation."
        )));
    }
    finding.status = if verified {
        FindingStatus::Verified
    } else {
        FindingStatus::Open
    };
    finding.validation_evidence = Some(evidence);
    next.updated_at = iso_now();
    Ok(next)
}

pub fn acknowledge_review(record: &ReviewTransaction) -> Result<ReviewTransaction> {
    require_open_transaction(record)?;
    if review_next_step(record) != ReviewNextStep::Acknowledge {
        return Err(NixError::new(format!(
            "Review cannot be acknowledged from next step {}.",
            review_next_step(record).as_str()
        )));
    }
    let mut next = record.clone();
    next.acknowledged_at = Some(iso_now());
    next.updated_at = iso_now();
    let token = sha256_hex_str(&serde_json::to_string(&next)?);
    next.acknowledgement_token = Some(token);
    Ok(next)
}

pub fn review_state(record: &ReviewTransaction) -> ReviewState {
    if record.acknowledged_at.is_some() {
        return ReviewState::Ready;
    }
    if record.candidate.is_none() || record.risk.is_none() {
        return ReviewState::Working;
    }
    match review_next_step(record) {
        ReviewNextStep::NeedsDecision => ReviewState::NeedsDecision,
        ReviewNextStep::Acknowledge | ReviewNextStep::Complete => ReviewState::Ready,
        ReviewNextStep::ApplyCorrection | ReviewNextStep::ValidateCorrection => {
            ReviewState::Checking
        }
        _ => ReviewState::Working,
    }
}

pub fn review_next_step(record: &ReviewTransaction) -> ReviewNextStep {
    if record.acknowledged_at.is_some() {
        return ReviewNextStep::Complete;
    }
    if record.candidate.is_none() {
        return ReviewNextStep::FreezeCandidate;
    }
    if record.risk.is_none() {
        return ReviewNextStep::AssessRisk;
    }
    let blocking: Vec<&ReviewFinding> = review_blocking_findings(record);
    let open_blocking = blocking
        .iter()
        .filter(|finding| finding.status == FindingStatus::Open)
        .count();
    let pending_validation = blocking
        .iter()
        .filter(|finding| finding.status == FindingStatus::AddressedPendingValidation)
        .count();
    if open_blocking > 0 {
        if record.corrections_used == 0 {
            ReviewNextStep::ApplyCorrection
        } else {
            ReviewNextStep::NeedsDecision
        }
    } else if pending_validation > 0 {
        ReviewNextStep::ValidateCorrection
    } else {
        ReviewNextStep::Acknowledge
    }
}

pub struct ReviewStore<'a> {
    env: &'a Environment,
}

impl<'a> ReviewStore<'a> {
    pub fn new(env: &'a Environment) -> Self {
        Self { env }
    }

    pub fn record_path(&self, root: &Path, id: &str) -> Result<PathBuf> {
        validate_record_id(id, "review")?;
        Ok(self
            .env
            .project_reviews_directory(root)
            .join(format!("{id}.json")))
    }

    pub fn save(&self, root: &Path, record: &ReviewTransaction) -> Result<String> {
        let file = self.record_path(root, &record.id)?;
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_json_text(&file, record)?;
        Ok(file.to_string_lossy().to_string())
    }

    pub fn load(&self, root: &Path, id: &str) -> Result<ReviewTransaction> {
        let file = self.record_path(root, id)?;
        read_review_file(&file)
    }

    pub fn list(&self, root: &Path) -> Result<Vec<ReviewTransaction>> {
        list_records(&self.env.project_reviews_directory(root), read_review_file)
    }
}

fn validate_record_id(id: &str, label: &str) -> Result<()> {
    let pattern = Regex::new(r"^[A-Za-z0-9][A-Za-z0-9-]*$").expect("valid record id regex");
    if !pattern.is_match(id) {
        return Err(NixError::new(format!("Invalid {label} id: {id}")));
    }
    Ok(())
}

fn write_json_text<T: Serialize>(file: &Path, value: &T) -> Result<()> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    std::fs::write(file, text)?;
    Ok(())
}

fn read_review_file(file: &Path) -> Result<ReviewTransaction> {
    let raw = std::fs::read_to_string(file)?;
    let value: Value = serde_json::from_str(&raw)
        .map_err(|_| NixError::new(format!("Invalid review JSON at {}", file.display())))?;
    let record: ReviewTransaction = serde_json::from_value(value)
        .map_err(|error| NixError::new(format!("Invalid review record: {error}")))?;
    if record.schema_version != 1 {
        return Err(NixError::new(format!(
            "Unsupported review schema version: {}",
            record.schema_version
        )));
    }
    if record.title.trim().is_empty() {
        return Err(NixError::new("Review record has no title."));
    }
    Ok(record)
}

fn list_records<T>(directory: &Path, read: fn(&Path) -> Result<T>) -> Result<Vec<T>> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if is_missing_error(&error) => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    let mut records = Vec::new();
    for path in paths {
        records.push(read(&path)?);
    }
    Ok(records)
}

// ---------------------------------------------------------------------------
// Judgment Day transaction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JudgeSide {
    A,
    B,
}

impl JudgeSide {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "a" => Some(JudgeSide::A),
            "b" => Some(JudgeSide::B),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            JudgeSide::A => "a",
            JudgeSide::B => "b",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JudgmentOutcome {
    Verified,
    Corroborated,
    Regression,
}

impl JudgmentOutcome {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "verified" => Some(JudgmentOutcome::Verified),
            "corroborated" => Some(JudgmentOutcome::Corroborated),
            "regression" => Some(JudgmentOutcome::Regression),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            JudgmentOutcome::Verified => "verified",
            JudgmentOutcome::Corroborated => "corroborated",
            JudgmentOutcome::Regression => "regression",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeResolution {
    pub judge: JudgeSide,
    pub round: u8,
    pub outcome: JudgmentOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentFinding {
    pub id: String,
    pub judge: JudgeSide,
    pub round: u8,
    pub severity: FindingSeverity,
    pub location: String,
    pub claim: String,
    pub evidence_class: String,
    pub resolutions: Vec<JudgeResolution>,
}

impl JudgmentFinding {
    pub fn severe(&self) -> bool {
        self.severity.blocks()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JudgmentStatus {
    Collecting,
    AwaitingFix,
    Rejudging,
    Completed,
    NeedsDecision,
}

impl JudgmentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            JudgmentStatus::Collecting => "collecting",
            JudgmentStatus::AwaitingFix => "awaiting-fix",
            JudgmentStatus::Rejudging => "rejudging",
            JudgmentStatus::Completed => "completed",
            JudgmentStatus::NeedsDecision => "needs-decision",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentFix {
    pub round: u8,
    pub summary: String,
    pub started_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentDayTransaction {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub status: JudgmentStatus,
    /// Current review round. Round 1 is initial blind discovery.
    pub round: u8,
    pub fix_rounds_used: u8,
    pub max_fix_rounds: u8,
    /// Last round in which each judge submitted initial findings.
    pub judge_a_findings_round: u8,
    pub judge_b_findings_round: u8,
    /// Last round in which each judge submitted scoped re-judgment resolutions.
    pub judge_a_rejudged_round: u8,
    pub judge_b_rejudged_round: u8,
    pub findings: Vec<JudgmentFinding>,
    pub fixes: Vec<JudgmentFix>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJudgmentFinding {
    pub severity: FindingSeverity,
    pub location: String,
    pub claim: String,
    pub evidence_class: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJudgeResolution {
    pub id: String,
    pub outcome: JudgmentOutcome,
}

pub fn create_judgment_day(title: &str) -> Result<JudgmentDayTransaction> {
    let normalized = title.trim();
    if normalized.is_empty() {
        return Err(NixError::new("A Judgment Day title is required."));
    }
    let now = iso_now();
    Ok(JudgmentDayTransaction {
        schema_version: 1,
        id: uuid::Uuid::new_v4().to_string(),
        title: normalized.to_string(),
        status: JudgmentStatus::Collecting,
        round: 1,
        fix_rounds_used: 0,
        max_fix_rounds: 2,
        judge_a_findings_round: 0,
        judge_b_findings_round: 0,
        judge_a_rejudged_round: 0,
        judge_b_rejudged_round: 0,
        findings: Vec::new(),
        fixes: Vec::new(),
        closed_at: None,
        created_at: now.clone(),
        updated_at: now,
    })
}

fn judge_mut(record: &mut JudgmentDayTransaction, side: JudgeSide) -> (&mut u8, &mut u8) {
    match side {
        JudgeSide::A => (
            &mut record.judge_a_findings_round,
            &mut record.judge_a_rejudged_round,
        ),
        JudgeSide::B => (
            &mut record.judge_b_findings_round,
            &mut record.judge_b_rejudged_round,
        ),
    }
}

fn findings_round_for(record: &JudgmentDayTransaction, side: JudgeSide) -> u8 {
    match side {
        JudgeSide::A => record.judge_a_findings_round,
        JudgeSide::B => record.judge_b_findings_round,
    }
}

fn rejudged_round_for(record: &JudgmentDayTransaction, side: JudgeSide) -> u8 {
    match side {
        JudgeSide::A => record.judge_a_rejudged_round,
        JudgeSide::B => record.judge_b_rejudged_round,
    }
}

pub fn record_judgment_findings(
    record: &JudgmentDayTransaction,
    judge: JudgeSide,
    findings: &[NewJudgmentFinding],
) -> Result<JudgmentDayTransaction> {
    if record.status != JudgmentStatus::Collecting {
        return Err(NixError::new(
            "Initial blind findings can only be recorded during the collecting round.",
        ));
    }
    if findings_round_for(record, judge) >= record.round {
        return Err(NixError::new(format!(
            "Judge {} already reported for round {}.",
            judge.as_str(),
            record.round
        )));
    }
    if findings.is_empty() {
        return Err(NixError::new(
            "A judge report must include at least one finding or an explicit clean report command.",
        ));
    }
    let mut next = record.clone();
    {
        let (findings_round, _) = judge_mut(&mut next, judge);
        *findings_round = record.round;
    }
    for finding in findings {
        let location = required_text(&finding.location, "Finding location")?;
        let claim = required_text(&finding.claim, "Finding claim")?;
        let evidence_class = required_text(&finding.evidence_class, "Finding evidence class")?;
        let number = next
            .findings
            .iter()
            .filter(|item| item.judge == judge && item.round == record.round)
            .filter_map(|item| item.id.rsplit('-').next()?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let id = format!("JD-{}-{:03}", judge.as_str().to_ascii_uppercase(), number);
        next.findings.push(JudgmentFinding {
            id,
            judge,
            round: record.round,
            severity: finding.severity,
            location: location.to_string(),
            claim: claim.to_string(),
            evidence_class: evidence_class.to_string(),
            resolutions: Vec::new(),
        });
    }
    refresh_judgment_after_reports(&mut next);
    next.updated_at = iso_now();
    Ok(next)
}

pub fn record_judgment_clean_report(
    record: &JudgmentDayTransaction,
    judge: JudgeSide,
) -> Result<JudgmentDayTransaction> {
    if record.status != JudgmentStatus::Collecting {
        return Err(NixError::new(
            "A clean blind report can only be recorded during the collecting round.",
        ));
    }
    if findings_round_for(record, judge) >= record.round {
        return Err(NixError::new(format!(
            "Judge {} already reported for round {}.",
            judge.as_str(),
            record.round
        )));
    }
    let mut next = record.clone();
    {
        let (findings_round, _) = judge_mut(&mut next, judge);
        *findings_round = record.round;
    }
    refresh_judgment_after_reports(&mut next);
    next.updated_at = iso_now();
    Ok(next)
}

fn refresh_judgment_after_reports(record: &mut JudgmentDayTransaction) {
    if record.status != JudgmentStatus::Collecting {
        return;
    }
    if record.judge_a_findings_round >= record.round
        && record.judge_b_findings_round >= record.round
    {
        let severe = record
            .findings
            .iter()
            .any(|finding| finding.round == record.round && finding.severe());
        record.status = if severe {
            JudgmentStatus::AwaitingFix
        } else {
            JudgmentStatus::Completed
        };
        if record.status == JudgmentStatus::Completed {
            record.closed_at = Some(iso_now());
        }
    }
}

pub fn begin_judgment_fix(
    record: &JudgmentDayTransaction,
    summary: &str,
) -> Result<JudgmentDayTransaction> {
    let summary = required_text(summary, "Fix summary")?.to_string();
    if record.status != JudgmentStatus::AwaitingFix {
        return Err(NixError::new("Judgment Day is not awaiting a scoped fix."));
    }
    if record.fix_rounds_used >= record.max_fix_rounds {
        return Err(NixError::new(
            "Judgment Day correction rounds are exhausted.",
        ));
    }
    let mut next = record.clone();
    next.fix_rounds_used += 1;
    next.fixes.push(JudgmentFix {
        round: next.round,
        summary,
        started_at: iso_now(),
    });
    next.round += 1;
    next.status = JudgmentStatus::Rejudging;
    next.updated_at = iso_now();
    Ok(next)
}

pub fn record_judgment_rejudgment(
    record: &JudgmentDayTransaction,
    judge: JudgeSide,
    resolutions: &[NewJudgeResolution],
) -> Result<JudgmentDayTransaction> {
    if record.status != JudgmentStatus::Rejudging {
        return Err(NixError::new(
            "Scoped re-judgment is only recorded after a started fix.",
        ));
    }
    if rejudged_round_for(record, judge) >= record.round {
        return Err(NixError::new(format!(
            "Judge {} already re-judged round {}.",
            judge.as_str(),
            record.round
        )));
    }
    let outstanding: Vec<&JudgmentFinding> = record
        .findings
        .iter()
        .filter(|finding| finding.severe() && finding.round < record.round)
        .collect();
    let mut resolved_ids = BTreeSet::new();
    for resolution in resolutions {
        if !outstanding
            .iter()
            .any(|finding| finding.id == resolution.id)
        {
            return Err(NixError::new(format!(
                "Resolution references an unknown or already resolved severe finding: {}",
                resolution.id
            )));
        }
        if !resolved_ids.insert(resolution.id.clone()) {
            return Err(NixError::new(format!(
                "Duplicate resolution for finding {}.",
                resolution.id
            )));
        }
    }
    let missing: Vec<&str> = outstanding
        .iter()
        .filter(|finding| !resolved_ids.contains(&finding.id))
        .map(|finding| finding.id.as_str())
        .collect();
    if !missing.is_empty() {
        return Err(NixError::new(format!(
            "Re-judgment is missing resolutions for: {}",
            missing.join(", ")
        )));
    }
    let mut next = record.clone();
    for finding in &mut next.findings {
        if let Some(resolution) = resolutions
            .iter()
            .find(|resolution| resolution.id == finding.id)
        {
            finding.resolutions.push(JudgeResolution {
                judge,
                round: record.round,
                outcome: resolution.outcome,
            });
        }
    }
    {
        let (_, rejudged_round) = judge_mut(&mut next, judge);
        *rejudged_round = record.round;
    }
    if next.judge_a_rejudged_round >= next.round && next.judge_b_rejudged_round >= next.round {
        let any_unresolved =
            next.findings
                .iter()
                .filter(|finding| finding.severe())
                .any(|finding| {
                    let judge_verified = |side: JudgeSide| {
                        finding.resolutions.iter().any(|resolution| {
                            resolution.judge == side
                                && resolution.round == next.round
                                && resolution.outcome == JudgmentOutcome::Verified
                        })
                    };
                    !(judge_verified(JudgeSide::A) && judge_verified(JudgeSide::B))
                });
        if !any_unresolved {
            next.status = JudgmentStatus::Completed;
            next.closed_at = Some(iso_now());
        } else if next.fix_rounds_used < next.max_fix_rounds {
            next.status = JudgmentStatus::AwaitingFix;
        } else {
            next.status = JudgmentStatus::NeedsDecision;
        }
    }
    next.updated_at = iso_now();
    Ok(next)
}

pub struct JudgmentDayStore<'a> {
    env: &'a Environment,
}

impl<'a> JudgmentDayStore<'a> {
    pub fn new(env: &'a Environment) -> Self {
        Self { env }
    }

    pub fn record_path(&self, root: &Path, id: &str) -> Result<PathBuf> {
        validate_record_id(id, "judgment-day")?;
        Ok(self
            .env
            .project_judgment_directory(root)
            .join(format!("{id}.json")))
    }

    pub fn save(&self, root: &Path, record: &JudgmentDayTransaction) -> Result<String> {
        let file = self.record_path(root, &record.id)?;
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_json_text(&file, record)?;
        Ok(file.to_string_lossy().to_string())
    }

    pub fn load(&self, root: &Path, id: &str) -> Result<JudgmentDayTransaction> {
        let file = self.record_path(root, id)?;
        read_judgment_file(&file)
    }

    pub fn list(&self, root: &Path) -> Result<Vec<JudgmentDayTransaction>> {
        list_records(
            &self.env.project_judgment_directory(root),
            read_judgment_file,
        )
    }
}

fn read_judgment_file(file: &Path) -> Result<JudgmentDayTransaction> {
    let raw = std::fs::read_to_string(file)?;
    let value: Value = serde_json::from_str(&raw)
        .map_err(|_| NixError::new(format!("Invalid Judgment Day JSON at {}", file.display())))?;
    let record: JudgmentDayTransaction = serde_json::from_value(value)
        .map_err(|error| NixError::new(format!("Invalid Judgment Day record: {error}")))?;
    if record.schema_version != 1 {
        return Err(NixError::new(format!(
            "Unsupported Judgment Day schema version: {}",
            record.schema_version
        )));
    }
    Ok(record)
}

/// Returns read-only textual status for a review transaction.
pub fn describe_review(record: &ReviewTransaction) -> String {
    format!(
        "Review {}: state={} next={} corrections={}/{} findings={}",
        record.id,
        review_state(record).as_str(),
        review_next_step(record).as_str(),
        record.corrections_used,
        record.max_corrections,
        record.findings.len()
    )
}
