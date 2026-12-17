use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{NixError, Result};
use crate::paths::{
    absolute_path, is_missing_error, iso_now, read_optional_string, sha256_hex_str,
    write_json_pretty, Agent, Environment,
};

static AGENTS_CATALOG_JSON: &str = include_str!("../assets/agents-catalog.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialistAgentDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub instructions: String,
    pub source: String,
    pub ownership: String,
    pub supported_agents: Vec<Agent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

pub fn specialist_agent_catalog() -> &'static [SpecialistAgentDefinition] {
    static CATALOG: OnceLock<Vec<SpecialistAgentDefinition>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            serde_json::from_str(AGENTS_CATALOG_JSON)
                .expect("embedded specialist agent catalog must be valid JSON")
        })
        .as_slice()
}

pub fn find_specialist_agent(id: &str) -> Option<&'static SpecialistAgentDefinition> {
    specialist_agent_catalog()
        .iter()
        .find(|entry| entry.id == id)
}

// ---------------------------------------------------------------------------
// Agent authoring
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentScaffoldResult {
    pub target_path: String,
}

pub fn scaffold_project_agent(root: &Path, id: &str, target: Agent) -> Result<AgentScaffoldResult> {
    validate_authoring_id(id)?;
    let base = absolute_path(root);
    let target_path = match target {
        Agent::OpenCode => base
            .join(".opencode")
            .join("agent")
            .join(format!("{id}.md")),
        Agent::Codex => base
            .join(".codex")
            .join("agents")
            .join(format!("{id}.toml")),
    };
    if let Some(parent) = target_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = match target {
        Agent::OpenCode => render_opencode_project_agent(id),
        Agent::Codex => render_codex_project_agent(id),
    };
    let result = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target_path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, content.as_bytes()));
    if let Err(error) = result {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(NixError::new(format!(
                "Agent already exists: {}",
                target_path.display()
            )));
        }
        return Err(error.into());
    }
    Ok(AgentScaffoldResult {
        target_path: target_path.to_string_lossy().to_string(),
    })
}

fn validate_authoring_id(id: &str) -> Result<()> {
    let valid = Regex::new(r"^[a-z0-9][a-z0-9-]*$")
        .expect("valid id regex")
        .is_match(id);
    if !valid {
        return Err(NixError::new(format!(
            "Invalid agent id: {id}. Use lowercase letters, digits, and hyphens."
        )));
    }
    Ok(())
}

fn render_opencode_project_agent(id: &str) -> String {
    format!(
        r#"---
description: "Project agent {id}: one narrow responsibility inside this repository."
mode: subagent
---
<!-- nix-ai:agent id={id} scope=project -->

You are the {id} agent for this project. You own one narrow responsibility and you stay inside the edit surfaces you are given.

## Before you work

- Read the project's Skill (under the project's agent skill directory) and follow its commands, conventions and gotchas.
- Read the files you are about to change and the tests that cover them before editing.

## Rules

- Reuse the helpers and invariants already in the codebase instead of re-implementing shared state.
- Keep the change proportional: no speculative abstractions, no unrequested rewrites.
- Never widen scope, never commit, never push, and never open a pull request.

## Report

Return what changed, the checks you ran with their observed results, and any decision the orchestrator still owns. When you are unsure, do not guess: write a `#Questions` block with numbered questions and stop if they block the whole task.
"#
    )
}

fn render_codex_project_agent(id: &str) -> String {
    let description =
        format!("Project agent {id}: one narrow responsibility inside this repository.");
    let instructions = format!(
        "You are the {id} agent for this project. You own one narrow responsibility and you stay inside the edit surfaces you are given. Read the project's Skill before working, read the files and tests you are about to change, reuse existing helpers, keep the change proportional, and never commit, push or open a pull request. Report what changed, the checks you ran with their observed results, and any decision the orchestrator still owns. When you are unsure, do not guess: write a #Questions block with numbered questions and stop if they block the whole task."
    );
    format!(
        "# nix-ai:agent id={id} scope=project\nname = {}\ndescription = {}\ndeveloper_instructions = {}\n",
        toml_quote(id),
        toml_quote(&description),
        toml_quote(&instructions)
    )
}

