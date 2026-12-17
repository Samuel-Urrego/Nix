use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{NixError, Result};
use crate::paths::{absolute_path, is_missing_error, read_optional_string, Environment};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NixConfig {
    pub project_name: String,
    pub default_architecture: String,
    pub reviewer_sources: Vec<String>,
    pub scan_roots: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_test_root: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub architecture_hints: Option<Vec<String>>,
    /// Model assigned to an installed agent, keyed `<target>:<agent-id>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_models: Option<BTreeMap<String, String>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for NixConfig {
    fn default() -> Self {
        Self {
            project_name: "Nix".to_string(),
            default_architecture: "simple-modular".to_string(),
            reviewer_sources: vec!["builtin".to_string()],
            scan_roots: vec![".".to_string()],
            preferred_test_root: None,
            architecture_hints: None,
            agent_models: None,
            extra: BTreeMap::new(),
        }
    }
}

impl NixConfig {
    pub fn flat_agent_models(&self) -> BTreeMap<String, String> {
        self.agent_models.clone().unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config: NixConfig,
    pub source: String,
}

pub fn load_nix_config(_base_directory: &Path, env: &Environment) -> Result<LoadedConfig> {
    let config_path = env.nix_config_path();
    let Some(raw) = read_optional_string(&config_path)? else {
        return Ok(LoadedConfig {
            config: NixConfig::default(),
            source: "default".to_string(),
        });
    };
    let parsed: Value = serde_json::from_str(&raw)?;
    let object = parsed.as_object().ok_or_else(|| {
        NixError::new(format!(
            "Nix config at {} must contain a JSON object.",
            config_path.display()
        ))
    })?;

    let mut extra = BTreeMap::new();
    for (key, value) in object {
        if !matches!(
            key.as_str(),
            "projectName"
                | "defaultArchitecture"
                | "reviewerSources"
                | "scanRoots"
                | "preferredTestRoot"
                | "architectureHints"
                | "agentModels"
        ) {
            extra.insert(key.clone(), value.clone());
        }
    }

    let string_field = |key: &str, default: &str| -> Result<String> {
        match object.get(key) {
            None => Ok(default.to_string()),
            Some(Value::String(value)) => Ok(value.clone()),
            Some(other) => Err(NixError::new(format!(
                "Nix config field {key} must be a string, got {other}"
            ))),
        }
    };
    let string_list_field = |key: &str, default: &[&str]| -> Result<Vec<String>> {
        match object.get(key) {
            None => Ok(default.iter().map(|value| value.to_string()).collect()),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| match item {
                    Value::String(value) => Ok(value.clone()),
                    other => Err(NixError::new(format!(
                        "Nix config field {key} must contain only strings, got {other}"
                    ))),
                })
                .collect(),
            Some(other) => Err(NixError::new(format!(
                "Nix config field {key} must be an array of strings, got {other}"
            ))),
        }
    };

    let config = NixConfig {
        project_name: string_field("projectName", &NixConfig::default().project_name)?,
        default_architecture: string_field(
            "defaultArchitecture",
            &NixConfig::default().default_architecture,
        )?,
        reviewer_sources: string_list_field("reviewerSources", &["builtin"])?,
        scan_roots: string_list_field("scanRoots", &["."])?,
        preferred_test_root: match object.get("preferredTestRoot") {
            Some(Value::String(value)) => Some(value.clone()),
            Some(Value::Null) | None => None,
            Some(other) => {
                return Err(NixError::new(format!(
                    "Nix config field preferredTestRoot must be a string, got {other}"
                )))
            }
        },
        architecture_hints: match object.get("architectureHints") {
            Some(Value::Array(items)) => Some(
                items
                    .iter()
                    .map(|item| match item {
                        Value::String(value) => Ok(value.clone()),
                        other => Err(NixError::new(format!(
                            "Nix config field architectureHints must contain only strings, got {other}"
                        ))),
                    })
                    .collect::<Result<Vec<_>>>()?,
            ),
            Some(Value::Null) | None => None,
            Some(other) => {
                return Err(NixError::new(format!(
                    "Nix config field architectureHints must be an array, got {other}"
                )))
            }
        },
        agent_models: match object.get("agentModels") {
            Some(Value::Object(map)) => {
                let mut models = BTreeMap::new();
                for (key, value) in map {
                    let Value::String(model) = value else {
                        return Err(NixError::new(format!(
                            "Nix config field agentModels must map strings to strings, got {value}"
                        )));
                    };
                    models.insert(key.clone(), model.clone());
                }
                Some(models)
            }
            Some(Value::Null) | None => None,
            Some(other) => {
                return Err(NixError::new(format!(
                    "Nix config field agentModels must be an object, got {other}"
                )))
            }
        },
        extra,
    };
    Ok(LoadedConfig {
        config,
        source: config_path.to_string_lossy().to_string(),
    })
}

#[derive(Debug, Clone, Default)]
pub struct ConfigOverrides {
    pub project_name: Option<String>,
    pub default_architecture: Option<String>,
    pub reviewer_sources: Option<Vec<String>>,
    pub scan_roots: Option<Vec<String>>,
    pub preferred_test_root: Option<String>,
    pub architecture_hints: Option<Vec<String>>,
    pub agent_models: Option<BTreeMap<String, String>>,
}

