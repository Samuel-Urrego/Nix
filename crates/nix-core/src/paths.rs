use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Agent {
    #[serde(rename = "opencode")]
    OpenCode,
    #[serde(rename = "codex")]
    Codex,
}

impl Agent {
    pub const ALL: [Agent; 2] = [Agent::OpenCode, Agent::Codex];

    pub fn as_str(self) -> &'static str {
        match self {
            Agent::OpenCode => "opencode",
            Agent::Codex => "codex",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "opencode" => Some(Agent::OpenCode),
            "codex" => Some(Agent::Codex),
            _ => None,
        }
    }
}

impl std::fmt::Display for Agent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Environment used to resolve every global path. The CLI builds it from the
/// process environment; tests inject explicit variables instead of mutating
/// process-wide state.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    vars: BTreeMap<String, String>,
}

fn normalize_env_key(key: &str) -> String {
    if cfg!(windows) {
        key.to_ascii_uppercase()
    } else {
        key.to_string()
    }
}

impl Environment {
    pub fn from_process() -> Self {
        let mut env = Self::default();
        for (key, value) in std::env::vars() {
            env.vars.insert(normalize_env_key(&key), value);
        }
        env
    }

    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let mut env = Self::default();
        for (key, value) in pairs {
            env.vars
                .insert(normalize_env_key(&key.into()), value.into());
        }
        env
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self {
        let key = normalize_env_key(&key.into());
        self.vars.insert(key, value.into());
        self
    }

    pub fn remove(&mut self, key: &str) -> &mut Self {
        self.vars.remove(&normalize_env_key(key));
        self
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars
            .get(&normalize_env_key(key))
            .map(|value| value.as_str())
    }

