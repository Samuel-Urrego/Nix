use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::paths::{absolute_path, read_optional_string, Environment};

pub const PHOENIX_SKILL_ID: &str = "phoenix";
pub const PHOENIX_TASKS_MCP: &str = "phoenix-tasks";
pub const PHOENIX_DEBUG_MCP: &str = "phoenix-debug";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoenixDetection {
    pub present: bool,
    pub root: String,
    pub phoenix_dir: bool,
    pub tasks_path: Option<String>,
    pub notes_path: Option<String>,
    pub settings_path: Option<String>,
    pub mcp_tasks_registered: bool,
    pub mcp_debug_registered: bool,
    pub markers: Vec<String>,
}

impl PhoenixDetection {
    pub fn doctor_lines(&self) -> Vec<String> {
        if !self.present {
            return Vec::new();
        }
        let mut lines = vec![format!("Phoenix: detected ({})", self.root)];
        if let Some(path) = &self.tasks_path {
            lines.push(format!("  Tasks board: {}", path));
        }
        if let Some(path) = &self.notes_path {
            lines.push(format!("  Notes: {}", path));
        }
        if let Some(path) = &self.settings_path {
            lines.push(format!("  Run settings: {}", path));
        }
        lines.push(format!(
            "  MCP: phoenix-tasks={}, phoenix-debug={}",
            if self.mcp_tasks_registered {
                "registered"
            } else {
                "absent"
            },
            if self.mcp_debug_registered {
                "registered"
            } else {
                "absent"
            }
        ));
        lines
    }
}

pub fn is_phoenix_managed_mcp(id: &str) -> bool {
    id.eq_ignore_ascii_case(PHOENIX_TASKS_MCP)
        || id.eq_ignore_ascii_case(PHOENIX_DEBUG_MCP)
        || id.to_ascii_lowercase().starts_with("phoenix-")
}

pub fn detect_phoenix(root: &Path, env: &Environment) -> PhoenixDetection {
    let root = absolute_path(root);
    let phoenix_dir = root.join(".phoenix");
    let tasks = phoenix_dir.join("tasks.md");
    let notes = phoenix_dir.join("notes.md");
    let settings = root.join("phoenix-settings.json");

    let mcp_tasks_registered = mcp_entry_configured(&root, env, PHOENIX_TASKS_MCP);
    let mcp_debug_registered = mcp_entry_configured(&root, env, PHOENIX_DEBUG_MCP);

    let mut markers = Vec::new();
    if phoenix_dir.is_dir() {
        markers.push(".phoenix/".to_string());
    }
    if tasks.is_file() {
        markers.push(".phoenix/tasks.md".to_string());
    }
    if notes.is_file() {
        markers.push(".phoenix/notes.md".to_string());
    }
    if settings.is_file() {
        markers.push("phoenix-settings.json".to_string());
    }
    if mcp_tasks_registered {
        markers.push(format!("MCP {PHOENIX_TASKS_MCP}"));
    }
    if mcp_debug_registered {
        markers.push(format!("MCP {PHOENIX_DEBUG_MCP}"));
    }

    let present = !markers.is_empty() || env.get_trimmed("PHOENIX_PROJECT_DIR").is_some();
    PhoenixDetection {
        present,
        root: root.to_string_lossy().to_string(),
        phoenix_dir: phoenix_dir.is_dir(),
        tasks_path: tasks.is_file().then(|| display_relative(&root, &tasks)),
        notes_path: notes.is_file().then(|| display_relative(&root, &notes)),
        settings_path: settings
            .is_file()
            .then(|| display_relative(&root, &settings)),
        mcp_tasks_registered,
        mcp_debug_registered,
        markers,
    }
}

fn display_relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().to_string())
}

fn mcp_entry_configured(root: &Path, env: &Environment, id: &str) -> bool {
    let project_config = root.join("opencode.json");
    let mut candidates: Vec<PathBuf> = vec![project_config];
    candidates.push(env.opencode_config_path());
    let pattern = Regex::new(&format!(r#""{}\s*":"#, regex::escape(id)))
        .expect("valid escaped phoenix mcp id regex");
    for path in candidates {
        let Ok(Some(raw)) = read_optional_string(&path) else {
            continue;
        };
        if pattern.is_match(&raw) {
            return true;
        }
    }
    false
}

pub fn phoenix_status_json(detection: &PhoenixDetection) -> Result<String> {
    Ok(serde_json::to_string_pretty(detection)?)
}
