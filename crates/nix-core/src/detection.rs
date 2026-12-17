use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::paths::Agent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDetection {
    pub agent: Agent,
    pub label: String,
    pub command: String,
    pub detected: bool,
    /// Observed local signals only; empty when nothing could be verified.
    pub evidence: Vec<String>,
}

/// Detects which agent applications are actually present on this machine.
///
/// Detection never trusts a constructible destination path: a target counts as
/// installed only when an existing configuration file/directory or an
/// executable on PATH was observed.
pub fn detect_agent_targets(env: &crate::paths::Environment) -> Vec<AgentDetection> {
    let definitions: Vec<(Agent, &str, &str, Vec<PathBuf>)> = vec![
        (
            Agent::OpenCode,
            "OpenCode",
            "opencode",
            vec![env.opencode_config_path(), env.opencode_config_directory()],
        ),
        (
            Agent::Codex,
            "Codex",
            "codex",
            vec![env.codex_config_path(), env.codex_home()],
        ),
    ];

    let mut detections = Vec::new();
    for (agent, label, command, config_targets) in definitions {
        let mut evidence = Vec::new();
        for target in config_targets {
            if target.exists() {
                evidence.push(format!("config: {}", target.display()));
            }
        }
        if let Some(executable) = env.find_executable(command) {
            evidence.push(format!("cli: {}", executable.display()));
        }
        detections.push(AgentDetection {
            agent,
            label: label.to_string(),
            command: command.to_string(),
            detected: !evidence.is_empty(),
            evidence,
        });
    }
    detections
}

pub fn display_detection_evidence(evidence: &str) -> String {
    evidence.to_string()
}

pub fn task_placeholder(_root: &Path) -> Result<()> {
    Ok(())
}