    pub fn get_trimmed(&self, key: &str) -> Option<&str> {
        self.get(key)
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    pub fn vars(&self) -> &BTreeMap<String, String> {
        &self.vars
    }

    pub fn home_directory(&self) -> PathBuf {
        if let Some(home) = self.get("HOME").filter(|value| !value.is_empty()) {
            return absolute_path(Path::new(home));
        }
        if let Some(home) = self.get("USERPROFILE").filter(|value| !value.is_empty()) {
            return absolute_path(Path::new(home));
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    pub fn nix_home(&self) -> PathBuf {
        if let Some(override_path) = self.get_trimmed("NIX_AI_HOME") {
            return absolute_path(Path::new(override_path));
        }
        if cfg!(windows) || self.get("APPDATA").is_some_and(|value| !value.is_empty()) {
            let app_data = self
                .get("APPDATA")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| self.home_directory().join("AppData").join("Roaming"));
            return app_data.join("Nix AI Stack");
        }
        let config_home = match self.get_trimmed("XDG_CONFIG_HOME") {
            Some(value) => absolute_path(Path::new(value)),
            None => self.home_directory().join(".config"),
        };
        config_home.join("nix-ai")
    }

    pub fn nix_config_path(&self) -> PathBuf {
        self.nix_home().join("config.json")
    }

    pub fn managed_directory(&self) -> PathBuf {
        self.nix_home().join("managed")
    }

    pub fn managed_skills_path(&self) -> PathBuf {
        self.managed_directory().join("skills.json")
    }

    pub fn managed_mcp_path(&self) -> PathBuf {
        self.managed_directory().join("mcp.json")
    }

    pub fn managed_agents_path(&self) -> PathBuf {
        self.managed_directory().join("agents.json")
    }

    pub fn backups_directory(&self) -> PathBuf {
        self.nix_home().join("backups")
    }

    pub fn component_backups_directory(&self) -> PathBuf {
        self.backups_directory().join("components")
    }

    pub fn stack_state_path(&self) -> PathBuf {
        self.nix_home().join("state.json")
    }

    pub fn project_state_directory(&self, project_root: &Path) -> PathBuf {
        let canonical = absolute_path(project_root);
        let canonical = if cfg!(windows) {
            canonical.to_string_lossy().to_lowercase()
        } else {
            canonical.to_string_lossy().to_string()
        };
        let mut hasher = Sha256::new();
        hasher.update(canonical.as_bytes());
        let hex = hex_encode(&hasher.finalize());
        self.nix_home().join("projects").join(&hex[..16])
    }

    pub fn project_workflows_directory(&self, project_root: &Path) -> PathBuf {
        self.project_state_directory(project_root).join("workflows")
    }

    pub fn project_ideas_directory(&self, project_root: &Path) -> PathBuf {
        self.project_state_directory(project_root).join("ideas")
    }

    pub fn project_reviews_directory(&self, project_root: &Path) -> PathBuf {
        self.project_state_directory(project_root).join("reviews")
    }

    pub fn project_judgment_directory(&self, project_root: &Path) -> PathBuf {
        self.project_state_directory(project_root)
            .join("judgment-day")
    }

    pub fn opencode_config_directory(&self) -> PathBuf {
        let config_home = match self.get_trimmed("XDG_CONFIG_HOME") {
            Some(value) => absolute_path(Path::new(value)),
            None => self.home_directory().join(".config"),
        };
        config_home.join("opencode")
    }

    pub fn opencode_config_path(&self) -> PathBuf {
        let directory = self.opencode_config_directory();
        let jsonc = directory.join("opencode.jsonc");
        if jsonc.exists() {
            jsonc
        } else {
            directory.join("opencode.json")
        }
    }

    pub fn opencode_commands_directory(&self) -> PathBuf {
        self.opencode_config_directory().join("commands")
    }

    pub fn opencode_agents_directory(&self) -> PathBuf {
        self.opencode_config_directory().join("agents")
    }

    pub fn opencode_skills_directory(&self) -> PathBuf {
        self.opencode_config_directory().join("skills")
    }

    pub fn opencode_plugins_directory(&self) -> PathBuf {
        self.opencode_config_directory().join("plugins")
    }

    pub fn codex_home(&self) -> PathBuf {
        match self.get_trimmed("CODEX_HOME") {
            Some(value) => absolute_path(Path::new(value)),
            None => self.home_directory().join(".codex"),
        }
    }

    pub fn codex_config_path(&self) -> PathBuf {
        self.codex_home().join("config.toml")
    }

    pub fn codex_hooks_path(&self) -> PathBuf {
        self.codex_home().join("hooks.json")
    }

    pub fn codex_agents_directory(&self) -> PathBuf {
        self.codex_home().join("agents")
    }

    pub fn codex_user_skills_directory(&self) -> PathBuf {
        self.home_directory().join(".agents").join("skills")
    }

    pub fn global_skill_target_path(&self, agent: Agent, skill_id: &str) -> PathBuf {
        let root = match agent {
            Agent::OpenCode => self.opencode_skills_directory(),
            Agent::Codex => self.codex_user_skills_directory(),
        };
        root.join(skill_id)
    }

    fn path_entries(&self) -> Vec<PathBuf> {
        self.get("PATH")
            .unwrap_or("")
            .split(if cfg!(windows) { ';' } else { ':' })
            .filter(|entry| !entry.is_empty())
            .map(PathBuf::from)
            .collect()
    }

    /// Searches PATH for an executable, honoring the Windows executable
    /// extensions. A name containing a path separator is checked directly.
    pub fn find_executable(&self, name: &str) -> Option<PathBuf> {
        if name.contains('/') || name.contains('\\') {
            let path = PathBuf::from(name);
            return path.exists().then_some(path);
        }
        let extensions: &[&str] = if cfg!(windows) {
            &[".exe", ".cmd", ".bat", ""]
        } else {
            &[""]
        };
        for directory in self.path_entries() {
            for extension in extensions {
                let candidate = directory.join(format!("{name}{extension}"));
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    pub fn find_executables_for_chrome(&self) -> Option<PathBuf> {
        ["chrome", "msedge", "chromium", "google-chrome"]
            .iter()
            .find_map(|name| self.find_executable(name))
    }
}

/// Lexically resolves a path without touching the filesystem, so destinations
/// that do not exist yet still resolve predictably.
pub fn absolute_path(path: &Path) -> PathBuf {
    let base = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut normalized = PathBuf::new();
    for component in base.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

pub fn resolve_from_cwd(path: &Path) -> PathBuf {
    absolute_path(path)
}

/// Joins slash-separated relative segments onto a root after rejecting any
/// traversal or absolute segment.
pub fn join_relative(root: &Path, relative: &str) -> Result<PathBuf> {
    assert_safe_relative_path(relative, "path")?;
    let mut result = root.to_path_buf();
    for segment in relative.split('/') {
        result.push(segment);
    }
    Ok(result)
}

/// Rejects empty, absolute, backslash, drive-letter and dot segments.
pub fn assert_safe_relative_path(relative_path: &str, label: &str) -> Result<()> {
    let bad = relative_path.is_empty()
        || relative_path.contains('\\')
        || relative_path.starts_with('/')
        || relative_path
            .as_bytes()
            .get(1)
            .is_some_and(|byte| *byte == b':')
        || relative_path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..");
    if bad {
        return Err(crate::error::NixError::new(format!(
            "Unsafe {label}: {relative_path}"
        )));
    }
    Ok(())
}

/// Resolves `relative_path` under `root` and refuses anything that escapes it.
pub fn resolve_within(root: &Path, relative_path: &str) -> Result<PathBuf> {
    assert_safe_relative_path(relative_path, "path")?;
    let absolute_root = absolute_path(root);
    let mut target = absolute_root.clone();
    for segment in relative_path.split('/') {
        target.push(segment);
    }
    let relative = target.strip_prefix(&absolute_root).ok();
    match relative {
        Some(relative) if relative.as_os_str().is_empty() => Err(crate::error::NixError::new(
            format!("Path escapes its allowed root: {relative_path}"),
        )),
        Some(_) => Ok(target),
        None => Err(crate::error::NixError::new(format!(
            "Path escapes its allowed root: {relative_path}"
        ))),
    }
}

/// Relative path from an ancestor directory, using `/` separators, when the
/// target lives inside it. Returns `None` for the ancestor itself or outside.
pub fn relative_inside(directory: &Path, target: &Path) -> Option<String> {
    let dir = absolute_path(directory);
    let file = absolute_path(target);
    let relative = file.strip_prefix(&dir).ok()?;
    if relative.as_os_str().is_empty() {
        return None;
    }
    let joined = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/");
    Some(joined)
}

pub fn path_to_forward_slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn shorten_path(value: &str, home: Option<&Path>) -> String {
    let Some(home) = home else {
        return value.to_string();
    };
    let home_text = home.to_string_lossy();
    if home_text.is_empty() {
        value.to_string()
    } else {
        value.replace(home_text.as_ref(), "~")
    }
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(TABLE[(byte >> 4) as usize] as char);
        out.push(TABLE[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_encode(&hasher.finalize())
}

pub fn sha256_hex_str(value: &str) -> String {
    sha256_hex(value.as_bytes())
}

pub fn file_exists(path: &Path) -> bool {
    path.exists()
}

pub fn is_missing_error(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

/// Reads an optional file, returning `Ok(None)` when it does not exist.
pub fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if is_missing_error(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn read_optional_string(path: &Path) -> Result<Option<String>> {
    match read_optional(path)? {
        Some(bytes) => {
            Ok(Some(String::from_utf8(bytes).map_err(|error| {
                crate::error::NixError::new(error.to_string())
            })?))
        }
        None => Ok(None),
    }
}

pub fn write_json_pretty<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    std::fs::write(path, text)?;
    Ok(())
}

pub fn iso_now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn iso_compact_stamp() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}
