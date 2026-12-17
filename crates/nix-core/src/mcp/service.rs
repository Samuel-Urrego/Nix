use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::error::{NixError, Result};
use crate::mcp::adapters::{
    create_codex_mcp_adapter, create_open_code_mcp_adapter, McpAgentAdapter,
};
use crate::mcp::catalog::{
    find_mcp_entry, mcp_catalog, McpCatalogEntry, McpCredentialPolicy, McpLocalServer,
};
use crate::mcp::state::{
    managed_mcp_key, read_managed_mcp_state, write_managed_mcp_state, ManagedMcpRecord,
};
use crate::mcp::version_range::{format_version, parse_version, satisfies_range, Version};
use crate::paths::{iso_now, sha256_hex_str, Agent, Environment};

const VERSION_PROBE_TIMEOUT_MS: u64 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpPlanAction {
    Install,
    Update,
    AlreadyCurrent,
    Conflict,
}

impl McpPlanAction {
    pub fn as_str(self) -> &'static str {
        match self {
            McpPlanAction::Install => "install",
            McpPlanAction::Update => "update",
            McpPlanAction::AlreadyCurrent => "already-current",
            McpPlanAction::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpInstallState {
    Absent,
    Current,
    UpdateAvailable,
    Modified,
    Conflict,
    Invalid,
}

impl McpInstallState {
    pub fn as_str(self) -> &'static str {
        match self {
            McpInstallState::Absent => "absent",
            McpInstallState::Current => "current",
            McpInstallState::UpdateAvailable => "update-available",
            McpInstallState::Modified => "modified",
            McpInstallState::Conflict => "conflict",
            McpInstallState::Invalid => "invalid",
        }
    }
}

#[derive(Debug, Clone)]
pub struct McpPrerequisiteStatus {
    pub satisfied: bool,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct McpPlan {
    pub id: String,
    pub agent: Agent,
    pub action: McpPlanAction,
    pub target_path: String,
    pub scope: String,
    pub network_access: String,
    pub credentials: McpCredentialPolicy,
    pub prerequisites: McpPrerequisiteStatus,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct McpStatusEntry {
    pub id: String,
    pub agent: Agent,
    pub state: McpInstallState,
    pub detail: Option<String>,
}

#[derive(Debug)]
pub struct McpActionResult {
    pub action: &'static str,
    pub target_path: String,
}

pub fn preview_mcp(env: &Environment, root: &Path, id: &str, agent: Agent) -> Result<McpPlan> {
    let entry = require_entry(id, agent)?;
    let adapter = adapter_for(env, agent);
    let target_path = adapter.config_path();
    let prerequisites = check_prerequisites(env, root, &entry.prerequisites);
    let make_plan = |action: McpPlanAction, reason: Option<String>| McpPlan {
        id: id.to_string(),
        agent,
        action,
        target_path: target_path.to_string_lossy().to_string(),
        scope: entry.scope.clone(),
        network_access: entry.network_access.clone(),
        credentials: entry.credentials.clone(),
        prerequisites: prerequisites.clone(),
        reason,
    };
    let existing = match adapter.read_server(id) {
        Ok(existing) => existing,
        Err(error) => return Ok(make_plan(McpPlanAction::Conflict, Some(error.to_string()))),
    };
    let Some(existing) = existing else {
        return Ok(make_plan(McpPlanAction::Install, None));
    };
    let state = read_managed_mcp_state(env)?;
    let record = state.entries.get(&managed_mcp_key(agent, id));
    let Some(record) = record else {
        return Ok(make_plan(
            McpPlanAction::Conflict,
            Some("An existing server with this name is not managed by Nix.".to_string()),
        ));
    };
    if hash_server(&existing) != record.spec_hash {
        return Ok(make_plan(
            McpPlanAction::Conflict,
            Some(
                "The Nix-managed server was modified outside Nix; run mcp:update to restore it."
                    .to_string(),
            ),
        ));
    }
    let catalog_value = serde_json::to_value(&entry.server)?;
    Ok(make_plan(
        if hash_server(&existing) == hash_server(&catalog_value) {
            McpPlanAction::AlreadyCurrent
        } else {
            McpPlanAction::Update
        },
        None,
    ))
}

pub fn install_mcp(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
) -> Result<McpActionResult> {
    let plan = preview_mcp(env, root, id, agent)?;
    if plan.action == McpPlanAction::Conflict {
        return Err(NixError::new(
            plan.reason
                .unwrap_or_else(|| format!("Cannot install MCP server {id}.")),
        ));
    }
    if !plan.prerequisites.satisfied {
        return Err(NixError::new(format!(
            "Missing prerequisite: {}.",
            plan.prerequisites.missing.join("; ")
        )));
    }
    if plan.action == McpPlanAction::AlreadyCurrent {
        return Ok(McpActionResult {
            action: "already-current",
            target_path: plan.target_path,
        });
    }
    let entry = require_entry(id, agent)?;
    let adapter = adapter_for(env, agent);
    adapter.write_server(id, &entry.server)?;
    let mut state = read_managed_mcp_state(env)?;
    let record = record_for(id, agent, &entry.server)?;
    state.entries.insert(managed_mcp_key(agent, id), record);
    write_managed_mcp_state(env, &state)?;
    Ok(McpActionResult {
        action: if plan.action == McpPlanAction::Update {
            "updated"
        } else {
            "installed"
        },
        target_path: plan.target_path,
    })
}

pub fn update_mcp(
    env: &Environment,
    _root: &Path,
    id: &str,
    agent: Agent,
) -> Result<McpActionResult> {
    let entry = require_entry(id, agent)?;
    let adapter = adapter_for(env, agent);
    let mut state = read_managed_mcp_state(env)?;
    if !state.entries.contains_key(&managed_mcp_key(agent, id)) {
        return Err(NixError::new(format!(
            "MCP server {id} is not managed by Nix for {agent}."
        )));
    }
    adapter.write_server(id, &entry.server)?;
    let record = record_for(id, agent, &entry.server)?;
    state.entries.insert(managed_mcp_key(agent, id), record);
    write_managed_mcp_state(env, &state)?;
    Ok(McpActionResult {
        action: "updated",
        target_path: adapter.config_path().to_string_lossy().to_string(),
    })
}

pub fn remove_mcp(
    env: &Environment,
    _root: &Path,
    id: &str,
    agent: Agent,
) -> Result<McpActionResult> {
    require_entry(id, agent)?;
    let adapter = adapter_for(env, agent);
    let mut state = read_managed_mcp_state(env)?;
    let key = managed_mcp_key(agent, id);
    let record = state.entries.get(&key).cloned().ok_or_else(|| {
        NixError::new(format!(
            "MCP server {id} is not managed by Nix for {agent}."
        ))
    })?;
    let existing = adapter.read_server(id)?;
    if let Some(existing) = existing {
        if hash_server(&existing) != record.spec_hash {
            return Err(NixError::new(format!(
                "The Nix-managed server {id} was modified outside Nix; refusing to remove it."
            )));
        }
    }
    adapter.remove_server(id)?;
    state.entries.remove(&key);
    write_managed_mcp_state(env, &state)?;
    Ok(McpActionResult {
        action: "removed",
        target_path: adapter.config_path().to_string_lossy().to_string(),
    })
}

pub fn get_mcp_status(env: &Environment, _root: &Path) -> Result<Vec<McpStatusEntry>> {
    let state = read_managed_mcp_state(env).ok();
    let mut result = Vec::new();
    for entry in mcp_catalog() {
        for agent in &entry.supported_agents {
            let adapter = adapter_for(env, *agent);
            let existing = match adapter.read_server(&entry.id) {
                Ok(existing) => existing,
                Err(error) => {
                    result.push(McpStatusEntry {
                        id: entry.id.clone(),
                        agent: *agent,
                        state: McpInstallState::Invalid,
                        detail: Some(error.to_string()),
                    });
                    continue;
                }
            };
            let Some(existing) = existing else {
                result.push(McpStatusEntry {
                    id: entry.id.clone(),
                    agent: *agent,
                    state: McpInstallState::Absent,
                    detail: None,
                });
                continue;
            };
            let record = state
                .as_ref()
                .and_then(|state| state.entries.get(&managed_mcp_key(*agent, &entry.id)));
            let Some(record) = record else {
                result.push(McpStatusEntry {
                    id: entry.id.clone(),
                    agent: *agent,
                    state: McpInstallState::Conflict,
                    detail: Some("Existing server is not managed by Nix.".to_string()),
                });
                continue;
            };
            let current_hash = hash_server(&existing);
            if current_hash != record.spec_hash {
                result.push(McpStatusEntry {
                    id: entry.id.clone(),
                    agent: *agent,
                    state: McpInstallState::Modified,
                    detail: Some("Managed server differs from its recorded spec.".to_string()),
                });
                continue;
            }
            let catalog_value = serde_json::to_value(&entry.server)?;
            result.push(McpStatusEntry {
                id: entry.id.clone(),
                agent: *agent,
                state: if current_hash == hash_server(&catalog_value) {
                    McpInstallState::Current
                } else {
                    McpInstallState::UpdateAvailable
                },
                detail: None,
            });
        }
    }
    Ok(result)
}

fn require_entry(id: &str, agent: Agent) -> Result<McpCatalogEntry> {
    if crate::phoenix::is_phoenix_managed_mcp(id) {
        return Err(NixError::new(format!(
            "MCP server {id} is owned by Phoenix; Nix never installs, updates or removes phoenix-* servers."
        )));
    }
    let entry = find_mcp_entry(id)
        .ok_or_else(|| NixError::new(format!("Unknown MCP integration: {id}.")))?;
    if !entry.supported_agents.contains(&agent) {
        return Err(NixError::new(format!(
            "MCP integration {id} does not support agent {agent}."
        )));
    }
    Ok(entry)
}

fn adapter_for(env: &Environment, agent: Agent) -> Box<dyn McpAgentAdapter> {
    match agent {
        Agent::OpenCode => Box::new(create_open_code_mcp_adapter(env.clone())),
        Agent::Codex => Box::new(create_codex_mcp_adapter(env.clone())),
    }
}

fn record_for(id: &str, agent: Agent, server: &McpLocalServer) -> Result<ManagedMcpRecord> {
    let value = serde_json::to_value(server)?;
    Ok(ManagedMcpRecord {
        id: id.to_string(),
        agent,
        spec_hash: hash_server(&value),
        installed_at: iso_now(),
    })
}

pub fn hash_server(server: &Value) -> String {
    let stable = stable_value(server);
    let text = serde_json::to_string(&stable).unwrap_or_default();
    sha256_hex_str(&text)
}

fn stable_value(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(stable_value).collect()),
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (key, item) in map {
                sorted.insert(key.clone(), stable_value(item));
            }
            let mut result = serde_json::Map::new();
            for (key, item) in sorted {
                result.insert(key, item);
            }
            Value::Object(result)
        }
        other => other.clone(),
    }
}

