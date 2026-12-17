use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::paths::{absolute_path, is_missing_error, Environment};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SensitivePathDecision {
    pub allowed: bool,
    pub rule: Option<String>,
    pub reason: String,
}

fn allow_path() -> SensitivePathDecision {
    SensitivePathDecision {
        allowed: true,
        rule: None,
        reason: "No sensitive-path deny rule matched.".to_string(),
    }
}

fn deny_path(rule: &str, reason: &str) -> SensitivePathDecision {
    SensitivePathDecision {
        allowed: false,
        rule: Some(rule.to_string()),
        reason: reason.to_string(),
    }
}

/// Read/edit deny policy for sensitive credential-bearing paths, aligned with
/// the Gentle-AI permissions overlay model. The paths are checked by their
/// relative or absolute spelling; callers must resolve traversal first.
pub fn evaluate_sensitive_path(path: &str) -> SensitivePathDecision {
    let normalized = path.replace('\\', "/").to_ascii_lowercase();
    let trimmed = normalized.trim_matches('"');
    let file_name = trimmed.rsplit('/').next().unwrap_or(trimmed);
    if trimmed.contains("/.ssh/")
        || file_name == ".ssh"
        || trimmed.starts_with(".ssh/")
        || trimmed.ends_with("/.ssh")
        || trimmed.contains("library/keychains/")
    {
        return deny_path(
            "sensitive-ssh-or-keychain",
            "SSH and OS keychain paths are denied for read and edit.",
        );
    }
    if file_name == ".env"
        || file_name.starts_with(".env.")
        || file_name.starts_with(".env-")
        || file_name.starts_with(".env_")
    {
        return deny_path(
            "sensitive-env-file",
            "Environment files can carry credentials and are denied for read and edit.",
        );
    }
    if [".pem", ".key", ".p12", ".pfx"]
        .iter()
        .any(|extension| file_name.ends_with(extension))
    {
        return deny_path(
            "sensitive-key-file",
            "Private key and certificate files are denied for read and edit.",
        );
    }
    if trimmed.contains(".aws/credentials")
        || trimmed.contains(".config/gh/hosts.")
        || trimmed == ".credentials"
        || trimmed.contains("/.credentials")
        || file_name == "credentials.json"
        || trimmed.contains("/secrets/")
        || trimmed.starts_with("secrets/")
        || file_name == "secrets"
    {
        return deny_path(
            "sensitive-credentials",
            "Credential stores are denied for read and edit.",
        );
    }
    allow_path()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityFinding {
    pub severity: String,
    pub rule: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityScanReport {
    pub root: String,
    pub scanned_files: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub findings: Vec<SecurityFinding>,
}

impl SecurityScanReport {
    pub fn ok(&self) -> bool {
        self.error_count == 0
    }
}

pub fn scan_agent_surface(root: &Path, env: &Environment) -> Result<SecurityScanReport> {
    let root = absolute_path(root);
    let mut files: Vec<PathBuf> = Vec::new();
    let mut candidates: Vec<PathBuf> = Vec::new();
    for name in [
        "opencode.json",
        "opencode.jsonc",
        ".mcp.json",
        "AGENTS.md",
        "CLAUDE.md",
        "phoenix-settings.json",
    ] {
        candidates.push(root.join(name));
    }
    for directory in [
        ".phoenix",
        ".opencode",
        ".codex",
        ".claude",
        ".agents",
        "skills",
    ] {
        collect_files(&root.join(directory), &mut files, 0, 500);
    }
    for path in candidates {
        if path.is_file() {
            files.push(path);
        }
    }
    for path in [env.opencode_config_path(), env.codex_config_path()] {
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    files.dedup();

    let secret = Regex::new(
        r#"(?i)(sk-[a-z0-9]{16,}|ghp_[a-z0-9]{20,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----|(?:password|secret|api[_-]?key|token)["']?\s*[:=]\s*["'][^"']{8,}["'])"#,
    )
    .expect("valid secret regex");
    let dangerous = Regex::new(
        r#"(?i)(rm\s+-[a-z]*r[a-z]*f?[a-z]*\s+(?:/|~|\.\.?)(?:\s|$|\*|["'])|git\s+push\s+[^\r\n]*--force|curl\s+[^\r\n|]*\|\s*(?:sh|bash)|Invoke-Expression|powershell(?:\.exe)?\s+[^\r\n]*-enc(?:odedcommand)?\b)"#,
    )
    .expect("valid dangerous command regex");
    let broad_allow = Regex::new(r#"(?s)"bash"\s*:\s*\{[^}]*"\*"\s*:\s*"allow""#)
        .expect("valid broad allow regex");
    let unpinned = Regex::new(r"@latest\b").expect("valid unpinned regex");

    let mut findings = Vec::new();
    for file in &files {
        let Ok(content) = std::fs::read_to_string(file) else {
            continue;
        };
        let display = file
            .strip_prefix(&root)
            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| file.to_string_lossy().to_string());
        if let Some(matched) = secret.find_iter(&content).find(|matched| {
            let value = matched.as_str().to_ascii_lowercase();
            !["${", "<", "example", "redacted", "changeme"]
                .iter()
                .any(|placeholder| value.contains(placeholder))
        }) {
            findings.push(SecurityFinding {
                severity: "error".to_string(),
                rule: "secret-like-value".to_string(),
                path: display.clone(),
                message: format!(
                    "Potential literal secret or private key found ({}).",
                    redact(matched.as_str())
                ),
            });
        }
        let dangerous_content = dangerous_scan_content(&content, file);
        if let Some(matched) = dangerous.find(&dangerous_content) {
            findings.push(SecurityFinding {
                severity: "error".to_string(),
                rule: "dangerous-command".to_string(),
                path: display.clone(),
                message: format!(
                    "Dangerous shell command appears in an agent-facing surface: {}",
                    matched.as_str().replace(['\r', '\n'], " ")
                ),
            });
        }
        if broad_allow.is_match(&content) {
            findings.push(SecurityFinding {
                severity: "warning".to_string(),
                rule: "broad-shell-allow".to_string(),
                path: display.clone(),
                message: "Shell permission allows a wildcard; verify deny/ask rules cover destructive commands.".to_string(),
            });
        }
        if unpinned.is_match(&content) {
            findings.push(SecurityFinding {
                severity: "warning".to_string(),
                rule: "unpinned-package".to_string(),
                path: display.clone(),
                message:
                    "Agent surface references @latest; pin a version or review supply-chain risk."
                        .to_string(),
            });
        }
    }

    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.rule.cmp(&right.rule))
            .then(left.message.cmp(&right.message))
    });
    let error_count = findings
        .iter()
        .filter(|finding| finding.severity == "error")
        .count();
    let warning_count = findings
        .iter()
        .filter(|finding| finding.severity == "warning")
        .count();
    Ok(SecurityScanReport {
        root: root.to_string_lossy().to_string(),
        scanned_files: files.len(),
        error_count,
        warning_count,
        findings,
    })
}

