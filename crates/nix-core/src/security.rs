use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use regex::Regex;
use serde_json::{Map, Value};

use crate::assets::SECURITY_HOOK_FILES;
use crate::error::{NixError, Result};
use crate::paths::{absolute_path, is_missing_error, read_optional_string, Agent, Environment};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportedShell {
    PowerShell,
    Cmd,
    GitBash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityShell {
    PowerShell,
    Cmd,
    GitBash,
    WindowsAuto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityDecisionAction {
    Allow,
    Block,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityDecision {
    pub action: SecurityDecisionAction,
    pub reason: String,
    pub rule: Option<&'static str>,
}

impl SecurityDecision {
    fn allow() -> Self {
        Self {
            action: SecurityDecisionAction::Allow,
            reason: "No supported destructive operation was detected.".to_string(),
            rule: None,
        }
    }
    fn block(rule: &'static str, reason: String) -> Self {
        Self {
            action: SecurityDecisionAction::Block,
            reason,
            rule: Some(rule),
        }
    }
    fn unsupported(reason: &str) -> Self {
        Self {
            action: SecurityDecisionAction::Unsupported,
            reason: reason.to_string(),
            rule: None,
        }
    }
}

#[derive(Debug, Clone)]
struct Token {
    value: String,
    quoted: bool,
}

/// A deliberately narrow, defense-in-depth policy for common Windows shell
/// invocations.
pub fn evaluate_destructive_command(shell: SupportedShell, command: &str) -> SecurityDecision {
    if command.trim().is_empty() {
        return SecurityDecision::allow();
    }
    if shell == SupportedShell::PowerShell {
        let encoded = Regex::new(r"(?i)(?:^|\s)-(?:encodedcommand|enc)(?:\s|$)")
            .expect("valid encoded regex");
        if encoded.is_match(command) {
            return SecurityDecision::unsupported(
                "Encoded PowerShell payloads cannot be inspected safely.",
            );
        }
    }
    let Some(parsed) = tokenize(command, shell) else {
        return SecurityDecision::unsupported("Unbalanced quoting or unsupported command syntax.");
    };
    let dynamic =
        Regex::new(r"(?i)\$\(|`|\|\s*(?:sh|bash|cmd|powershell)\b").expect("valid dynamic regex");
    if parsed
        .iter()
        .any(|token| !token.quoted && dynamic.is_match(&token.value))
    {
        return SecurityDecision::unsupported(
            "Dynamic command construction cannot be inspected safely.",
        );
    }
    let pipe_to_shell = parsed.windows(2).any(|pair| {
        !pair[0].quoted
            && pair[0].value == "|"
            && !pair[1].quoted
            && matches!(
                pair[1].value.to_lowercase().as_str(),
                "sh" | "bash" | "cmd" | "powershell" | "pwsh"
            )
    });
    if pipe_to_shell {
        return SecurityDecision::unsupported(
            "Dynamic command construction cannot be inspected safely.",
        );
    }
    for group in split_commands(&parsed) {
        let decision = inspect_invocation(shell, &group, 0);
        if decision.action != SecurityDecisionAction::Allow {
            return decision;
        }
    }
    SecurityDecision::allow()
}

/// Conservatively covers OpenCode's configurable Windows shell when its active
/// shell is not exposed by the hook event.
pub fn evaluate_windows_destructive_command(command: &str) -> SecurityDecision {
    let decisions: Vec<SecurityDecision> = [
        SupportedShell::PowerShell,
        SupportedShell::Cmd,
        SupportedShell::GitBash,
    ]
    .iter()
    .map(|shell| evaluate_destructive_command(*shell, command))
    .collect();
    if let Some(blocked) = decisions
        .iter()
        .find(|decision| decision.action == SecurityDecisionAction::Block)
    {
        return blocked.clone();
    }
    if let Some(unsupported) = decisions
        .iter()
        .find(|decision| decision.action == SecurityDecisionAction::Unsupported)
    {
        return unsupported.clone();
    }
    SecurityDecision::allow()
}

fn inspect_invocation(shell: SupportedShell, tokens: &[Token], depth: usize) -> SecurityDecision {
    if depth > 3 {
        return SecurityDecision::unsupported(
            "Nested shell wrapper depth exceeds the inspection limit.",
        );
    }
    let words: Vec<String> = tokens.iter().map(|token| token.value.clone()).collect();
    if words.is_empty() {
        return SecurityDecision::allow();
    }
    let first = basename(&words[0]).to_lowercase();
    if shell == SupportedShell::Cmd && first == "cmd" {
        let marker = words
            .iter()
            .position(|word| Regex::new(r"(?i)^/(?:c|k)$").unwrap().is_match(word));
        let Some(marker) = marker else {
            return SecurityDecision::allow();
        };
        return inspect_invocation(SupportedShell::Cmd, &tokens[marker + 1..], depth + 1);
    }
    if shell == SupportedShell::PowerShell
        && Regex::new(r"(?i)^(?:powershell|pwsh)(?:\.exe)?$")
            .unwrap()
            .is_match(&first)
    {
        if words.iter().any(|word| {
            Regex::new(r"(?i)^-(?:encodedcommand|enc)$")
                .unwrap()
                .is_match(word)
        }) {
            return SecurityDecision::unsupported(
                "Encoded PowerShell payloads cannot be inspected safely.",
            );
        }
        let marker = words
            .iter()
            .position(|word| Regex::new(r"(?i)^-(?:command|c)$").unwrap().is_match(word));
        let Some(marker) = marker else {
            return SecurityDecision::allow();
        };
        let inner = words[marker + 1..].join(" ");
        let tokens = tokenize(&inner, SupportedShell::PowerShell).unwrap_or_default();
        return inspect_invocation(SupportedShell::PowerShell, &tokens, depth + 1);
    }
    if shell == SupportedShell::GitBash
        && Regex::new(r"(?i)^(?:bash|sh|zsh)(?:\.exe)?$")
            .unwrap()
            .is_match(&first)
    {
        let marker = words
            .iter()
            .position(|word| Regex::new(r"(?i)^-c$").unwrap().is_match(word));
        let Some(marker) = marker else {
            return SecurityDecision::allow();
        };
        let inner = words[marker + 1..].join(" ");
        let tokens = tokenize(&inner, SupportedShell::GitBash).unwrap_or_default();
        return inspect_invocation(SupportedShell::GitBash, &tokens, depth + 1);
    }
    if let Some(decision) = inspect_file_deletion(shell, &words) {
        return decision;
    }
    inspect_sql(&words)
}

fn inspect_file_deletion(shell: SupportedShell, words: &[String]) -> Option<SecurityDecision> {
    let command = basename(&words[0]).to_lowercase();
    match shell {
        SupportedShell::PowerShell => {
            if Regex::new(r"(?i)^(?:remove-item|ri|rm|rmdir|del|erase)$")
                .unwrap()
                .is_match(&command)
            {
                let recursive = words
                    .iter()
                    .any(|word| Regex::new(r"(?i)^-(?:recurse|r)$").unwrap().is_match(word));
                let force = words
                    .iter()
                    .any(|word| Regex::new(r"(?i)^-(?:force|f)$").unwrap().is_match(word));
                let targets: Vec<&String> = words[1..]
                    .iter()
                    .filter(|word| !word.starts_with('-'))
                    .collect();
                if recursive {
                    if let Some(target) = targets.iter().find(|target| is_broad_target(target)) {
                        return Some(deletion_block("PowerShell", target));
                    }
                    if force && targets.is_empty() {
                        return Some(deletion_block("PowerShell", "<implicit target>"));
                    }
                }
            }
        }
        SupportedShell::Cmd => {
            if Regex::new(r"(?i)^(?:del|erase|rd|rmdir)$")
                .unwrap()
                .is_match(&command)
            {
                let recursive = words
                    .iter()
                    .any(|word| Regex::new(r"(?i)^/s$").unwrap().is_match(word));
                let targets: Vec<&String> = words[1..]
                    .iter()
                    .filter(|word| !word.starts_with('/'))
                    .collect();
                if recursive {
                    if let Some(target) = targets.iter().find(|target| is_broad_target(target)) {
                        return Some(deletion_block("cmd.exe", target));
                    }
                    if targets.is_empty() {
                        return Some(deletion_block("cmd.exe", "<implicit target>"));
                    }
                }
            }
        }
        SupportedShell::GitBash => {
            if Regex::new(r"(?i)^(?:rm|unlink)$")
                .unwrap()
                .is_match(&command)
            {
                let recursive = words.iter().any(|word| is_recursive_force_flag(word));
                let targets: Vec<&String> = words[1..]
                    .iter()
                    .filter(|word| !word.starts_with('-'))
                    .collect();
                if recursive {
                    if let Some(target) = targets.iter().find(|target| is_broad_target(target)) {
                        return Some(deletion_block("Git Bash", target));
                    }
                    if targets.is_empty() {
                        return Some(deletion_block("Git Bash", "<implicit target>"));
                    }
                }
            }
        }
    }
    None
}

fn inspect_sql(words: &[String]) -> SecurityDecision {
    let executable = basename(&words[0]).to_lowercase();
    if !Regex::new(r"(?i)^(?:psql|mysql|mariadb|sqlite3|sqlcmd)(?:\.exe)?$")
        .unwrap()
        .is_match(&executable)
    {
        return SecurityDecision::allow();
    }
    let marker = words.iter().position(|word| {
        Regex::new(r"(?i)^(?:-c|--command|--execute|-e|-q)$")
            .unwrap()
            .is_match(word)
    });
    let Some(marker) = marker else {
        return SecurityDecision::allow();
    };
    let sql = words[marker + 1..].join(" ");
    let normalized = strip_sql_comments(&sql);
    let normalized = normalized.trim_end();
    let normalized = Regex::new(r";\s*$")
        .unwrap()
        .replace(normalized, "")
        .trim()
        .to_string();
    let destructive = Regex::new(r"(?i)\b(?:drop|truncate)\s+(?:table|database|schema|index|view|sequence|function|procedure|trigger|role|user)\b").unwrap().is_match(&normalized)
        || Regex::new(r#"(?i)\bdelete\s+from\s+[\w."`\[\]-]+\s*(?:;|$)"#).unwrap().is_match(&normalized)
        || (Regex::new(r#"(?i)\bupdate\s+[\w."`\[\]-]+\s+set\b[\s\S]*?(?:;|$)"#)
            .unwrap()
            .is_match(&normalized)
            && !Regex::new(r"(?i)\bwhere\b").unwrap().is_match(&normalized));
    if destructive {
        SecurityDecision::block(
            "destructive-sql",
            "The SQL statement may destroy database objects or affect every row; inspect and scope it before re-submitting.".to_string(),
        )
    } else {
        SecurityDecision::allow()
    }
}

fn tokenize(command: &str, shell: SupportedShell) -> Option<Vec<Token>> {
    let chars: Vec<char> = command.chars().collect();
    let mut result = Vec::new();
    let mut value = String::new();
    let mut quote: Option<char> = None;
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in chars.iter().enumerate() {
        let ch = *ch;
        if escaped {
            value.push(ch);
            escaped = false;
            continue;
        }
        let next = chars.get(index + 1).copied();
        if shell != SupportedShell::PowerShell
            && ch == '\\'
            && quote != Some('\'')
            && next.is_some_and(|next| next.is_whitespace() || matches!(next, '\'' | '"' | '\\'))
        {
            escaped = true;
            continue;
        }
        if let Some(active_quote) = quote {
            if ch == active_quote {
                quote = None;
            } else {
                value.push(ch);
            }
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            quoted = true;
            continue;
        }
        if ch.is_whitespace() {
            if !value.is_empty() {
                result.push(Token {
                    value: std::mem::take(&mut value),
                    quoted,
                });
                quoted = false;
            }
            continue;
        }
        value.push(ch);
    }
    if escaped {
        value.push('\\');
    }
    if quote.is_some() {
        return None;
    }
    if !value.is_empty() {
        result.push(Token { value, quoted });
    }
    Some(result)
}

fn split_commands(tokens: &[Token]) -> Vec<Vec<Token>> {
    let mut groups: Vec<Vec<Token>> = vec![Vec::new()];
    for token in tokens {
        if matches!(token.value.as_str(), ";" | "&&" | "||" | "&") && !token.quoted {
            groups.push(Vec::new());
        } else if let Some(group) = groups.last_mut() {
            group.push(token.clone());
        }
    }
    groups
}

fn is_broad_target(target: &str) -> bool {
    let value = target
        .replace(['"', '\''], "")
        .replace('\\', "/")
        .trim()
        .to_string();
    let first = Regex::new(r"(?i)^(?:/|\*|\./\*|\.\./\*|[a-z]:/?|[a-z]:/?(?:\*|\.\*)?)$").unwrap();
    let second = Regex::new(r"(?i)^(?:[a-z]:/)?(?:\*|\.\*)$").unwrap();
    let third =
        Regex::new(r"(?i)^(?:[a-z]:/)?(?:windows|system32|users|program files)/?$").unwrap();
    first.is_match(&value) || second.is_match(&value) || third.is_match(&value)
}

fn deletion_block(shell_name: &str, target: &str) -> SecurityDecision {
    SecurityDecision::block(
        "broad-file-deletion",
        format!(
            "{shell_name} recursive deletion targets a filesystem root, broad wildcard, or protected system directory ({target}); narrow the target and re-submit."
        ),
    )
}

fn is_recursive_force_flag(word: &str) -> bool {
    if word.eq_ignore_ascii_case("--recursive") {
        return true;
    }
    let Some(flags) = word.strip_prefix('-') else {
        return false;
    };
    !flags.is_empty()
        && flags.chars().all(|ch| ch.is_ascii_alphabetic())
        && flags.to_ascii_lowercase().contains('r')
        && flags.to_ascii_lowercase().contains('f')
}

fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn strip_sql_comments(sql: &str) -> String {
    let without_line = Regex::new(r"--[^\r\n]*")
        .unwrap()
        .replace_all(sql, " ")
        .to_string();
    Regex::new(r"/\*[\s\S]*?\*/")
        .unwrap()
        .replace_all(&without_line, " ")
        .to_string()
}

// ---------------------------------------------------------------------------
// Security hooks installer (global Codex + OpenCode adapters)
// ---------------------------------------------------------------------------

pub const CODEX_MATCHER: &str = "Bash|PowerShell|Cmd";
pub const RUNTIME_FILES: [&str; 6] = [
    "security-policy.js",
    "codex-hook-adapter.js",
    "opencode-v1-hook-adapter.js",
    "opencode-v2-hook-adapter.js",
    "codex-hook-runtime.js",
    "opencode-plugin.js",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityHooksPlanAction {
    Install,
    AlreadyCurrent,
    Conflict,
}

impl SecurityHooksPlanAction {
    pub fn as_str(self) -> &'static str {
        match self {
            SecurityHooksPlanAction::Install => "install",
            SecurityHooksPlanAction::AlreadyCurrent => "already-current",
            SecurityHooksPlanAction::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SecurityHooksTargets {
    pub codex: String,
    pub opencode: String,
    pub shells: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SecurityHooksPlan {
    pub action: SecurityHooksPlanAction,
    pub targets: SecurityHooksTargets,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityHooksStatus {
    pub enabled: bool,
    pub codex_enabled: bool,
    pub opencode_enabled: bool,
}

pub struct SecurityHooksInstaller {
    env: Environment,
    source_root: Option<PathBuf>,
}

impl SecurityHooksInstaller {
    pub fn new(env: Environment) -> Self {
        Self {
            env,
            source_root: None,
        }
    }

    pub fn with_source_root(env: Environment, source_root: PathBuf) -> Self {
        Self {
            env,
            source_root: Some(source_root),
        }
    }

    fn codex_asset_directory(&self) -> PathBuf {
        self.env.codex_home().join("hooks").join("nix-ai-security")
    }

    fn opencode_asset_directory(&self) -> PathBuf {
        self.env
            .opencode_plugins_directory()
            .join("nix-ai-security")
    }

    fn codex_command(&self) -> String {
        let runtime = self.codex_asset_directory().join("codex-hook-runtime.js");
        format!(
            "node \"{}\"",
            runtime.to_string_lossy().replace('"', "\\\"")
        )
    }

    fn read_runtime_assets(&self) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut assets = BTreeMap::new();
        if let Some(source_root) = &self.source_root {
            let directory = source_root.join("dist").join("core").join("security");
            for name in RUNTIME_FILES {
                let source = directory.join(name);
                let info = std::fs::symlink_metadata(&source)?;
                if !info.is_file() {
                    return Err(NixError::new(format!(
                        "Security hook runtime asset is not a regular file: {name}"
                    )));
                }
                assets.insert(name.to_string(), std::fs::read(&source)?);
            }
            return Ok(assets);
        }
        for (name, contents) in SECURITY_HOOK_FILES {
            assets.insert((*name).to_string(), contents.as_bytes().to_vec());
        }
        Ok(assets)
    }

    pub fn preview(&self, _project_root: &Path) -> SecurityHooksPlan {
        let codex_path = self.env.codex_hooks_path();
        let opencode_path = self.opencode_asset_directory();
        let targets = SecurityHooksTargets {
            codex: codex_path.to_string_lossy().to_string(),
            opencode: opencode_path.to_string_lossy().to_string(),
            shells: vec![
                "PowerShell".to_string(),
                "cmd.exe".to_string(),
                "Git Bash/MSYS".to_string(),
            ],
        };
        let result = (|| -> Result<SecurityHooksPlanAction> {
            let assets = self.read_runtime_assets()?;
            let command = self.codex_command();
            let config = read_codex_config(&codex_path)?;
            let existing_codex = find_managed_codex_entry(&config, &command);
            let codex_assets = read_existing_assets(&self.codex_asset_directory())?;
            let opencode_assets = read_existing_assets(&opencode_path)?;
            if !codex_assets.is_empty() && !is_compatible_asset_subset(&codex_assets, &assets) {
                return Err(NixError::new(
                    "Existing Nix security hook assets differ from this build.",
                ));
            }
            if !opencode_assets.is_empty() && !is_compatible_asset_subset(&opencode_assets, &assets)
            {
                return Err(NixError::new(
                    "The global Nix OpenCode plugin target contains unowned or modified files.",
                ));
            }
            if existing_codex
                && same_asset_set(&codex_assets, &assets)
                && same_asset_set(&opencode_assets, &assets)
            {
                return Ok(SecurityHooksPlanAction::AlreadyCurrent);
            }
            Ok(SecurityHooksPlanAction::Install)
        })();
        match result {
            Ok(action) => SecurityHooksPlan {
                action,
                targets,
                reason: None,
            },
            Err(error) => SecurityHooksPlan {
                action: SecurityHooksPlanAction::Conflict,
                targets,
                reason: Some(error.to_string()),
            },
        }
    }

    pub fn status(&self, _project_root: &Path) -> SecurityHooksStatus {
        let command = self.codex_command();
        let codex_config = read_codex_config(&self.env.codex_hooks_path()).ok();
        let codex_enabled = codex_config
            .as_ref()
            .is_some_and(|config| find_managed_codex_entry(config, &command))
            && directory_has_files(&self.codex_asset_directory(), &RUNTIME_FILES).unwrap_or(false);
        let opencode_enabled =
            directory_has_files(&self.opencode_asset_directory(), &["opencode-plugin.js"])
                .unwrap_or(false);
        SecurityHooksStatus {
            enabled: codex_enabled && opencode_enabled,
            codex_enabled,
            opencode_enabled,
        }
    }

    pub fn install(&self, project_root: &Path) -> Result<&'static str> {
        let plan = self.preview(project_root);
        if plan.action == SecurityHooksPlanAction::Conflict {
            return Err(NixError::new(format!(
                "Security hooks install conflict: {}",
                plan.reason
                    .unwrap_or_else(|| "unknown conflict".to_string())
            )));
        }
        if plan.action == SecurityHooksPlanAction::AlreadyCurrent {
            return Ok("already-current");
        }
        let assets = self.read_runtime_assets()?;
        let config_path = self.env.codex_hooks_path();
        let command = self.codex_command();
        let config = read_codex_config(&config_path)?;
        let next_config = add_managed_codex_entry(&config, &command);
        ensure_safe_directory_absolute(&self.codex_asset_directory(), true)?;
        ensure_safe_directory_absolute(&self.opencode_asset_directory(), true)?;
        write_asset_set(&self.codex_asset_directory(), &assets)?;
        write_asset_set(&self.opencode_asset_directory(), &assets)?;
        write_json_atomically(&config_path, &Value::Object(next_config))?;
        Ok("installed")
    }

    pub fn uninstall(&self, _project_root: &Path) -> Result<()> {
        let config_path = self.env.codex_hooks_path();
        let config = read_codex_config(&config_path)?;
        let assets = self.read_runtime_assets()?;
        let command = self.codex_command();
        ensure_safe_directory_absolute(&self.codex_asset_directory(), false)?;
        ensure_safe_directory_absolute(&self.opencode_asset_directory(), false)?;
        preflight_asset_removal(&self.codex_asset_directory(), &assets)?;
        preflight_asset_removal(&self.opencode_asset_directory(), &assets)?;
        if find_managed_codex_entry(&config, &command) {
            let next = remove_managed_codex_entry(&config, &command);
            write_json_atomically(&config_path, &Value::Object(next))?;
        }
        remove_matching_asset_set(&self.codex_asset_directory(), &assets)?;
        remove_matching_asset_set(&self.opencode_asset_directory(), &assets)?;
        Ok(())
    }
}

fn read_codex_config(config_path: &Path) -> Result<Map<String, Value>> {
    let Some(content) = read_optional_string(config_path)? else {
        return Ok(Map::new());
    };
    let value: Value = serde_json::from_str(&content).map_err(|_| {
        NixError::new("Codex hooks.json is malformed JSON; preserving it without changes.")
    })?;
    let object = value.as_object().cloned().ok_or_else(|| {
        NixError::new(
            "Codex hooks.json has an unsupported structure; preserving it without changes.",
        )
    })?;
    if let Some(hooks) = object.get("hooks") {
        if !hooks.is_object() {
            return Err(NixError::new(
                "Codex hooks.json has an unsupported structure; preserving it without changes.",
            ));
        }
    }
    Ok(object)
}

fn find_managed_codex_entry(config: &Map<String, Value>, command: &str) -> bool {
    let Some(hooks) = config.get("hooks").and_then(Value::as_object) else {
        return false;
    };
    let Some(entries) = hooks.get("PreToolUse").and_then(Value::as_array) else {
        return false;
    };
    entries.iter().any(|entry| {
        entry.get("matcher").and_then(Value::as_str) == Some(CODEX_MATCHER)
            && entry
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(|hooks| {
                    hooks
                        .iter()
                        .any(|hook| hook.get("command").and_then(Value::as_str) == Some(command))
                })
    })
}

fn add_managed_codex_entry(config: &Map<String, Value>, command: &str) -> Map<String, Value> {
    let mut hooks = config
        .get("hooks")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut entries = hooks
        .get("PreToolUse")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !find_managed_codex_entry(config, command) {
        let mut hook = Map::new();
        hook.insert("type".to_string(), Value::String("command".to_string()));
        hook.insert("command".to_string(), Value::String(command.to_string()));
        let mut entry = Map::new();
        entry.insert(
            "matcher".to_string(),
            Value::String(CODEX_MATCHER.to_string()),
        );
        entry.insert("hooks".to_string(), Value::Array(vec![Value::Object(hook)]));
        entries.push(Value::Object(entry));
    }
    hooks.insert("PreToolUse".to_string(), Value::Array(entries));
    let mut next = config.clone();
    next.insert("hooks".to_string(), Value::Object(hooks));
    next
}

fn remove_managed_codex_entry(config: &Map<String, Value>, command: &str) -> Map<String, Value> {
    let Some(hooks) = config.get("hooks").and_then(Value::as_object) else {
        return config.clone();
    };
    let Some(entries) = hooks.get("PreToolUse").and_then(Value::as_array) else {
        return config.clone();
    };
    let filtered: Vec<Value> = entries
        .iter()
        .filter(|entry| {
            let managed = entry.get("matcher").and_then(Value::as_str) == Some(CODEX_MATCHER)
                && entry
                    .get("hooks")
                    .and_then(Value::as_array)
                    .is_some_and(|hooks| {
                        hooks.iter().any(|hook| {
                            hook.get("command").and_then(Value::as_str) == Some(command)
                        })
                    });
            !managed
        })
        .cloned()
        .collect();
    let mut next_hooks = hooks.clone();
    next_hooks.insert("PreToolUse".to_string(), Value::Array(filtered.clone()));
    if filtered.is_empty() {
        next_hooks.remove("PreToolUse");
    }
    let mut next = config.clone();
    if next_hooks.is_empty() {
        next.remove("hooks");
    } else {
        next.insert("hooks".to_string(), Value::Object(next_hooks));
    }
    next
}

fn write_asset_set(directory: &Path, assets: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    std::fs::create_dir_all(directory)?;
    for (name, contents) in assets {
        std::fs::write(directory.join(name), contents)?;
    }
    Ok(())
}

fn read_existing_assets(directory: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if is_missing_error(&error) => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.into()),
    };
    let mut result = BTreeMap::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let file_path = directory.join(&name);
        let info = std::fs::symlink_metadata(&file_path)?;
        if !info.is_file() {
            return Err(NixError::new(format!(
                "Security hook target contains a non-file entry: {name}"
            )));
        }
        result.insert(name, std::fs::read(&file_path)?);
    }
    Ok(result)
}

fn same_asset_set(
    existing: &BTreeMap<String, Vec<u8>>,
    expected: &BTreeMap<String, Vec<u8>>,
) -> bool {
    existing.len() == expected.len()
        && expected
            .iter()
            .all(|(name, contents)| existing.get(name) == Some(contents))
}

fn is_compatible_asset_subset(
    existing: &BTreeMap<String, Vec<u8>>,
    expected: &BTreeMap<String, Vec<u8>>,
) -> bool {
    existing
        .iter()
        .all(|(name, contents)| expected.get(name) == Some(contents))
}

fn remove_matching_asset_set(directory: &Path, expected: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if is_missing_error(&error) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    for name in expected.keys() {
        if names.contains(name) {
            std::fs::remove_file(directory.join(name))?;
        }
    }
    let parent = directory.parent().map(Path::to_path_buf);
    if std::fs::read_dir(directory)
        .map(|mut it| it.next().is_none())
        .unwrap_or(false)
    {
        let _ = std::fs::remove_dir(directory);
    }
    if let Some(parent) = parent {
        if std::fs::read_dir(&parent)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false)
        {
            let _ = std::fs::remove_dir(&parent);
        }
    }
    Ok(())
}

fn preflight_asset_removal(directory: &Path, expected: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if is_missing_error(&error) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    for name in expected.keys() {
        if !names.contains(name) {
            continue;
        }
        let expected_content = expected.get(name);
        let file_path = directory.join(name);
        let info = std::fs::symlink_metadata(&file_path)?;
        if !info.is_file()
            || expected_content.is_none()
            || std::fs::read(&file_path)? != *expected_content.unwrap()
        {
            return Err(NixError::new(format!(
                "Refusing to remove modified security hook file {name}."
            )));
        }
    }
    Ok(())
}

fn ensure_safe_directory_absolute(directory: &Path, create_missing: bool) -> Result<()> {
    let absolute = absolute_path(directory);
    let components: Vec<Component<'_>> = absolute.components().collect();
    let mut current = PathBuf::new();
    let mut index = 0;
    // Build the root (prefix + root dir) and verify it is a real directory.
    while index < components.len() {
        match components[index] {
            Component::Prefix(_) | Component::RootDir => {
                current.push(components[index].as_os_str());
                index += 1;
            }
            _ => break,
        }
    }
    if current.as_os_str().is_empty() {
        current.push(Path::new("."));
    }
    assert_real_directory(&current, directory)?;
    for component in components.into_iter().skip(index) {
        let Component::Normal(segment) = component else {
            continue;
        };
        current.push(segment);
        match std::fs::symlink_metadata(&current) {
            Ok(info) => {
                if !info.is_dir() || info.file_type().is_symlink() {
                    return Err(NixError::new(format!(
                        "Refusing a non-directory or symlink in global security hook target: {}",
                        directory.display()
                    )));
                }
            }
            Err(error) if is_missing_error(&error) => {
                if !create_missing {
                    return Ok(());
                }
                match std::fs::create_dir(&current) {
                    Ok(()) => {}
                    Err(mkdir_error) if mkdir_error.kind() == std::io::ErrorKind::AlreadyExists => {
                    }
                    Err(mkdir_error) => return Err(mkdir_error.into()),
                }
                assert_real_directory(&current, directory)?;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn assert_real_directory(current: &Path, target: &Path) -> Result<()> {
    let info = std::fs::symlink_metadata(current)?;
    if !info.is_dir() || info.file_type().is_symlink() {
        return Err(NixError::new(format!(
            "Refusing a non-directory or symlink in global security hook target: {}",
            target.display()
        )));
    }
    Ok(())
}

fn directory_has_files(directory: &Path, names: &[&str]) -> Result<bool> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if is_missing_error(&error) => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let present: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    Ok(names
        .iter()
        .all(|name| present.iter().any(|item| item == name)))
}

fn write_json_atomically(file_path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = file_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    std::fs::write(file_path, text)?;
    Ok(())
}

pub fn hook_shell_for_tool(tool: &str) -> Option<SecurityShell> {
    match tool {
        "Bash" => Some(SecurityShell::WindowsAuto),
        "PowerShell" => Some(SecurityShell::PowerShell),
        "Cmd" => Some(SecurityShell::Cmd),
        _ => None,
    }
}

pub fn security_agent_hook_command(env: &Environment, _agent: Agent) -> String {
    env.codex_home()
        .join("hooks")
        .join("nix-ai-security")
        .join("codex-hook-runtime.js")
        .to_string_lossy()
        .to_string()
}
