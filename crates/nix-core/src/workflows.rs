use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::WorkflowSettings;
use crate::error::{NixError, Result};
use crate::paths::{is_missing_error, iso_now, Environment};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkflowKind {
    Sdd,
    Tdd,
}

impl WorkflowKind {
    pub fn as_str(self) -> &'static str {
        match self {
            WorkflowKind::Sdd => "sdd",
            WorkflowKind::Tdd => "tdd",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "sdd" => Some(WorkflowKind::Sdd),
            "tdd" => Some(WorkflowKind::Tdd),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkflowStatus {
    Active,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkflowStepStatus {
    Pending,
    Done,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStepRecord {
    pub id: String,
    pub status: WorkflowStepStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRecord {
    pub schema_version: u32,
    pub id: String,
    pub kind: WorkflowKind,
    pub title: String,
    pub status: WorkflowStatus,
    pub current_step: Option<String>,
    pub steps: Vec<WorkflowStepRecord>,
    pub created_at: String,
    pub updated_at: String,
}

pub fn workflow_step_ids(kind: WorkflowKind) -> &'static [&'static str] {
    match kind {
        WorkflowKind::Sdd => &[
            "idea",
            "clarification",
            "specification",
            "tasks",
            "handoff",
            "verification",
        ],
        WorkflowKind::Tdd => &["test-identification", "red", "green", "refactor", "proof"],
    }
}

pub fn is_workflow_kind(value: Option<&str>) -> bool {
    matches!(value, Some("sdd") | Some("tdd"))
}

pub fn settings_enabled(settings: &WorkflowSettings, kind: WorkflowKind) -> bool {
    match kind {
        WorkflowKind::Sdd => settings.sdd,
        WorkflowKind::Tdd => settings.tdd,
    }
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub fn create_workflow(kind: WorkflowKind, title: &str) -> Result<WorkflowRecord> {
    let normalized_title = title.trim();
    if normalized_title.is_empty() {
        return Err(NixError::new("A workflow title is required."));
    }
    let now = iso_now();
    let steps: Vec<WorkflowStepRecord> = workflow_step_ids(kind)
        .iter()
        .map(|id| WorkflowStepRecord {
            id: (*id).to_string(),
            status: WorkflowStepStatus::Pending,
            evidence: None,
            reason: None,
            completed_at: None,
        })
        .collect();
    Ok(WorkflowRecord {
        schema_version: 1,
        id: uuid::Uuid::new_v4().to_string(),
        kind,
        title: normalized_title.to_string(),
        status: WorkflowStatus::Active,
        current_step: steps.first().map(|step| step.id.clone()),
        steps,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn advance_workflow(record: &WorkflowRecord, evidence: &str) -> Result<WorkflowRecord> {
    if record.status == WorkflowStatus::Completed {
        return Err(NixError::new("Workflow is already complete."));
    }
    let normalized_evidence = evidence.trim();
    if normalized_evidence.is_empty() {
        return Err(NixError::new(
            "Evidence is required to advance a workflow step.",
        ));
    }
    let index = record
        .steps
        .iter()
        .position(|step| Some(&step.id) == record.current_step.as_ref())
        .ok_or_else(|| {
            NixError::new(format!(
                "Workflow has an unknown current step: {}",
                record
                    .current_step
                    .clone()
                    .unwrap_or_else(|| "null".to_string())
            ))
        })?;
    complete_current_step(record, index, |step| WorkflowStepRecord {
        status: WorkflowStepStatus::Done,
        evidence: Some(normalized_evidence.to_string()),
        completed_at: Some(iso_now()),
        ..step.clone()
    })
}

pub fn skip_workflow_step(record: &WorkflowRecord, reason: &str) -> Result<WorkflowRecord> {
    if record.status == WorkflowStatus::Completed {
        return Err(NixError::new("Workflow is already complete."));
    }
    let normalized_reason = reason.trim();
    if normalized_reason.is_empty() {
        return Err(NixError::new("A reason is required to skip the RED step."));
    }
    if record.kind != WorkflowKind::Tdd || record.current_step.as_deref() != Some("red") {
        return Err(NixError::new(
            "Only the TDD RED step can be skipped when a meaningful test is unavailable.",
        ));
    }
    let index = record
        .steps
        .iter()
        .position(|step| step.id == "red")
        .ok_or_else(|| NixError::new("Workflow has no current step."))?;
    complete_current_step(record, index, |step| WorkflowStepRecord {
        status: WorkflowStepStatus::Skipped,
        reason: Some(normalized_reason.to_string()),
        completed_at: Some(iso_now()),
        ..step.clone()
    })
}

pub fn describe_next_action(record: &WorkflowRecord) -> String {
    if record.status == WorkflowStatus::Completed || record.current_step.is_none() {
        return "Workflow complete; no further step is required.".to_string();
    }
    format!(
        "Current step: {}. Record evidence and run workflow:advance --id={} --evidence=\"...\" --yes.",
        record.current_step.as_deref().unwrap_or("none"),
        record.id
    )
}

fn complete_current_step<F>(
    record: &WorkflowRecord,
    index: usize,
    update: F,
) -> Result<WorkflowRecord>
where
    F: Fn(&WorkflowStepRecord) -> WorkflowStepRecord,
{
    if index >= record.steps.len() {
        return Err(NixError::new("Workflow has no current step."));
    }
    let steps: Vec<WorkflowStepRecord> = record
        .steps
        .iter()
        .enumerate()
        .map(|(position, step)| {
            if position == index {
                update(step)
            } else {
                step.clone()
            }
        })
        .collect();
    let next = steps
        .iter()
        .find(|step| step.status == WorkflowStepStatus::Pending);
    Ok(WorkflowRecord {
        status: if next.is_some() {
            WorkflowStatus::Active
        } else {
            WorkflowStatus::Completed
        },
        current_step: next.map(|step| step.id.clone()),
        steps,
        updated_at: iso_now(),
        ..record.clone()
    })
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

pub fn get_workflows_directory(env: &Environment, root: &Path) -> PathBuf {
    env.project_workflows_directory(root)
}

pub fn workflow_record_path(env: &Environment, root: &Path, id: &str) -> Result<PathBuf> {
    let pattern = Regex::new(r"^[A-Za-z0-9][A-Za-z0-9-]*$").expect("valid workflow id regex");
    if !pattern.is_match(id) {
        return Err(NixError::new(format!("Invalid workflow id: {id}")));
    }
    Ok(get_workflows_directory(env, root).join(format!("{id}.json")))
}

pub fn save_workflow_record(
    env: &Environment,
    root: &Path,
    record: &WorkflowRecord,
) -> Result<String> {
    let validated = validate_workflow_record(&serde_json::to_value(record)?)?;
    let file = workflow_record_path(env, root, &validated.id)?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&validated)?;
    text.push('\n');
    std::fs::write(&file, text)?;
    Ok(file.to_string_lossy().to_string())
}

pub fn load_workflow_record(env: &Environment, root: &Path, id: &str) -> Result<WorkflowRecord> {
    let file = workflow_record_path(env, root, id)?;
    let raw = std::fs::read_to_string(&file)?;
    let value: Value = serde_json::from_str(&raw)
        .map_err(|_| NixError::new(format!("Invalid workflow JSON at {}", file.display())))?;
    validate_workflow_record(&value)
}

pub fn list_workflow_records(env: &Environment, root: &Path) -> Result<Vec<WorkflowRecord>> {
    let directory = get_workflows_directory(env, root);
    let entries = match std::fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if is_missing_error(&error) => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    let mut records = Vec::new();
    for entry in names {
        let id = entry.trim_end_matches(".json");
        records.push(load_workflow_record(env, root, id)?);
    }
    records.sort_by(|left, right| left.created_at.cmp(&right.created_at));
    Ok(records)
}

pub fn validate_workflow_record(value: &Value) -> Result<WorkflowRecord> {
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Workflow record must be a JSON object"))?;
    match object.get("schemaVersion") {
        Some(Value::Number(number)) if number.as_u64() == Some(1) => {}
        other => {
            return Err(NixError::new(format!(
                "Unsupported workflow schema version: {}",
                shown_value(other)
            )))
        }
    }
    let kind = match object.get("kind").and_then(Value::as_str) {
        Some("sdd") => WorkflowKind::Sdd,
        Some("tdd") => WorkflowKind::Tdd,
        other => {
            return Err(NixError::new(format!(
                "Unsupported workflow kind: {}",
                other.unwrap_or("undefined")
            )))
        }
    };
    let id_pattern = Regex::new(r"^[A-Za-z0-9][A-Za-z0-9-]*$").expect("valid workflow id regex");
    let id = object
        .get("id")
        .and_then(Value::as_str)
        .filter(|value| id_pattern.is_match(value))
        .ok_or_else(|| NixError::new("Workflow record has an invalid id"))?;
    let title = object
        .get("title")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| NixError::new("Workflow record has no title"))?;
    let status = match object.get("status").and_then(Value::as_str) {
        Some("active") => WorkflowStatus::Active,
        Some("completed") => WorkflowStatus::Completed,
        _ => return Err(NixError::new("Workflow record has an invalid status")),
    };
    let steps_raw = object
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| NixError::new("Workflow record has no steps"))?;
    let created_at = object
        .get("createdAt")
        .and_then(Value::as_str)
        .ok_or_else(|| NixError::new("Workflow record has invalid timestamps"))?;
    let updated_at = object
        .get("updatedAt")
        .and_then(Value::as_str)
        .ok_or_else(|| NixError::new("Workflow record has invalid timestamps"))?;
    let expected_ids = workflow_step_ids(kind);
    if steps_raw.len() != expected_ids.len() {
        return Err(NixError::new(format!(
            "Workflow {id} does not contain the expected {} steps",
            kind.as_str()
        )));
    }
    let mut steps = Vec::new();
    for (index, step) in steps_raw.iter().enumerate() {
        steps.push(validate_step(step, expected_ids[index])?);
    }
    let pending: Vec<&WorkflowStepRecord> = steps
        .iter()
        .filter(|step| step.status == WorkflowStepStatus::Pending)
        .collect();
    let current_step = object.get("currentStep").and_then(Value::as_str);
    match status {
        WorkflowStatus::Completed => {
            if current_step.is_some() || !pending.is_empty() {
                return Err(NixError::new(
                    "Completed workflow must have no pending step",
                ));
            }
        }
        WorkflowStatus::Active => {
            let Some(current) = current_step else {
                return Err(NixError::new(
                    "Active workflow must name a pending current step",
                ));
            };
            if !steps
                .iter()
                .any(|step| step.id == current && step.status == WorkflowStepStatus::Pending)
            {
                return Err(NixError::new(
                    "Active workflow must name a pending current step",
                ));
            }
            let current_index = steps.iter().position(|step| step.id == current);
            if let Some(first_pending) = pending.first() {
                let pending_index = steps.iter().position(|step| step.id == first_pending.id);
                if current_index != pending_index {
                    return Err(NixError::new(
                        "Workflow steps must advance in their declared order",
                    ));
                }
            }
        }
    }
    Ok(WorkflowRecord {
        schema_version: 1,
        id: id.to_string(),
        kind,
        title: title.to_string(),
        status,
        current_step: current_step.map(str::to_string),
        steps,
        created_at: created_at.to_string(),
        updated_at: updated_at.to_string(),
    })
}

fn validate_step(value: &Value, expected_id: &str) -> Result<WorkflowStepRecord> {
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Workflow step must be an object"))?;
    let id = object.get("id").and_then(Value::as_str);
    if id != Some(expected_id) {
        return Err(NixError::new(format!(
            "Workflow step {} is out of order; expected {expected_id}",
            object
                .get("id")
                .map(|value| shown_value(Some(value)))
                .unwrap_or_else(|| "undefined".to_string())
        )));
    }
    let status = match object.get("status").and_then(Value::as_str) {
        Some("pending") => WorkflowStepStatus::Pending,
        Some("done") => WorkflowStepStatus::Done,
        Some("skipped") => WorkflowStepStatus::Skipped,
        _ => {
            return Err(NixError::new(format!(
                "Workflow step {expected_id} has an invalid status"
            )))
        }
    };
    let evidence = optional_string(object.get("evidence"), || {
        format!("Workflow step {expected_id} has invalid evidence")
    })?;
    let reason = optional_string(object.get("reason"), || {
        format!("Workflow step {expected_id} has invalid reason")
    })?;
    let completed_at = optional_string(object.get("completedAt"), || {
        format!("Workflow step {expected_id} has invalid completion time")
    })?;
    Ok(WorkflowStepRecord {
        id: expected_id.to_string(),
        status,
        evidence,
        reason,
        completed_at,
    })
}

fn optional_string<F: FnOnce() -> String>(
    value: Option<&Value>,
    error: F,
) -> Result<Option<String>> {
    match value {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(NixError::new(error())),
    }
}

fn shown_value(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(other) => other.to_string(),
        None => "undefined".to_string(),
    }
}
