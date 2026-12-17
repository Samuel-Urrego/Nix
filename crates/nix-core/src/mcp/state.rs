use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{NixError, Result};
use crate::paths::{read_optional_string, write_json_pretty, Agent, Environment};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedMcpRecord {
    pub id: String,
    pub agent: Agent,
    pub spec_hash: String,
    pub installed_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedMcpState {
    pub schema_version: u32,
    pub entries: BTreeMap<String, ManagedMcpRecord>,
}

impl Default for ManagedMcpState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            entries: BTreeMap::new(),
        }
    }
}

pub fn managed_mcp_key(agent: Agent, id: &str) -> String {
    format!("{agent}:{id}")
}

pub fn managed_mcp_state_path(env: &Environment) -> PathBuf {
    env.managed_mcp_path()
}

pub fn read_managed_mcp_state(env: &Environment) -> Result<ManagedMcpState> {
    let file = managed_mcp_state_path(env);
    let Some(raw) = read_optional_string(&file)? else {
        return Ok(ManagedMcpState::default());
    };
    let value: Value = serde_json::from_str(&raw).map_err(|_| {
        NixError::new(format!(
            "Invalid managed MCP state JSON at {}",
            file.display()
        ))
    })?;
    validate_managed_mcp_state(&value)
}

pub fn write_managed_mcp_state(env: &Environment, state: &ManagedMcpState) -> Result<()> {
    let value = serde_json::to_value(state)?;
    let validated = validate_managed_mcp_state(&value)?;
    write_json_pretty(&managed_mcp_state_path(env), &validated)
}

pub fn validate_managed_mcp_state(value: &Value) -> Result<ManagedMcpState> {
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Managed MCP state must be a JSON object"))?;
    match object.get("schemaVersion") {
        Some(Value::Number(number)) if number.as_u64() == Some(1) => {}
        other => {
            let shown = match other {
                Some(Value::String(text)) => text.clone(),
                Some(Value::Number(number)) => number.to_string(),
                Some(Value::Null) => "null".to_string(),
                Some(Value::Bool(flag)) => flag.to_string(),
                None => "undefined".to_string(),
                Some(other) => other.to_string(),
            };
            return Err(NixError::new(format!(
                "Unsupported managed MCP schema version: {shown}"
            )));
        }
    }
    let entries_obj = object
        .get("entries")
        .and_then(Value::as_object)
        .ok_or_else(|| NixError::new("Managed MCP entries must be a JSON object"))?;
    let mut entries = BTreeMap::new();
    for (key, raw) in entries_obj {
        let entry = raw
            .as_object()
            .ok_or_else(|| NixError::new(format!("Invalid managed MCP entry: {key}")))?;
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| NixError::new(format!("Invalid managed MCP entry identity: {key}")))?;
        let agent = entry
            .get("agent")
            .and_then(Value::as_str)
            .and_then(Agent::parse)
            .ok_or_else(|| NixError::new(format!("Invalid managed MCP entry identity: {key}")))?;
        let spec_hash = entry
            .get("specHash")
            .and_then(Value::as_str)
            .ok_or_else(|| NixError::new(format!("Invalid managed MCP entry metadata: {key}")))?;
        let installed_at = entry
            .get("installedAt")
            .and_then(Value::as_str)
            .ok_or_else(|| NixError::new(format!("Invalid managed MCP entry metadata: {key}")))?;
        entries.insert(
            key.clone(),
            ManagedMcpRecord {
                id: id.to_string(),
                agent,
                spec_hash: spec_hash.to_string(),
                installed_at: installed_at.to_string(),
            },
        );
    }
    Ok(ManagedMcpState {
        schema_version: 1,
        entries,
    })
}
