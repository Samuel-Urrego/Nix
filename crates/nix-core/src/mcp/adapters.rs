use std::collections::BTreeMap;
use std::path::PathBuf;

use regex::Regex;
use serde_json::Value;

use crate::error::{NixError, Result};
use crate::mcp::catalog::McpLocalServer;
use crate::mcp::config_file::{read_configuration_file, write_configuration_file};
use crate::mcp::jsonc::{
    find_object_property, find_property, node_value, parse_document, remove_server_from_document,
    write_server_into_document,
};
use crate::paths::{Agent, Environment};

pub trait McpAgentAdapter {
    fn agent(&self) -> Agent;
    fn config_path(&self) -> PathBuf;
    fn read_server(&self, id: &str) -> Result<Option<Value>>;
    fn list_servers(&self) -> Result<Vec<String>>;
    fn write_server(&self, id: &str, server: &McpLocalServer) -> Result<()>;
    fn remove_server(&self, id: &str) -> Result<()>;
}

pub struct OpenCodeMcpAdapter {
    env: Environment,
}

pub fn open_code_config_path(env: &Environment) -> PathBuf {
    env.opencode_config_path()
}

pub fn create_open_code_mcp_adapter(env: Environment) -> OpenCodeMcpAdapter {
    OpenCodeMcpAdapter { env }
}

impl McpAgentAdapter for OpenCodeMcpAdapter {
    fn agent(&self) -> Agent {
        Agent::OpenCode
    }

    fn config_path(&self) -> PathBuf {
        open_code_config_path(&self.env)
    }

    fn read_server(&self, id: &str) -> Result<Option<Value>> {
        let path = self.config_path();
        let Some(text) = read_configuration_file(&path)? else {
            return Ok(None);
        };
        let root = parse_document(&text)?;
        let Some(mcp) = find_object_property(&root, "mcp") else {
            return Ok(None);
        };
        if let Some(servers) = find_object_property(mcp, "servers") {
            if let Some(property) = find_property(servers, id) {
                return Ok(Some(node_value(&property.value)));
            }
        }
        Ok(find_property(mcp, id).map(|property| node_value(&property.value)))
    }

    fn list_servers(&self) -> Result<Vec<String>> {
        let path = self.config_path();
        let Some(text) = read_configuration_file(&path)? else {
            return Ok(Vec::new());
        };
        let root = parse_document(&text)?;
        let Some(mcp) = find_object_property(&root, "mcp") else {
            return Ok(Vec::new());
        };
        let mut ids = std::collections::BTreeSet::new();
        if let Some(crate::mcp::jsonc::JsoncNode::Object { properties, .. }) =
            find_object_property(mcp, "servers")
        {
            for property in properties {
                ids.insert(property.key.clone());
            }
        }
        if let crate::mcp::jsonc::JsoncNode::Object { properties, .. } = mcp {
            for property in properties {
                if property.key != "servers" && property.key != "timeout" {
                    ids.insert(property.key.clone());
                }
            }
        }
        Ok(ids.into_iter().collect())
    }

    fn write_server(&self, id: &str, server: &McpLocalServer) -> Result<()> {
        let path = self.config_path();
        let existing = read_configuration_file(&path)?;
        let text = existing.unwrap_or_else(|| {
            "{\n  \"$schema\": \"https://opencode.ai/config.json\"\n}\n".to_string()
        });
        let next = write_server_into_document(&text, id, server)?;
        write_configuration_file(&path, Agent::OpenCode, &next, &self.env)
    }

    fn remove_server(&self, id: &str) -> Result<()> {
        let path = self.config_path();
        let Some(existing) = read_configuration_file(&path)? else {
            return Ok(());
        };
        let next = remove_server_from_document(&existing, id)?;
        write_configuration_file(&path, Agent::OpenCode, &next, &self.env)
    }
}

pub struct CodexMcpAdapter {
    env: Environment,
}

pub fn codex_config_path(env: &Environment) -> PathBuf {
    env.codex_config_path()
}

pub fn create_codex_mcp_adapter(env: Environment) -> CodexMcpAdapter {
    CodexMcpAdapter { env }
}

impl McpAgentAdapter for CodexMcpAdapter {
    fn agent(&self) -> Agent {
        Agent::Codex
    }

    fn config_path(&self) -> PathBuf {
        codex_config_path(&self.env)
    }

    fn read_server(&self, id: &str) -> Result<Option<Value>> {
        let text = self.read_config()?;
        match find_section(&text, id)? {
            Some(section) => Ok(Some(serde_json::to_value(parse_section(
                &section.body,
                id,
            )?)?)),
            None => Ok(None),
        }
    }

