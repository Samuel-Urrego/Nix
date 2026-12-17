use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{NixError, Result};
use crate::paths::{iso_now, sha256_hex_str};

pub const NEUTRAL_EVALUATOR_COUNT: usize = 5;
pub const DEFAULT_MINIMUM_NEUTRAL_QUORUM: usize = 3;
pub const JUDGMENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JudgeRole {
    Pro,
    Con,
    Neutral,
}

impl JudgeRole {
    pub fn as_str(self) -> &'static str {
        match self {
            JudgeRole::Pro => "pro",
            JudgeRole::Con => "con",
            JudgeRole::Neutral => "neutral",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EvidenceKind {
    Fact,
    Observation,
    Constraint,
    Assumption,
    Testimony,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudgmentIdea {
    pub title: String,
    pub statement: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub constraints: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceItem {
    pub id: String,
    pub claim: String,
    pub source: String,
    pub kind: EvidenceKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retrieved_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudgmentInput {
    pub idea: JudgmentIdea,
    pub evidence: Vec<EvidenceItem>,
}

#[derive(Debug, Clone)]
pub struct JudgeContext {
    pub judge_id: String,
    pub role: JudgeRole,
    pub slot: usize,
    pub idea: JudgmentIdea,
    pub evidence: Vec<EvidenceItem>,
    pub evidence_hash: String,
    pub instructions: String,
}

pub trait JudgeExecutor {
    fn id(&self) -> &str;
    fn model(&self) -> Option<&str> {
        None
    }
    fn execute(&self, context: &JudgeContext) -> Result<Value>;
}

pub struct JudgmentGroups<'a> {
    pub pro: Vec<&'a dyn JudgeExecutor>,
    pub con: Vec<&'a dyn JudgeExecutor>,
    pub neutral: Vec<&'a dyn JudgeExecutor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssessmentConclusion {
    Strong,
    Weak,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArgumentAssessment {
    pub judge_id: String,
    pub role: JudgeRole,
    pub conclusion: AssessmentConclusion,
    pub confidence: f64,
    pub arguments: Vec<String>,
    pub evidence_refs: Vec<String>,
    pub assumptions: Vec<String>,
    pub unknowns: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NeutralVoteValue {
    Adopt,
    Reject,
    Defer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeutralVote {
    pub judge_id: String,
    pub vote: NeutralVoteValue,
    pub confidence: f64,
    pub rationale: String,
    pub evidence_refs: Vec<String>,
    pub conditions: Vec<String>,
    pub risks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentIssue {
    pub judge_id: String,
    pub role: JudgeRole,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentDisagreement {
    pub judge_id: String,
    pub vote: NeutralVoteValue,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudgmentQuorum {
    pub valid: usize,
    pub required: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentSynthesis {
    pub verdict: NeutralVoteValue,
    pub confidence: f64,
    pub agreement: f64,
    pub quorum: JudgmentQuorum,
    pub disagreement: Vec<JudgmentDisagreement>,
    pub uncertainty: Vec<String>,
    pub evidence_refs: Vec<String>,
    pub strongest_pro: Vec<String>,
    pub strongest_con: Vec<String>,
    pub conditions: Vec<String>,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentIsolation {
    pub pro_contexts: usize,
    pub con_contexts: usize,
    pub neutral_contexts: usize,
    pub cross_group_exposure: bool,
    pub neutral_saw_arguments: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentAudit {
    pub input_hash: String,
    pub evidence_hash: String,
    pub isolation: JudgmentIsolation,
    pub missing: Vec<JudgmentIssue>,
    pub invalid: Vec<JudgmentIssue>,
    pub correlated_risks: Vec<String>,
    pub models: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgmentResult {
    pub schema_version: u32,
    pub evaluated_at: String,
    pub status: String,
    pub pro: Vec<ArgumentAssessment>,
    pub con: Vec<ArgumentAssessment>,
    pub votes: Vec<NeutralVote>,
    pub synthesis: JudgmentSynthesis,
    pub audit: JudgmentAudit,
}

#[derive(Debug, Clone, Default)]
pub struct JudgmentOptions {
    pub minimum_quorum: Option<usize>,
    pub now: Option<String>,
}

pub fn judge_role_instructions(role: JudgeRole) -> &'static str {
    match role {
        JudgeRole::Pro => "Argue the strongest evidence-grounded case in favor of the idea. You see only the idea, the evidence bundle, and your own judge id. Do not assume, request, or reference any other judge group's arguments or identities.",
        JudgeRole::Con => "Argue the strongest evidence-grounded case against the idea. You see only the idea, the evidence bundle, and your own judge id. Do not assume, request, or reference any other judge group's arguments or identities.",
        JudgeRole::Neutral => "Evaluate the idea using only the idea and the evidence bundle. No pro or con arguments are provided. Vote adopt, reject, or defer. Cite evidence ids, state conditions, and name risks. Your vote is independent and must not be coordinated with any other evaluator.",
    }
}

enum RunResult<T> {
    Ok(T),
    Missing {
        judge_id: String,
        role: JudgeRole,
        reason: String,
    },
    Invalid {
        judge_id: String,
        role: JudgeRole,
        reason: String,
    },
}

pub fn evaluate_idea(
    input: &JudgmentInput,
    groups: &JudgmentGroups<'_>,
    options: &JudgmentOptions,
) -> Result<JudgmentResult> {
    let normalized = normalize_input(input)?;
    let minimum_quorum = options
        .minimum_quorum
        .unwrap_or(DEFAULT_MINIMUM_NEUTRAL_QUORUM);
    validate_groups(groups, minimum_quorum)?;

    let evidence_hash = hash_value(&serde_json::to_value(&normalized.evidence)?);
    let input_hash = hash_value(&serde_json::to_value(&normalized)?);

    let pro_contexts: Vec<JudgeContext> = groups
        .pro
        .iter()
        .enumerate()
        .map(|(index, _)| make_context(JudgeRole::Pro, index + 1, &normalized, &evidence_hash))
        .collect();
    let con_contexts: Vec<JudgeContext> = groups
        .con
        .iter()
        .enumerate()
        .map(|(index, _)| make_context(JudgeRole::Con, index + 1, &normalized, &evidence_hash))
        .collect();
    let neutral_contexts: Vec<JudgeContext> = groups
        .neutral
        .iter()
        .enumerate()
        .map(|(index, _)| make_context(JudgeRole::Neutral, index + 1, &normalized, &evidence_hash))
        .collect();

    let pro_runs: Vec<RunResult<ArgumentAssessment>> = groups
        .pro
        .iter()
        .zip(pro_contexts.iter())
        .map(|(executor, context)| run_assessment(*executor, context))
        .collect();
    let con_runs: Vec<RunResult<ArgumentAssessment>> = groups
        .con
        .iter()
        .zip(con_contexts.iter())
        .map(|(executor, context)| run_assessment(*executor, context))
        .collect();
    let neutral_runs: Vec<RunResult<NeutralVote>> = groups
        .neutral
        .iter()
        .zip(neutral_contexts.iter())
        .map(|(executor, context)| run_vote(*executor, context))
        .collect();

    let pro: Vec<ArgumentAssessment> = pro_runs
        .iter()
        .filter_map(|run| match run {
            RunResult::Ok(value) => Some(value.clone()),
            _ => None,
        })
        .collect();
    let con: Vec<ArgumentAssessment> = con_runs
        .iter()
        .filter_map(|run| match run {
            RunResult::Ok(value) => Some(value.clone()),
            _ => None,
        })
        .collect();
    let votes: Vec<NeutralVote> = neutral_runs
        .iter()
        .filter_map(|run| match run {
            RunResult::Ok(value) => Some(value.clone()),
            _ => None,
        })
        .collect();

    let mut missing = Vec::new();
    let mut invalid = Vec::new();
    fn record<T>(
        run: &RunResult<T>,
        missing: &mut Vec<JudgmentIssue>,
        invalid: &mut Vec<JudgmentIssue>,
    ) {
        match run {
            RunResult::Missing {
                judge_id,
                role,
                reason,
            } => missing.push(JudgmentIssue {
                judge_id: judge_id.clone(),
                role: *role,
                reason: reason.clone(),
            }),
            RunResult::Invalid {
                judge_id,
                role,
                reason,
            } => invalid.push(JudgmentIssue {
                judge_id: judge_id.clone(),
                role: *role,
                reason: reason.clone(),
            }),
            RunResult::Ok(_) => {}
        }
    }
    for run in &pro_runs {
        record(run, &mut missing, &mut invalid);
    }
    for run in &con_runs {
        record(run, &mut missing, &mut invalid);
    }
    for run in &neutral_runs {
        record(run, &mut missing, &mut invalid);
    }

    let correlated = detect_correlated_risks(groups, &votes);
    let status = if missing.is_empty() && invalid.is_empty() {
        "complete".to_string()
    } else {
        "partial".to_string()
    };
    let synthesis = synthesize(
        &pro,
        &con,
        &votes,
        minimum_quorum,
        &missing,
        &invalid,
        &correlated.risks,
    );

    let audit = JudgmentAudit {
        input_hash,
        evidence_hash,
        isolation: JudgmentIsolation {
            pro_contexts: pro_contexts.len(),
            con_contexts: con_contexts.len(),
            neutral_contexts: neutral_contexts.len(),
            cross_group_exposure: false,
            neutral_saw_arguments: false,
        },
        missing,
        invalid,
        correlated_risks: correlated.risks,
        models: correlated.models,
    };

    Ok(JudgmentResult {
        schema_version: JUDGMENT_SCHEMA_VERSION,
        evaluated_at: options.now.clone().unwrap_or_else(iso_now),
        status,
        pro,
        con,
        votes,
        synthesis,
        audit,
    })
}

fn make_context(
    role: JudgeRole,
    slot: usize,
    input: &JudgmentInput,
    evidence_hash: &str,
) -> JudgeContext {
    JudgeContext {
        judge_id: format!("{}-{}", role.as_str(), slot),
        role,
        slot,
        idea: input.idea.clone(),
        evidence: input.evidence.clone(),
        evidence_hash: evidence_hash.to_string(),
        instructions: judge_role_instructions(role).to_string(),
    }
}

fn run_assessment(
    executor: &dyn JudgeExecutor,
    context: &JudgeContext,
) -> RunResult<ArgumentAssessment> {
    match executor.execute(context) {
        Err(error) => RunResult::Missing {
            judge_id: context.judge_id.clone(),
            role: context.role,
            reason: error.to_string(),
        },
        Ok(Value::Null) => RunResult::Missing {
            judge_id: context.judge_id.clone(),
            role: context.role,
            reason: "executor returned no assessment".to_string(),
        },
        Ok(raw) => match parse_assessment(&raw, context) {
            Ok(value) => RunResult::Ok(value),
            Err(reason) => RunResult::Invalid {
                judge_id: context.judge_id.clone(),
                role: context.role,
                reason,
            },
        },
    }
}

fn run_vote(executor: &dyn JudgeExecutor, context: &JudgeContext) -> RunResult<NeutralVote> {
    match executor.execute(context) {
        Err(error) => RunResult::Missing {
            judge_id: context.judge_id.clone(),
            role: context.role,
            reason: error.to_string(),
        },
        Ok(Value::Null) => RunResult::Missing {
            judge_id: context.judge_id.clone(),
            role: context.role,
            reason: "executor returned no vote".to_string(),
        },
        Ok(raw) => match parse_vote(&raw, context) {
            Ok(value) => RunResult::Ok(value),
            Err(reason) => RunResult::Invalid {
                judge_id: context.judge_id.clone(),
                role: context.role,
                reason,
            },
        },
    }
}

fn parse_assessment(
    raw: &Value,
    context: &JudgeContext,
) -> std::result::Result<ArgumentAssessment, String> {
    let object = raw
        .as_object()
        .ok_or_else(|| "assessment must be an object".to_string())?;
    if object.get("judgeId").and_then(Value::as_str) != Some(context.judge_id.as_str()) {
        return Err("judgeId does not match the assigned judge".to_string());
    }
    if context.role != JudgeRole::Pro && context.role != JudgeRole::Con {
        return Err("assessment context must be pro or con".to_string());
    }
    if object.get("role").and_then(Value::as_str) != Some(context.role.as_str()) {
        return Err("role does not match the assigned judge role".to_string());
    }
    let conclusion = match object.get("conclusion").and_then(Value::as_str) {
        Some("strong") => AssessmentConclusion::Strong,
        Some("weak") => AssessmentConclusion::Weak,
        Some("mixed") => AssessmentConclusion::Mixed,
        _ => return Err("conclusion must be strong, weak, or mixed".to_string()),
    };
    let confidence = object
        .get("confidence")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value >= 0.0 && *value <= 1.0)
        .ok_or_else(|| "confidence must be a number between 0 and 1".to_string())?;
    let arguments = parse_string_array(object.get("arguments"), "arguments", true)?;
    let evidence_refs = parse_evidence_refs(object.get("evidenceRefs"), context)?;
    let assumptions = parse_string_array(object.get("assumptions"), "assumptions", false)?;
    let unknowns = parse_string_array(object.get("unknowns"), "unknowns", false)?;
    Ok(ArgumentAssessment {
        judge_id: context.judge_id.clone(),
        role: context.role,
        conclusion,
        confidence,
        arguments,
        evidence_refs,
        assumptions,
        unknowns,
    })
}

fn parse_vote(raw: &Value, context: &JudgeContext) -> std::result::Result<NeutralVote, String> {
    let object = raw
        .as_object()
        .ok_or_else(|| "vote must be an object".to_string())?;
    if object.get("judgeId").and_then(Value::as_str) != Some(context.judge_id.as_str()) {
        return Err("judgeId does not match the assigned judge".to_string());
    }
    let vote = match object.get("vote").and_then(Value::as_str) {
        Some("adopt") => NeutralVoteValue::Adopt,
        Some("reject") => NeutralVoteValue::Reject,
        Some("defer") => NeutralVoteValue::Defer,
        _ => return Err("vote must be adopt, reject, or defer".to_string()),
    };
    let confidence = object
        .get("confidence")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value >= 0.0 && *value <= 1.0)
        .ok_or_else(|| "confidence must be a number between 0 and 1".to_string())?;
    let rationale = object
        .get("rationale")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "rationale must be a non-empty string".to_string())?;
    let evidence_refs = parse_evidence_refs(object.get("evidenceRefs"), context)?;
    let conditions = parse_string_array(object.get("conditions"), "conditions", false)?;
    let risks = parse_string_array(object.get("risks"), "risks", false)?;
    Ok(NeutralVote {
        judge_id: context.judge_id.clone(),
        vote,
        confidence,
        rationale: rationale.to_string(),
        evidence_refs,
        conditions,
        risks,
    })
}

fn parse_string_array(
    value: Option<&Value>,
    field: &str,
    require_non_empty: bool,
) -> std::result::Result<Vec<String>, String> {
    let Some(Value::Array(items)) = value else {
        return Err(format!("{field} must be an array of strings"));
    };
    let mut result = Vec::new();
    for item in items {
        let Some(text) = item.as_str() else {
            return Err(format!("{field} must contain non-empty strings"));
        };
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(format!("{field} must contain non-empty strings"));
        }
        result.push(trimmed.to_string());
    }
    if require_non_empty && result.is_empty() {
        return Err(format!("{field} must contain at least one item"));
    }
    Ok(result)
}

fn parse_evidence_refs(
    value: Option<&Value>,
    context: &JudgeContext,
) -> std::result::Result<Vec<String>, String> {
    let Some(Value::Array(items)) = value else {
        return Err("evidenceRefs must be an array of evidence ids".to_string());
    };
    let known: BTreeSet<&str> = context
        .evidence
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    let mut refs = BTreeSet::new();
    for item in items {
        let Some(text) = item.as_str() else {
            return Err("evidenceRefs must contain non-empty ids".to_string());
        };
        let id = text.trim();
        if id.is_empty() {
            return Err("evidenceRefs must contain non-empty ids".to_string());
        }
        if !known.contains(id) {
            return Err(format!("unknown evidence id: {id}"));
        }
        refs.insert(id.to_string());
    }
    Ok(refs.into_iter().collect())
}

fn synthesize(
    pro: &[ArgumentAssessment],
    con: &[ArgumentAssessment],
    votes: &[NeutralVote],
    minimum_quorum: usize,
    missing: &[JudgmentIssue],
    invalid: &[JudgmentIssue],
    correlated_risks: &[String],
) -> JudgmentSynthesis {
    let mut counts = BTreeMap::new();
    counts.insert(NeutralVoteValue::Adopt, 0usize);
    counts.insert(NeutralVoteValue::Reject, 0usize);
    counts.insert(NeutralVoteValue::Defer, 0usize);
    for vote in votes {
        if let Some(count) = counts.get_mut(&vote.vote) {
            *count += 1;
        }
    }
    let valid = votes.len();
    let quorum_met = valid >= minimum_quorum;
    let majority = if valid == 0 { 0 } else { valid / 2 + 1 };
    let mut verdict = NeutralVoteValue::Defer;
    if quorum_met {
        if counts[&NeutralVoteValue::Adopt] >= majority {
            verdict = NeutralVoteValue::Adopt;
        } else if counts[&NeutralVoteValue::Reject] >= majority {
            verdict = NeutralVoteValue::Reject;
        }
    }
    let matching_votes: Vec<&NeutralVote> =
        votes.iter().filter(|vote| vote.vote == verdict).collect();
    let max_count = counts.values().copied().max().unwrap_or(0);
    let agreement = if valid == 0 {
        0.0
    } else if quorum_met {
        matching_votes.len() as f64 / valid as f64
    } else {
        max_count as f64 / valid as f64
    };
    let average_confidence = if matching_votes.is_empty() {
        0.0
    } else {
        matching_votes
            .iter()
            .map(|vote| vote.confidence)
            .sum::<f64>()
            / matching_votes.len() as f64
    };
    let penalty = (if !missing.is_empty() || !invalid.is_empty() {
        0.7
    } else {
        1.0
    }) * (if correlated_risks.is_empty() {
        1.0
    } else {
        0.8
    });
    let confidence = if quorum_met {
        round(clamp(agreement * average_confidence * penalty, 0.0, 1.0), 2)
    } else {
        0.0
    };

    let mut uncertainty = Vec::new();
    if !quorum_met {
        uncertainty.push(format!(
            "insufficient quorum: {valid} of {NEUTRAL_EVALUATOR_COUNT} valid votes; at least {minimum_quorum} required"
        ));
    } else if verdict == NeutralVoteValue::Defer {
        if counts[&NeutralVoteValue::Defer] == valid {
            uncertainty.push("all valid neutral votes deferred".to_string());
        } else {
            uncertainty.push(format!(
                "no majority: adopt {}, reject {}, defer {}",
                counts[&NeutralVoteValue::Adopt],
                counts[&NeutralVoteValue::Reject],
                counts[&NeutralVoteValue::Defer]
            ));
        }
    }
    if valid < NEUTRAL_EVALUATOR_COUNT {
        uncertainty.push(format!(
            "only {valid} of {NEUTRAL_EVALUATOR_COUNT} neutral votes were valid"
        ));
    }
    if !missing.is_empty() || !invalid.is_empty() {
        uncertainty.push(format!(
            "partial evaluation: {} missing, {} invalid",
            missing.len(),
            invalid.len()
        ));
    }
    if !correlated_risks.is_empty() {
        uncertainty.push(format!(
            "correlated reasoning risk: {}",
            correlated_risks.join(", ")
        ));
    }
    let low_confidence = votes.iter().filter(|vote| vote.confidence < 0.6).count();
    if low_confidence > 0 {
        uncertainty.push(format!(
            "{low_confidence} neutral vote(s) reported confidence below 0.6"
        ));
    }

    let mut limitations = vec![
        "This workflow supports a decision; it does not guarantee that the idea is correct.".to_string(),
        "Neutral evaluators see only the idea and evidence bundle; pro and con arguments are recorded after voting and do not influence neutral votes.".to_string(),
    ];
    if !missing.is_empty() || !invalid.is_empty() {
        limitations.push(
            "Missing or invalid assessments reduce confidence and may force a defer verdict."
                .to_string(),
        );
    }
    if !correlated_risks.is_empty() {
        limitations.push(
            "Correlated reasoning risk was detected; treat agreement as weaker evidence."
                .to_string(),
        );
    }

    let disagreement: Vec<JudgmentDisagreement> = votes
        .iter()
        .filter(|vote| vote.vote != verdict)
        .map(|vote| JudgmentDisagreement {
            judge_id: vote.judge_id.clone(),
            vote: vote.vote,
            rationale: vote.rationale.clone(),
        })
        .collect();

    JudgmentSynthesis {
        verdict,
        confidence,
        agreement: round(agreement, 2),
        quorum: JudgmentQuorum {
            valid,
            required: minimum_quorum,
            total: NEUTRAL_EVALUATOR_COUNT,
        },
        disagreement,
        uncertainty,
        evidence_refs: unique_strings(
            &votes
                .iter()
                .flat_map(|vote| vote.evidence_refs.clone())
                .collect::<Vec<_>>(),
        ),
        strongest_pro: strongest_arguments(pro),
        strongest_con: strongest_arguments(con),
        conditions: unique_strings(
            &votes
                .iter()
                .flat_map(|vote| vote.conditions.clone())
                .collect::<Vec<_>>(),
        ),
        limitations,
    }
}

fn strongest_arguments(assessments: &[ArgumentAssessment]) -> Vec<String> {
    let mut ordered: Vec<&ArgumentAssessment> = assessments.iter().collect();
    ordered.sort_by(|left, right| {
        right
            .confidence
            .partial_cmp(&left.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.judge_id.cmp(&right.judge_id))
    });
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for assessment in ordered {
        for argument in &assessment.arguments {
            if seen.insert(argument.clone()) {
                result.push(argument.clone());
                if result.len() >= 3 {
                    return result;
                }
            }
        }
    }
    result
}

struct Correlated {
    risks: Vec<String>,
    models: BTreeMap<String, usize>,
}

fn detect_correlated_risks(groups: &JudgmentGroups<'_>, votes: &[NeutralVote]) -> Correlated {
    let mut models: BTreeMap<String, usize> = BTreeMap::new();
    let mut explicit_models: BTreeMap<String, usize> = BTreeMap::new();
    for executor in &groups.neutral {
        let model = executor
            .model()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("unspecified");
        *models.entry(model.to_string()).or_insert(0) += 1;
        if let Some(explicit) = executor
            .model()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            *explicit_models.entry(explicit.to_string()).or_insert(0) += 1;
        }
    }
    let mut risks = BTreeSet::new();
    if explicit_models.values().any(|count| *count > 1) {
        risks.insert("shared-model".to_string());
    }
    let mut rationales: BTreeMap<String, usize> = BTreeMap::new();
    for vote in votes {
        let normalized = normalize_text(&vote.rationale);
        *rationales.entry(normalized).or_insert(0) += 1;
    }
    if rationales.values().any(|count| *count > 1) {
        risks.insert("duplicate-rationale".to_string());
    }
    if votes.len() > 1 {
        let evidence_sets: BTreeSet<String> = votes
            .iter()
            .map(|vote| {
                let mut refs = vote.evidence_refs.clone();
                refs.sort();
                refs.join("|")
            })
            .collect();
        if evidence_sets.len() == 1
            && votes
                .first()
                .is_some_and(|vote| vote.evidence_refs.len() <= 1)
        {
            risks.insert("single-evidence-dependence".to_string());
        }
    }
    Correlated {
        risks: risks.into_iter().collect(),
        models,
    }
}

fn validate_groups(groups: &JudgmentGroups<'_>, minimum_quorum: usize) -> Result<()> {
    if !(1..=NEUTRAL_EVALUATOR_COUNT).contains(&minimum_quorum) {
        return Err(NixError::new(format!(
            "minimumQuorum must be an integer between 1 and {NEUTRAL_EVALUATOR_COUNT}."
        )));
    }
    if groups.pro.is_empty() {
        return Err(NixError::new("At least one pro judge is required."));
    }
    if groups.con.is_empty() {
        return Err(NixError::new("At least one con judge is required."));
    }
    if groups.neutral.len() != NEUTRAL_EVALUATOR_COUNT {
        return Err(NixError::new(format!(
            "Exactly five neutral evaluators are required; received {}.",
            groups.neutral.len()
        )));
    }
    let mut ids = BTreeSet::new();
    for executor in groups
        .pro
        .iter()
        .chain(groups.con.iter())
        .chain(groups.neutral.iter())
    {
        let id = executor.id();
        if id.trim().is_empty() {
            return Err(NixError::new(
                "Every judge executor requires a non-empty id.",
            ));
        }
        let trimmed = id.trim().to_string();
        if !ids.insert(trimmed.clone()) {
            return Err(NixError::new(format!(
                "Judge executor ids must be unique: {trimmed}."
            )));
        }
    }
    Ok(())
}

fn normalize_input(input: &JudgmentInput) -> Result<JudgmentInput> {
    let idea = normalize_idea(&input.idea)?;
    if input.evidence.is_empty() {
        return Err(NixError::new("At least one evidence item is required."));
    }
    let mut evidence: Vec<EvidenceItem> = input
        .evidence
        .iter()
        .map(normalize_evidence)
        .collect::<Result<Vec<_>>>()?;
    evidence.sort_by(|left, right| left.id.cmp(&right.id));
    let mut ids = BTreeSet::new();
    for item in &evidence {
        if !ids.insert(item.id.clone()) {
            return Err(NixError::new(format!(
                "Evidence ids must be unique: {}.",
                item.id
            )));
        }
    }
    Ok(JudgmentInput { idea, evidence })
}

fn normalize_idea(idea: &JudgmentIdea) -> Result<JudgmentIdea> {
    let title = require_text(&idea.title, "Idea title")?;
    let statement = require_text(&idea.statement, "Idea statement")?;
    let constraints = match &idea.constraints {
        None => None,
        Some(items) => Some(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| require_text(item, &format!("Idea constraint {}", index + 1)))
                .collect::<Result<Vec<_>>>()?,
        ),
    };
    Ok(JudgmentIdea {
        title,
        statement,
        constraints,
    })
}

fn normalize_evidence(item: &EvidenceItem) -> Result<EvidenceItem> {
    let id = require_text(&item.id, "Evidence id")?;
    let claim = require_text(&item.claim, &format!("Evidence {id} claim"))?;
    let source = require_text(&item.source, &format!("Evidence {id} source"))?;
    let retrieved_at = match &item.retrieved_at {
        None => None,
        Some(value) => Some(require_text(value, &format!("Evidence {id} retrievedAt"))?),
    };
    Ok(EvidenceItem {
        id,
        claim,
        source,
        kind: item.kind,
        retrieved_at,
    })
}

fn require_text(value: &str, label: &str) -> Result<String> {
    if value.trim().is_empty() {
        Err(NixError::new(format!(
            "{label} must be a non-empty string."
        )))
    } else {
        Ok(value.trim().to_string())
    }
}

fn hash_value(value: &Value) -> String {
    sha256_hex_str(&serde_json::to_string(value).unwrap_or_default())
}

fn normalize_text(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn unique_strings(values: &[String]) -> Vec<String> {
    let set: BTreeSet<String> = values.iter().cloned().collect();
    set.into_iter().collect()
}

fn clamp(value: f64, minimum: f64, maximum: f64) -> f64 {
    value.max(minimum).min(maximum)
}

fn round(value: f64, digits: u32) -> f64 {
    let factor = 10_f64.powi(digits as i32);
    (value * factor).round() / factor
}
