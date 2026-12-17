use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::paths::{Agent, Environment};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpLocalServer {
    #[serde(rename = "type")]
    pub kind: String,
    pub command: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,
}

impl McpLocalServer {
    pub fn local(command: &[&str]) -> Self {
        Self {
            kind: "local".to_string(),
            command: command.iter().map(|value| value.to_string()).collect(),
            cwd: None,
            environment: None,
            timeout: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum McpPrerequisite {
    File {
        path: String,
        description: String,
    },
    Command {
        name: String,
        description: String,
        #[serde(rename = "versionRange", skip_serializing_if = "Option::is_none")]
        version_range: Option<String>,
        #[serde(rename = "versionArgs", skip_serializing_if = "Option::is_none")]
        version_args: Option<Vec<String>>,
    },
}

impl McpPrerequisite {
    pub fn description(&self) -> &str {
        match self {
            McpPrerequisite::File { description, .. }
            | McpPrerequisite::Command { description, .. } => description,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCredentialPolicy {
    pub required: bool,
    pub env_vars: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCatalogEntry {
    pub id: String,
    pub name: String,
    pub purpose: String,
    pub supported_agents: Vec<Agent>,
    pub scope: String,
    pub network_access: String,
    pub prerequisites: Vec<McpPrerequisite>,
    pub credentials: McpCredentialPolicy,
    pub server: McpLocalServer,
    pub removal: String,
}

#[allow(clippy::too_many_arguments)]
fn entry(
    id: &str,
    name: &str,
    purpose: &str,
    network_access: &str,
    prerequisites: Vec<McpPrerequisite>,
    note: &str,
    server: McpLocalServer,
    removal: &str,
) -> McpCatalogEntry {
    McpCatalogEntry {
        id: id.to_string(),
        name: name.to_string(),
        purpose: purpose.to_string(),
        supported_agents: vec![Agent::OpenCode, Agent::Codex],
        scope: "global".to_string(),
        network_access: network_access.to_string(),
        prerequisites,
        credentials: McpCredentialPolicy {
            required: false,
            env_vars: Vec::new(),
            note: note.to_string(),
        },
        server,
        removal: removal.to_string(),
    }
}

/// Global MCP integrations that Nix can install without writing credentials.
pub fn mcp_catalog() -> Vec<McpCatalogEntry> {
    vec![
        entry(
            "playwright",
            "Playwright MCP",
            "Browser automation, page inspection, and end-to-end testing tools.",
            "first-run",
            vec![],
            "No credentials are written. The first run may download the package from the npm registry.",
            McpLocalServer::local(&["npx", "-y", "@playwright/mcp@latest"]),
            "Removes only the Nix-managed server entry; unrelated MCP servers and settings are preserved.",
        ),
        entry(
            "agent-browser",
            "Agent Browser MCP",
            "Browser automation for agents through accessibility-tree snapshots, refs, HTTP reads and isolated sessions.",
            "first-run",
            vec![
                McpPrerequisite::Command {
                    name: "node".to_string(),
                    description: "Node.js 22 or newer is required by agent-browser".to_string(),
                    version_range: Some(">=22.0.0".to_string()),
                    version_args: Some(vec!["--version".to_string()]),
                },
                McpPrerequisite::Command {
                    name: "npx".to_string(),
                    description: "npx downloads and launches the pinned agent-browser package".to_string(),
                    version_range: None,
                    version_args: None,
                },
            ],
            "No credentials are required. The pinned package and optional Chrome for Testing are downloaded on first use; read (HTTP) needs no browser.",
            McpLocalServer::local(&["npx", "-y", "agent-browser@0.45.1", "mcp", "--tools", "core"]),
            "Removes only the Nix-managed server entry; browser profiles, sessions and state under ~/.agent-browser are preserved.",
        ),
        entry(
            "codegraph",
            "CodeGraph MCP",
            "Code relationship navigation, call graphs, and impact analysis for the project.",
            "none",
            vec![McpPrerequisite::File {
                path: "node_modules/@astudioplus/codegraph-mcp/bin/codegraph-mcp.js".to_string(),
                description: "CodeGraph MCP package is installed in this project".to_string(),
            }],
            "No credentials are written. Telemetry is disabled in the server environment.",
            McpLocalServer {
                kind: "local".to_string(),
                command: vec![
                    "node".to_string(),
                    "node_modules/@astudioplus/codegraph-mcp/bin/codegraph-mcp.js".to_string(),
                    "--workspace".to_string(),
                    ".".to_string(),
                    "--profile".to_string(),
                    "core".to_string(),
                    "--graph-only".to_string(),
                ],
                cwd: Some(".".to_string()),
                environment: Some(BTreeMap::from([(
                    "CODEGRAPH_TELEMETRY".to_string(),
                    "off".to_string(),
                )])),
                timeout: Some(30000),
            },
            "Removes only the Nix-managed server entry; unrelated MCP servers and settings are preserved.",
        ),
        entry(
            "engram",
            "Engram MCP",
            "Persistent project memory for decisions, discoveries, and session continuity.",
            "none",
            vec![McpPrerequisite::Command {
                name: "engram".to_string(),
                description: "Engram is available on PATH".to_string(),
                version_range: None,
                version_args: None,
            }],
            "No credentials are written. Engram stores memory locally.",
            McpLocalServer::local(&["engram", "mcp", "--tools=agent"]),
            "Removes only the Nix-managed server entry; the local Engram data store is never deleted.",
        ),
        entry(
            "rea",
            "REA MCP",
            "Evidence-backed reverse engineering across binaries, applications, and runtime behavior.",
            "first-run",
            vec![
                McpPrerequisite::Command {
                    name: "node".to_string(),
                    description: "Node.js 22.23.4+, 24.22.1+, or 26.12.1+ is required by rea-agents"
                        .to_string(),
                    version_range: Some("^22.23.4 || ^24.22.1 || >=26.12.1".to_string()),
                    version_args: Some(vec!["--version".to_string()]),
                },
                McpPrerequisite::Command {
                    name: "npx".to_string(),
                    description: "npx downloads and launches the pinned rea-agents package".to_string(),
                    version_range: None,
                    version_args: None,
                },
            ],
            "No credentials are required. Native analysis providers and tools are separately configured when needed.",
            McpLocalServer::local(&["npx", "-y", "rea-agents@6.8.0", "mcp"]),
            "Removes only the Nix-managed server entry; REA package files, analysis data, and user configuration are preserved.",
        ),
        entry(
            "context7",
            "Context7 MCP",
            "Up-to-date library documentation and code examples for any framework, fetched on demand.",
            "first-run",
            vec![McpPrerequisite::Command {
                name: "npx".to_string(),
                description: "npx downloads and launches the pinned Context7 package".to_string(),
                version_range: None,
                version_args: None,
            }],
            "No credentials are required for public documentation. A Context7 API key only raises rate limits and is never written by Nix.",
            McpLocalServer::local(&["npx", "-y", "@upstash/context7-mcp"]),
            "Removes only the Nix-managed server entry; unrelated MCP servers and settings are preserved.",
        ),
    ]
}

pub fn find_mcp_entry(id: &str) -> Option<McpCatalogEntry> {
    mcp_catalog().into_iter().find(|entry| entry.id == id)
}

pub fn config_path_for(agent: Agent, env: &Environment) -> std::path::PathBuf {
    match agent {
        Agent::OpenCode => env.opencode_config_path(),
        Agent::Codex => env.codex_config_path(),
    }
}