    fn list_servers(&self) -> Result<Vec<String>> {
        let text = self.read_config()?;
        Ok(section_ids(&text))
    }

    fn write_server(&self, id: &str, server: &McpLocalServer) -> Result<()> {
        let text = self.read_config()?;
        let section = find_section(&text, id)?;
        let block = format!("{}\n", serialize_server(id, server)?);
        let next = match section {
            Some(section) => format!(
                "{}{}{}",
                &text[..section.start],
                block,
                &text[section.end..]
            ),
            None => format!(
                "{}{}{}{}",
                text,
                if !text.is_empty() && !text.ends_with('\n') {
                    "\n"
                } else {
                    ""
                },
                if !text.is_empty() { "\n" } else { "" },
                block
            ),
        };
        self.write_config(&next)
    }

    fn remove_server(&self, id: &str) -> Result<()> {
        let text = self.read_config()?;
        let section = find_section(&text, id)?;
        let Some(section) = section else {
            return Ok(());
        };
        let next = format!("{}{}", &text[..section.start], &text[section.end..]);
        let collapsed = Regex::new(r"\n{3,}")
            .expect("valid newline regex")
            .replace_all(&next, "\n\n")
            .to_string();
        let trimmed = collapsed.trim_end().to_string();
        self.write_config(&if trimmed.is_empty() {
            String::new()
        } else {
            format!("{trimmed}\n")
        })
    }
}

impl CodexMcpAdapter {
    fn read_config(&self) -> Result<String> {
        Ok(read_configuration_file(&self.config_path())?.unwrap_or_default())
    }

    fn write_config(&self, content: &str) -> Result<()> {
        write_configuration_file(&self.config_path(), Agent::Codex, content, &self.env)
    }
}

struct CodexSection {
    start: usize,
    end: usize,
    body: String,
}

fn find_section(text: &str, id: &str) -> Result<Option<CodexSection>> {
    let header_regex = Regex::new(r"^\[mcp_servers\.([^\]]+)\]\s*$").expect("valid section regex");
    let mut matches: Vec<(usize, usize, String)> = Vec::new();
    // Match per line to keep offsets independent from multiline `\s*` quirks.
    // Build a char offset map for line starts.
    let mut offset = 0usize;
    let mut line_starts = Vec::new();
    for line in text.split_inclusive('\n') {
        line_starts.push(offset);
        offset += line.len();
    }
    if line_starts.is_empty() {
        line_starts.push(0);
    }
    for line_start in &line_starts {
        let rest = &text[*line_start..];
        let line = rest.split('\n').next().unwrap_or("");
        if let Some(captures) = header_regex.captures(line) {
            let matched = captures.get(0).expect("whole match");
            matches.push((
                *line_start,
                *line_start + matched.start() + matched.as_str().len(),
                captures[1].to_string(),
            ));
        }
    }
    let found: Vec<_> = matches
        .into_iter()
        .filter(|(_, _, candidate)| candidate == id)
        .collect();
    if found.len() > 1 {
        return Err(NixError::new(format!(
            "Codex configuration has a duplicate [mcp_servers.{id}] section"
        )));
    }
    let Some((start, after_header, _)) = found.into_iter().next() else {
        return Ok(None);
    };
    // `\s*$` matches trailing whitespace before the newline only; after_header
    // is the end of the header line (excluding the line break).
    let remainder = &text[after_header..];
    let next_header = remainder.match_indices('\n').find_map(|(index, _)| {
        let line_start = index + 1;
        remainder[line_start..]
            .starts_with('[')
            .then_some(line_start)
    });
    // Also consider a header at the very start of the remainder (no newline).
    let end = if remainder.starts_with('[') {
        after_header
    } else if let Some(next) = next_header {
        after_header + next
    } else {
        text.len()
    };
    Ok(Some(CodexSection {
        start,
        end,
        body: text[start..end].to_string(),
    }))
}

fn section_ids(text: &str) -> Vec<String> {
    let header_regex = Regex::new(r"^\[mcp_servers\.([^\]]+)\]\s*$").expect("valid section regex");
    let mut ids = std::collections::BTreeSet::new();
    for line in text.lines() {
        if let Some(captures) = header_regex.captures(line) {
            ids.insert(captures[1].to_string());
        }
    }
    ids.into_iter().collect()
}