fn check_prerequisites(
    env: &Environment,
    root: &Path,
    prerequisites: &[crate::mcp::catalog::McpPrerequisite],
) -> McpPrerequisiteStatus {
    let mut missing = Vec::new();
    for prerequisite in prerequisites {
        match prerequisite {
            crate::mcp::catalog::McpPrerequisite::File { path, description } => {
                if !root.join(path).exists() {
                    missing.push(description.clone());
                }
            }
            crate::mcp::catalog::McpPrerequisite::Command {
                name,
                description,
                version_range,
                version_args,
            } => {
                if env.find_executable(name).is_none() {
                    missing.push(description.clone());
                    continue;
                }
                if let Some(range) = version_range {
                    let args = version_args
                        .clone()
                        .unwrap_or_else(|| vec!["--version".to_string()]);
                    match probe_command_version(env, name, &args) {
                        None => missing.push(format!("{description} (version could not be read)")),
                        Some(version) if !satisfies_range(&version, range) => {
                            missing.push(format!(
                                "{description}: found {}, requires {range}",
                                format_version(&version)
                            ));
                        }
                        Some(_) => {}
                    }
                }
            }
        }
    }
    McpPrerequisiteStatus {
        satisfied: missing.is_empty(),
        missing,
    }
}

/// Runs `<command> --version` (or the given args) and reads the first x.y.z it
/// prints, with a hard timeout so a broken command never hangs the installer.
pub fn probe_command_version(env: &Environment, name: &str, args: &[String]) -> Option<Version> {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command
            .arg("/C")
            .arg(format!("{} {}", name, args.join(" ")));
        command
    } else {
        let mut command = Command::new(name);
        command.args(args);
        command
    };
    command.env("PATH", env.get("PATH").unwrap_or(""));
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().ok()?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdout_handle = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut stdout) = stdout {
            let _ = std::io::Read::read_to_end(&mut stdout, &mut buffer);
        }
        buffer
    });
    let stderr_handle = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut stderr) = stderr {
            let _ = std::io::Read::read_to_end(&mut stderr, &mut buffer);
        }
        buffer
    });
    let deadline = Instant::now() + Duration::from_millis(VERSION_PROBE_TIMEOUT_MS);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                break;
            }
        }
    }
    let stdout_bytes = stdout_handle.join().unwrap_or_default();
    let stderr_bytes = stderr_handle.join().unwrap_or_default();
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&stdout_bytes),
        String::from_utf8_lossy(&stderr_bytes)
    );
    parse_version(&output)
}

pub fn mcp_config_path_for(env: &Environment, agent: Agent) -> PathBuf {
    adapter_for(env, agent).config_path()
}