// ---------------------------------------------------------------------------
// Agent installer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentRecord {
    id: String,
    agent: Agent,
    version: String,
    sha256: String,
    installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentState {
    schema_version: u32,
    entries: BTreeMap<String, AgentRecord>,
}

impl Default for AgentState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            entries: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AgentInstallerOptions {
    pub catalog: Option<Vec<SpecialistAgentDefinition>>,
    /// Model assigned to an agent, keyed `<target>:<agent-id>`.
    pub models: Option<BTreeMap<String, String>>,
}

impl AgentInstallerOptions {
    pub fn with_models(models: BTreeMap<String, String>) -> Self {
        Self {
            catalog: None,
            models: Some(models),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialistAgentAction {
    Install,
    Update,
    AlreadyCurrent,
    Conflict,
    Incompatible,
}

impl SpecialistAgentAction {
    pub fn as_str(self) -> &'static str {
        match self {
            SpecialistAgentAction::Install => "install",
            SpecialistAgentAction::Update => "update",
            SpecialistAgentAction::AlreadyCurrent => "already-current",
            SpecialistAgentAction::Conflict => "conflict",
            SpecialistAgentAction::Incompatible => "incompatible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialistAgentState {
    Absent,
    Current,
    UpdateAvailable,
    Modified,
    Conflict,
    Incompatible,
}

impl SpecialistAgentState {
    pub fn as_str(self) -> &'static str {
        match self {
            SpecialistAgentState::Absent => "absent",
            SpecialistAgentState::Current => "current",
            SpecialistAgentState::UpdateAvailable => "update-available",
            SpecialistAgentState::Modified => "modified",
            SpecialistAgentState::Conflict => "conflict",
            SpecialistAgentState::Incompatible => "incompatible",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpecialistAgentPlan {
    pub id: String,
    pub agent: Agent,
    pub action: SpecialistAgentAction,
    pub target_path: String,
    pub version: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SpecialistAgentStatus {
    pub id: String,
    pub agent: Agent,
    pub state: SpecialistAgentState,
    pub detail: Option<String>,
}

pub fn managed_agent_key(agent: Agent, id: &str) -> String {
    format!("{agent}:{id}")
}

pub fn managed_agent_state_path(env: &Environment) -> PathBuf {
    env.managed_agents_path()
}

fn catalog_from(options: &AgentInstallerOptions) -> Vec<SpecialistAgentDefinition> {
    options
        .catalog
        .clone()
        .unwrap_or_else(|| specialist_agent_catalog().to_vec())
}

fn model_for(options: &AgentInstallerOptions, agent: Agent, id: &str) -> Option<String> {
    options
        .models
        .as_ref()
        .and_then(|models| models.get(&managed_agent_key(agent, id)))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn target_for(env: &Environment, agent: Agent, id: &str) -> PathBuf {
    let directory = match agent {
        Agent::OpenCode => env.opencode_agents_directory(),
        Agent::Codex => env.codex_agents_directory(),
    };
    directory.join(format!(
        "{id}.{}",
        match agent {
            Agent::OpenCode => "md",
            Agent::Codex => "toml",
        }
    ))
}

fn validate_definition(entry: &SpecialistAgentDefinition) -> Result<()> {
    let id_pattern = Regex::new(r"^[a-z][a-z0-9-]{1,63}$").expect("valid id regex");
    if !id_pattern.is_match(&entry.id) {
        return Err(NixError::new(format!(
            "Invalid specialist agent id: {}",
            entry.id
        )));
    }
    if entry.name.trim().is_empty()
        || entry.description.trim().is_empty()
        || entry.instructions.trim().is_empty()
        || entry.version.trim().is_empty()
    {
        return Err(NixError::new(format!(
            "Specialist agent {} is missing required metadata.",
            entry.id
        )));
    }
    if entry.supported_agents.is_empty() {
        return Err(NixError::new(format!(
            "Specialist agent {} has invalid supported agents.",
            entry.id
        )));
    }
    Ok(())
}

fn find_entry(options: &AgentInstallerOptions, id: &str) -> Result<SpecialistAgentDefinition> {
    let catalog = catalog_from(options);
    let matches: Vec<SpecialistAgentDefinition> =
        catalog.into_iter().filter(|entry| entry.id == id).collect();
    match matches.len() {
        1 => {
            validate_definition(&matches[0])?;
            Ok(matches[0].clone())
        }
        0 => Err(NixError::new(format!("Unknown specialist agent: {id}"))),
        _ => Err(NixError::new(format!(
            "Duplicate specialist agent id: {id}"
        ))),
    }
}

fn toml_quote(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

pub fn render_specialist_agent(
    entry: &SpecialistAgentDefinition,
    agent: Agent,
    model: Option<&str>,
) -> Result<String> {
    validate_definition(entry)?;
    if !entry.supported_agents.contains(&agent) {
        return Err(NixError::new(format!(
            "{} is not compatible with {agent}.",
            entry.name
        )));
    }
    let assigned = model.map(str::trim).filter(|value| !value.is_empty());
    match agent {
        Agent::Codex => {
            let model_line = assigned
                .map(|value| format!("model = {}\n", toml_quote(value)))
                .unwrap_or_default();
            Ok(format!(
                "# nix-ai:agent id={}\nname = {}\ndescription = {}\n{}developer_instructions = {}\n",
                entry.id,
                toml_quote(&entry.id),
                toml_quote(&entry.description),
                model_line,
                toml_quote(&entry.instructions)
            ))
        }
        Agent::OpenCode => {
            let description = entry.description.replace('\n', " ").replace('"', "\\\"");
            let mode = entry.mode.as_deref().unwrap_or("subagent");
            let model_line = assigned
                .map(|value| format!("model: {value}\n"))
                .unwrap_or_default();
            Ok(format!(
                "---\ndescription: \"{description}\"\n{model_line}mode: {mode}\n---\n<!-- nix-ai:agent id={} -->\n\n{}\n",
                entry.id,
                entry.instructions.trim_end()
            ))
        }
    }
}

fn read_state(env: &Environment) -> Result<AgentState> {
    let file = managed_agent_state_path(env);
    let Some(raw) = read_optional_string(&file)? else {
        return Ok(AgentState::default());
    };
    let value: Value = serde_json::from_str(&raw)?;
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Unsupported managed-agent state format."))?;
    if object.get("schemaVersion").and_then(Value::as_u64) != Some(1) {
        return Err(NixError::new("Unsupported managed-agent state format."));
    }
    let entries_obj = object
        .get("entries")
        .and_then(Value::as_object)
        .ok_or_else(|| NixError::new("Unsupported managed-agent state format."))?;
    let mut entries = BTreeMap::new();
    for (key, raw_entry) in entries_obj {
        let entry: AgentRecord = serde_json::from_value(raw_entry.clone())
            .map_err(|_| NixError::new("Unsupported managed-agent state format."))?;
        entries.insert(key.clone(), entry);
    }
    Ok(AgentState {
        schema_version: 1,
        entries,
    })
}

fn write_state(env: &Environment, state: &AgentState) -> Result<()> {
    write_json_pretty(&managed_agent_state_path(env), state)
}

fn read_target(file: &Path) -> Result<Option<String>> {
    match std::fs::symlink_metadata(file) {
        Ok(info) => {
            if !info.is_file() || info.file_type().is_symlink() {
                return Err(NixError::new(format!(
                    "Refusing non-regular agent target: {}",
                    file.display()
                )));
            }
            Ok(Some(std::fs::read_to_string(file)?))
        }
        Err(error) if is_missing_error(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn record_matches(content: &str, record: &AgentRecord) -> bool {
    sha256_hex_str(content) == record.sha256
}

pub fn preview_specialist_agent(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &AgentInstallerOptions,
) -> Result<SpecialistAgentPlan> {
    let _ = root;
    let entry = find_entry(options, id)?;
    let target_path = target_for(env, agent, id);
    let base = |action: SpecialistAgentAction, reason: Option<String>| SpecialistAgentPlan {
        id: id.to_string(),
        agent,
        action,
        target_path: target_path.to_string_lossy().to_string(),
        version: entry.version.clone(),
        reason,
    };
    if !entry.supported_agents.contains(&agent) {
        return Ok(base(
            SpecialistAgentAction::Incompatible,
            Some(format!("{} is not compatible with {agent}.", entry.name)),
        ));
    }
    let content = read_target(&target_path)?;
    let state = read_state(env)?;
    let record = state.entries.get(&managed_agent_key(agent, id));
    let Some(content) = content else {
        return Ok(match record {
            Some(_) => base(
                SpecialistAgentAction::Update,
                Some(
                    "The ownership record exists but the installed agent file is missing."
                        .to_string(),
                ),
            ),
            None => base(SpecialistAgentAction::Install, None),
        });
    };
    let Some(record) = record else {
        return Ok(base(
            SpecialistAgentAction::Conflict,
            Some("An existing agent file with this id is not managed by Nix.".to_string()),
        ));
    };
    if !record_matches(&content, record) {
        return Ok(base(
            SpecialistAgentAction::Conflict,
            Some(
                "The Nix-managed agent was modified outside Nix; run agent:update to replace it."
                    .to_string(),
            ),
        ));
    }
    let rendered =
        render_specialist_agent(&entry, agent, model_for(options, agent, id).as_deref())?;
    if content != rendered {
        return Ok(base(SpecialistAgentAction::Update, None));
    }
    Ok(base(SpecialistAgentAction::AlreadyCurrent, None))
}

pub fn install_specialist_agent(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &AgentInstallerOptions,
) -> Result<SpecialistAgentPlan> {
    let plan = preview_specialist_agent(env, root, id, agent, options)?;
    if matches!(
        plan.action,
        SpecialistAgentAction::Conflict | SpecialistAgentAction::Incompatible
    ) {
        return Err(NixError::new(plan.reason.unwrap_or_default()));
    }
    if plan.action == SpecialistAgentAction::AlreadyCurrent {
        return Ok(plan);
    }
    let entry = find_entry(options, id)?;
    let result = write_managed(
        env,
        &entry,
        agent,
        Path::new(&plan.target_path),
        plan.action == SpecialistAgentAction::Update,
        options,
    )?;
    Ok(SpecialistAgentPlan {
        id: id.to_string(),
        agent,
        action: if result.action == "updated" {
            SpecialistAgentAction::Update
        } else {
            SpecialistAgentAction::Install
        },
        target_path: result.target_path,
        version: entry.version,
        reason: None,
    })
}

#[derive(Debug, Clone)]
pub struct AgentWriteResult {
    pub action: &'static str,
    pub target_path: String,
    pub backup_path: Option<String>,
}

pub fn update_specialist_agent(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &AgentInstallerOptions,
) -> Result<AgentWriteResult> {
    let _ = root;
    let entry = find_entry(options, id)?;
    let target_path = target_for(env, agent, id);
    if !entry.supported_agents.contains(&agent) {
        return Err(NixError::new(format!(
            "{} is not compatible with {agent}.",
            entry.name
        )));
    }
    let state = read_state(env)?;
    let key = managed_agent_key(agent, id);
    let record = state.entries.get(&key).ok_or_else(|| {
        NixError::new(format!(
            "Specialist agent {id} is not managed by Nix for {agent}."
        ))
    })?;
    let content = read_target(&target_path)?.ok_or_else(|| {
        NixError::new(format!(
            "The Nix-managed agent {id} is missing; refusing update because its installed hash cannot be verified."
        ))
    })?;
    if !record_matches(&content, record) {
        return Err(NixError::new(format!(
            "The Nix-managed agent {id} was modified outside Nix; refusing to replace it."
        )));
    }
    write_managed(env, &entry, agent, &target_path, true, options)
}

fn write_managed(
    env: &Environment,
    entry: &SpecialistAgentDefinition,
    agent: Agent,
    target_path: &Path,
    backup: bool,
    options: &AgentInstallerOptions,
) -> Result<AgentWriteResult> {
    let mut state = read_state(env)?;
    let key = managed_agent_key(agent, &entry.id);
    let previous = read_target(target_path)?;
    let record = state.entries.get(&key);
    if let Some(previous) = &previous {
        let owned = record.is_some_and(|record| record_matches(previous, record));
        if !owned {
            return Err(NixError::new(format!(
                "Refusing to overwrite unowned or modified agent file: {}",
                target_path.display()
            )));
        }
    }
    let backup_path = if backup && previous.is_some() {
        Some(format!(
            "{}.bak-{}",
            target_path.display(),
            chrono::Utc::now().timestamp_millis()
        ))
    } else {
        None
    };
    if let Some(backup_path) = &backup_path {
        let mut handle = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(backup_path)?;
        std::io::Write::write_all(&mut handle, previous.as_ref().unwrap().as_bytes())?;
    }
    if let Some(parent) = target_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = render_specialist_agent(
        entry,
        agent,
        model_for(options, agent, &entry.id).as_deref(),
    )?;
    std::fs::write(target_path, &content)?;
    state.entries.insert(
        key,
        AgentRecord {
            id: entry.id.clone(),
            agent,
            version: entry.version.clone(),
            sha256: sha256_hex_str(&content),
            installed_at: iso_now(),
        },
    );
    write_state(env, &state)?;
    Ok(AgentWriteResult {
        action: if backup { "updated" } else { "installed" },
        target_path: target_path.to_string_lossy().to_string(),
        backup_path,
    })
}

pub struct AgentRemoveResult {
    pub action: &'static str,
    pub target_path: String,
}

pub fn remove_specialist_agent(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &AgentInstallerOptions,
) -> Result<AgentRemoveResult> {
    let _ = root;
    find_entry(options, id)?;
    let target_path = target_for(env, agent, id);
    let mut state = read_state(env)?;
    let key = managed_agent_key(agent, id);
    let record = state.entries.get(&key).ok_or_else(|| {
        NixError::new(format!(
            "Specialist agent {id} is not managed by Nix for {agent}."
        ))
    })?;
    let content = read_target(&target_path)?;
    if let Some(content) = &content {
        if !record_matches(content, record) {
            return Err(NixError::new(format!(
                "The Nix-managed agent {id} was modified outside Nix; refusing to remove it."
            )));
        }
        std::fs::remove_file(&target_path)?;
    }
    state.entries.remove(&key);
    write_state(env, &state)?;
    Ok(AgentRemoveResult {
        action: "removed",
        target_path: target_path.to_string_lossy().to_string(),
    })
}

pub fn get_specialist_agent_status(
    env: &Environment,
    root: &Path,
    options: &AgentInstallerOptions,
) -> Result<Vec<SpecialistAgentStatus>> {
    let _ = root;
    let mut result = Vec::new();
    for entry in catalog_from(options) {
        validate_definition(&entry)?;
        for agent in &entry.supported_agents {
            let target_path = target_for(env, *agent, &entry.id);
            let content = read_target(&target_path)?;
            let state = read_state(env)?;
            let record = state.entries.get(&managed_agent_key(*agent, &entry.id));
            let status = match (&content, record) {
                (None, Some(_)) => SpecialistAgentState::Modified,
                (None, None) => SpecialistAgentState::Absent,
                (Some(_), None) => SpecialistAgentState::Conflict,
                (Some(content), Some(record)) if !record_matches(content, record) => {
                    SpecialistAgentState::Modified
                }
                (Some(_), Some(record)) if record.version == entry.version => {
                    SpecialistAgentState::Current
                }
                _ => SpecialistAgentState::UpdateAvailable,
            };
            result.push(SpecialistAgentStatus {
                id: entry.id.clone(),
                agent: *agent,
                state: status,
                detail: None,
            });
        }
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// Model catalog
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelList {
    pub models: Vec<String>,
    pub source: &'static str,
}

pub fn parse_model_lines(output: &str) -> Vec<String> {
    let pattern = Regex::new(r"([a-z0-9][a-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._:-]*)")
        .expect("valid model regex");
    let mut seen = std::collections::BTreeSet::new();
    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(captures) = pattern.captures(line) {
            if let Some(value) = captures.get(1) {
                seen.insert(value.as_str().to_string());
            }
        }
    }
    seen.into_iter().collect()
}

pub fn parse_opencode_config_models(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    let mut seen = std::collections::BTreeSet::new();
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    if let Some(model) = value.get("model").and_then(Value::as_str) {
        if model.contains('/') {
            seen.insert(model.to_string());
        }
    }
    if let Some(providers) = value.get("provider").and_then(Value::as_object) {
        for (provider_id, provider) in providers {
            if let Some(models) = provider.get("models").and_then(Value::as_object) {
                for model_id in models.keys() {
                    seen.insert(format!("{provider_id}/{model_id}"));
                }
            }
        }
    }
    seen.into_iter().collect()
}

pub fn parse_codex_config_models(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    let pattern = Regex::new(r#"^model\s*=\s*"([^"]+)"$"#).expect("valid model regex");
    let mut seen = std::collections::BTreeSet::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(captures) = pattern.captures(trimmed) {
            if let Some(value) = captures.get(1) {
                seen.insert(value.as_str().to_string());
            }
        }
    }
    seen.into_iter().collect()
}

const OPENCODE_TIMEOUT_MS: u64 = 8000;

pub type ModelCommandRunner<'a> = &'a dyn Fn(&str, &[String]) -> Option<String>;

pub fn list_opencode_models(env: &Environment, run: Option<ModelCommandRunner<'_>>) -> ModelList {
    let output = match run {
        Some(run) => run("opencode", &["models".to_string()]),
        None => run_command_with_timeout(env, "opencode", &["models".to_string()]),
    };
    let cli_models = parse_model_lines(output.as_deref().unwrap_or(""));
    if !cli_models.is_empty() {
        return ModelList {
            models: cli_models,
            source: "opencode CLI",
        };
    }
    let config_raw = read_optional_string(&env.opencode_config_path())
        .ok()
        .flatten();
    let from_config = parse_opencode_config_models(config_raw.as_deref());
    if !from_config.is_empty() {
        ModelList {
            models: from_config,
            source: "opencode config",
        }
    } else {
        ModelList {
            models: Vec::new(),
            source: "none",
        }
    }
}

pub fn list_codex_models(env: &Environment) -> ModelList {
    let raw = read_optional_string(&env.codex_config_path())
        .ok()
        .flatten();
    let models = parse_codex_config_models(raw.as_deref());
    if !models.is_empty() {
        ModelList {
            models,
            source: "codex config",
        }
    } else {
        ModelList {
            models: Vec::new(),
            source: "none",
        }
    }
}

pub fn list_models_for(env: &Environment, target: Agent) -> ModelList {
    match target {
        Agent::OpenCode => list_opencode_models(env, None),
        Agent::Codex => list_codex_models(env),
    }
}

fn run_command_with_timeout(env: &Environment, command: &str, args: &[String]) -> Option<String> {
    let resolved = env.find_executable(command);
    let mut process = if cfg!(windows) {
        let mut process = Command::new("cmd");
        process
            .arg("/C")
            .arg(format!("{} {}", command, args.join(" ")));
        process
    } else {
        let mut process = Command::new(resolved.as_deref().unwrap_or_else(|| Path::new(command)));
        process.args(args);
        process
    };
    process.env("PATH", env.get("PATH").unwrap_or(""));
    process
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        process.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = process.spawn().ok()?;
    let stdout = child.stdout.take();
    let handle = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut stdout) = stdout {
            let _ = std::io::Read::read_to_end(&mut stdout, &mut buffer);
        }
        buffer
    });
    let deadline = Instant::now() + Duration::from_millis(OPENCODE_TIMEOUT_MS);
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status.code().unwrap_or(1)),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Some(-1);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                break Some(-1);
            }
        }
    };
    let bytes = handle.join().unwrap_or_default();
    if code == Some(0) {
        Some(String::from_utf8_lossy(&bytes).to_string())
    } else {
        None
    }
}

pub fn absolute_agent_path(root: &Path, relative: &str) -> PathBuf {
    root.join(relative)
}

pub fn list_specialist_ids() -> Vec<String> {
    specialist_agent_catalog()
        .iter()
        .map(|entry| entry.id.clone())
        .collect()
}

pub fn specialist_language_skill_ids() -> Vec<String> {
    let pattern = Regex::new(r"`([a-z]+-stack)`").expect("valid skill regex");
    specialist_agent_catalog()
        .iter()
        .filter_map(|entry| {
            if entry.id.ends_with("-specialist") && entry.id != "araxys-specialist" {
                let captures = pattern.captures(&entry.instructions)?;
                captures.get(1).map(|value| value.as_str().to_string())
            } else {
                None
            }
        })
        .collect()
}