fn parse_section(body: &str, id: &str) -> Result<McpLocalServer> {
    let command = parse_string(body, "command")?.ok_or_else(|| {
        NixError::new(format!(
            "Invalid Codex MCP section for {id}: command is missing"
        ))
    })?;
    let args = parse_args(body)?;
    let cwd = parse_string(body, "cwd")?;
    let environment = parse_environment(body)?;
    let timeout = parse_integer(body, "startup_timeout_sec")?;
    let mut full_command = vec![command];
    full_command.extend(args);
    Ok(McpLocalServer {
        kind: "local".to_string(),
        command: full_command,
        cwd,
        environment,
        timeout,
    })
}

fn parse_string(body: &str, key: &str) -> Result<Option<String>> {
    let pattern = format!(r#"(?m)^{key}\s*=\s*"((?:[^"\\]|\\.)*)""#);
    let regex = Regex::new(&pattern).map_err(|error| NixError::new(error.to_string()))?;
    Ok(regex
        .captures(body)
        .and_then(|captures| captures.get(1))
        .map(|value| unescape(value.as_str())))
}

fn parse_integer(body: &str, key: &str) -> Result<Option<u64>> {
    let pattern = format!(r"(?m)^{key}\s*=\s*(\d+)");
    let regex = Regex::new(&pattern).map_err(|error| NixError::new(error.to_string()))?;
    Ok(regex
        .captures(body)
        .and_then(|captures| captures.get(1))
        .and_then(|value| value.as_str().parse::<u64>().ok()))
}

fn parse_args(body: &str) -> Result<Vec<String>> {
    let regex = Regex::new(r"(?m)^args\s*=\s*\[([\s\S]*?)\]")
        .map_err(|error| NixError::new(error.to_string()))?;
    let Some(captures) = regex.captures(body) else {
        return Ok(Vec::new());
    };
    let Some(inner) = captures.get(1).map(|value| value.as_str()) else {
        return Ok(Vec::new());
    };
    let item_regex =
        Regex::new(r#""((?:[^"\\]|\\.)*)""#).map_err(|error| NixError::new(error.to_string()))?;
    Ok(item_regex
        .captures_iter(inner)
        .filter_map(|item| item.get(1).map(|value| unescape(value.as_str())))
        .collect())
}

fn parse_environment(body: &str) -> Result<Option<BTreeMap<String, String>>> {
    let regex = Regex::new(r"(?m)^env\s*=\s*\{([\s\S]*?)\}")
        .map_err(|error| NixError::new(error.to_string()))?;
    let Some(captures) = regex.captures(body) else {
        return Ok(None);
    };
    let Some(inner) = captures.get(1).map(|value| value.as_str()) else {
        return Ok(None);
    };
    let pair_regex = Regex::new(r#"([A-Za-z_][A-Za-z0-9_]*)\s*=\s*"((?:[^"\\]|\\.)*)""#)
        .map_err(|error| NixError::new(error.to_string()))?;
    let mut entries = BTreeMap::new();
    for pair in pair_regex.captures_iter(inner) {
        let key = pair
            .get(1)
            .map(|value| value.as_str())
            .unwrap_or("")
            .to_string();
        let value = unescape(pair.get(2).map(|value| value.as_str()).unwrap_or(""));
        entries.insert(key, value);
    }
    Ok(if entries.is_empty() {
        None
    } else {
        Some(entries)
    })
}

fn serialize_server(id: &str, server: &McpLocalServer) -> Result<String> {
    let Some(executable) = server.command.first() else {
        return Err(NixError::new(
            "An MCP server command requires an executable.",
        ));
    };
    let args = &server.command[1..];
    let mut lines = vec![
        format!("[mcp_servers.{id}]"),
        format!("command = {}", quote(executable)),
    ];
    if !args.is_empty() {
        lines.push("args = [".to_string());
        for arg in args {
            lines.push(format!("  {},", quote(arg)));
        }
        lines.push("]".to_string());
    }
    if let Some(cwd) = &server.cwd {
        lines.push(format!("cwd = {}", quote(cwd)));
    }
    if let Some(environment) = &server.environment {
        let pairs: Vec<String> = environment
            .iter()
            .map(|(key, value)| format!("{key} = {}", quote(value)))
            .collect();
        lines.push(format!("env = {{ {} }}", pairs.join(", ")));
    }
    if let Some(timeout) = server.timeout {
        lines.push(format!("startup_timeout_sec = {timeout}"));
    }
    Ok(lines.join("\n"))
}

fn quote(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

fn unescape(value: &str) -> String {
    serde_json::from_str::<String>(&format!("\"{value}\"")).unwrap_or_else(|_| value.to_string())
}