fn collect_files(directory: &Path, files: &mut Vec<PathBuf>, depth: usize, limit: usize) {
    if depth > 8 || files.len() >= limit {
        return;
    }
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if is_missing_error(&error) => return,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        if files.len() >= limit {
            return;
        }
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| matches!(name, "node_modules" | "target" | ".git"))
            {
                continue;
            }
            collect_files(&path, files, depth + 1, limit);
        } else if file_type.is_file() {
            let extension = path
                .extension()
                .and_then(|value| value.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            if matches!(
                extension.as_str(),
                "json"
                    | "jsonc"
                    | "toml"
                    | "md"
                    | "yaml"
                    | "yml"
                    | "js"
                    | "mjs"
                    | "ts"
                    | "ps1"
                    | "sh"
            ) {
                files.push(path);
            }
        }
    }
}

/// Permission rule patterns are command matchers, not executable commands.
/// Remove the `permission` object before scanning for dangerous commands so
/// an explicit `"git push * --force": "deny"` rule is not reported as an
/// executed command.
fn dangerous_scan_content(content: &str, path: &Path) -> String {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !matches!(extension.as_str(), "json" | "jsonc") {
        return content.to_string();
    }
    let Ok(document) = crate::mcp::jsonc::parse_document(content) else {
        return content.to_string();
    };
    let mut value = crate::mcp::jsonc::node_value(&document);
    if let Some(object) = value.as_object_mut() {
        let had_permission = object.remove("permission").is_some();
        if had_permission {
            return serde_json::to_string(&value).unwrap_or_else(|_| content.to_string());
        }
    }
    content.to_string()
}

fn redact(value: &str) -> String {
    let trimmed = value.replace(['\r', '\n'], " ");
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 12 {
        return "****".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars
        .iter()
        .rev()
        .take(4)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{prefix}…{suffix}")
}