pub fn write_default_nix_config(
    base_directory: &Path,
    overrides: &ConfigOverrides,
    env: &Environment,
) -> Result<String> {
    let config_path = env.nix_config_path();
    let existing = load_nix_config(base_directory, env)?;
    let mut config = if existing.source == "default" {
        NixConfig::default()
    } else {
        existing.config
    };
    if let Some(value) = &overrides.project_name {
        config.project_name = value.clone();
    }
    if let Some(value) = &overrides.default_architecture {
        config.default_architecture = value.clone();
    }
    if let Some(value) = &overrides.reviewer_sources {
        config.reviewer_sources = value.clone();
    }
    if let Some(value) = &overrides.scan_roots {
        config.scan_roots = value.clone();
    }
    if let Some(value) = &overrides.preferred_test_root {
        config.preferred_test_root = Some(value.clone());
    }
    if let Some(value) = &overrides.architecture_hints {
        config.architecture_hints = Some(value.clone());
    }
    if let Some(value) = &overrides.agent_models {
        config.agent_models = Some(value.clone());
    }
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&config)?;
    text.push('\n');
    std::fs::write(&config_path, text)?;
    Ok(config_path.to_string_lossy().to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct WorkflowSettings {
    pub sdd: bool,
    pub tdd: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackState {
    pub schema_version: u32,
    pub selected_components: Vec<String>,
    pub agent_targets: Vec<String>,
    pub workflows: WorkflowSettings,
}

impl Default for StackState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            selected_components: Vec::new(),
            agent_targets: Vec::new(),
            workflows: WorkflowSettings::default(),
        }
    }
}

pub fn load_stack_state(file_path: &Path) -> Result<StackState> {
    let Some(raw) = read_optional_string(file_path)? else {
        return Ok(StackState::default());
    };
    let value: Value = serde_json::from_str(&raw).map_err(|_| {
        NixError::new(format!(
            "Invalid stack state JSON at {}",
            file_path.display()
        ))
    })?;
    validate_stack_state(&value)
}

pub fn save_stack_state(file_path: &Path, state: &StackState) -> Result<()> {
    let validated = validate_stack_state(&serde_json::to_value(state)?)?;
    if let Some(parent) = file_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let backup_path = Path::new(&format!("{}.bak", file_path.display())).to_path_buf();
    let mut has_backup = false;
    match std::fs::copy(file_path, &backup_path) {
        Ok(_) => has_backup = true,
        Err(error) if is_missing_error(&error) => {}
        Err(error) => return Err(error.into()),
    }
    let mut text = serde_json::to_string_pretty(&validated)?;
    text.push('\n');
    if let Err(error) = std::fs::write(file_path, text) {
        if has_backup {
            let _ = std::fs::copy(&backup_path, file_path);
        }
        return Err(error.into());
    }
    Ok(())
}

pub fn validate_stack_state(value: &Value) -> Result<StackState> {
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Stack state must be a JSON object"))?;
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
                "Unsupported stack state schema version: {shown}"
            )));
        }
    }
    let selected = validate_string_array(
        object.get("selectedComponents"),
        "selectedComponents must contain only strings",
    )?;
    let targets = validate_string_array(
        object.get("agentTargets"),
        "agentTargets must contain only strings",
    )?;
    let workflows = match validate_workflow_settings(object.get("workflows"))? {
        Some(settings) => settings,
        None => WorkflowSettings {
            sdd: selected.contains(&"workflow.sdd".to_string()),
            tdd: selected.contains(&"workflow.tdd".to_string()),
        },
    };
    Ok(StackState {
        schema_version: 1,
        selected_components: dedupe_preserving_order(selected),
        agent_targets: dedupe_preserving_order(targets),
        workflows,
    })
}

fn validate_string_array(value: Option<&Value>, message: &str) -> Result<Vec<String>> {
    let Some(value) = value else {
        return Err(NixError::new(message));
    };
    let Some(items) = value.as_array() else {
        return Err(NixError::new(message));
    };
    items
        .iter()
        .map(|item| match item {
            Value::String(text) => Ok(text.clone()),
            _ => Err(NixError::new(message)),
        })
        .collect()
}

fn validate_workflow_settings(value: Option<&Value>) -> Result<Option<WorkflowSettings>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("workflows must be a JSON object"))?;
    let sdd = object.get("sdd").and_then(Value::as_bool);
    let tdd = object.get("tdd").and_then(Value::as_bool);
    match (sdd, tdd) {
        (Some(sdd), Some(tdd)) => Ok(Some(WorkflowSettings { sdd, tdd })),
        _ => Err(NixError::new(
            "workflows.sdd and workflows.tdd must be booleans",
        )),
    }
}

fn dedupe_preserving_order(values: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut result = Vec::new();
    for value in values {
        if seen.insert(value.clone()) {
            result.push(value);
        }
    }
    result
}

pub fn stack_state_path(env: &Environment) -> std::path::PathBuf {
    env.stack_state_path()
}

pub fn canonical_project_root(root: &Path) -> std::path::PathBuf {
    absolute_path(root)
}
