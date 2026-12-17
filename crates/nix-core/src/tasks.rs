use std::path::Path;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectTask {
    pub id: String,
    pub specs: String,
    pub route: String,
    pub status: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDocument {
    pub file: String,
    pub title: String,
    pub tasks: Vec<ProjectTask>,
}

/// Reads the ODD task documents a project keeps under `odd/tasks/`. The task
/// table is the plan the agent and the human share, so the TUI shows exactly
/// what the documents say instead of a separate list that can drift.
pub fn read_project_tasks(root: &Path) -> Result<Vec<TaskDocument>> {
    let directory = root.join("odd").join("tasks");
    let entries = match std::fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut files: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name.ends_with(".md").then_some(name)
        })
        .collect();
    files.sort();

    let mut documents = Vec::new();
    for file in files {
        let content = std::fs::read_to_string(directory.join(&file))?;
        let title =
            first_heading(&content).unwrap_or_else(|| file.trim_end_matches(".md").to_string());
        documents.push(TaskDocument {
            file,
            title,
            tasks: parse_task_rows(&content),
        });
    }
    Ok(documents)
}

pub fn parse_task_rows(content: &str) -> Vec<ProjectTask> {
    let pattern = Regex::new(r"^\|\s*(T\d+)\s*\|\s*([^|]*)\|\s*([^|]*)\|\s*([^|]*)\|")
        .expect("valid task row regex");
    let done_pattern = Regex::new(r"(?i)^done\b").expect("valid done regex");
    let mut tasks = Vec::new();
    for line in content.lines() {
        let Some(captures) = pattern.captures(line) else {
            continue;
        };
        let status = captures
            .get(4)
            .map(|value| value.as_str().trim().to_string())
            .unwrap_or_default();
        tasks.push(ProjectTask {
            id: captures
                .get(1)
                .map(|value| value.as_str().trim().to_string())
                .unwrap_or_default(),
            specs: captures
                .get(2)
                .map(|value| value.as_str().trim().to_string())
                .unwrap_or_default(),
            route: captures
                .get(3)
                .map(|value| value.as_str().trim().to_string())
                .unwrap_or_default(),
            done: done_pattern.is_match(&status),
            status,
        });
    }
    tasks
}

fn first_heading(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# ") {
            return Some(rest.trim().to_string());
        }
    }
    None
}
