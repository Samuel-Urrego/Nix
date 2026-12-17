use crate::error::Result;

/// CLI metadata. The Rust port ships as a single native binary, so the runtime
/// and package manager lines describe that distribution honestly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMetadata {
    pub name: &'static str,
    pub package_name: &'static str,
    pub version: &'static str,
    pub runtime: &'static str,
    pub package_manager: &'static str,
}

pub const PROJECT_METADATA: ProjectMetadata = ProjectMetadata {
    name: "Nix",
    package_name: "nix-ai-stack",
    version: env!("CARGO_PKG_VERSION"),
    runtime: "Rust (single native binary)",
    package_manager: "cargo / GitHub Releases",
};

pub fn project_metadata() -> &'static ProjectMetadata {
    &PROJECT_METADATA
}

/// Reads `--name=value` options from the positional argument list. Only the
/// first `=` splits key and value, and empty values count as absent, matching
/// the original CLI contract.
pub fn read_option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let normalized_name = format!("--{name}");
    for arg in args {
        if let Some((key, value)) = arg.split_once('=') {
            if key == normalized_name && !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

pub fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg == flag)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpgradePlan {
    /// Exact command line printed to the user before it runs.
    pub command_line: String,
    /// Human-readable description of the target.
    pub target: String,
}

/// Builds the update plan for this distribution.
///
/// Automatic self-update needs an installation channel. A deployment can set
/// `NIX_AI_UPGRADE_COMMAND` to its updater command (for example a package
/// manager invocation); without one the CLI reports the manual path instead of
/// guessing a package registry that does not publish this binary.
pub fn create_upgrade_plan(env_command: Option<String>) -> UpgradePlan {
    match env_command
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        Some(command) => UpgradePlan {
            command_line: command.clone(),
            target: command,
        },
        None => UpgradePlan {
            command_line: "no automatic updater configured (set NIX_AI_UPGRADE_COMMAND)"
                .to_string(),
            target: "latest release".to_string(),
        },
    }
}

/// Reads the latest published version if a release channel is configured.
/// Returns `None` when unavailable so callers never invent a target version.
pub fn resolve_latest_version(env_latest: Option<String>) -> Option<String> {
    env_latest
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[derive(Debug, Clone, Default)]
pub struct UpgradeOutcome {
    pub exit_code: i32,
    pub failure: Option<String>,
}

/// Runs a configured upgrade command. Without a configured command the update
/// is reported as a non-zero, clearly explained outcome rather than pretending
/// a package manager exists.
pub fn run_upgrade(plan: &UpgradePlan, configured: bool) -> UpgradeOutcome {
    if !configured {
        return UpgradeOutcome {
            exit_code: 1,
            failure: Some(
                "This Rust build has no automatic updater configured. Reinstall the latest release from the repository's GitHub Releases page.".to_string(),
            ),
        };
    }
    let mut command = if cfg!(windows) {
        let mut cmd = std::process::Command::new("cmd");
        cmd.arg("/C").arg(&plan.command_line);
        cmd
    } else {
        let mut cmd = std::process::Command::new("sh");
        cmd.arg("-c").arg(&plan.command_line);
        cmd
    };
    match command.status() {
        Ok(status) => UpgradeOutcome {
            exit_code: status.code().unwrap_or(1),
            failure: None,
        },
        Err(error) => UpgradeOutcome {
            exit_code: 1,
            failure: Some(error.to_string()),
        },
    }
}

pub fn run_configured_upgrade(plan: &UpgradePlan, env_command: Option<&str>) -> UpgradeOutcome {
    let configured = env_command
        .map(str::trim)
        .is_some_and(|value| !value.is_empty());
    let _ = plan;
    run_upgrade(
        &create_upgrade_plan(env_command.map(str::to_string)),
        configured,
    )
}

pub fn parse_architecture_selection_args(args: &[String]) -> ArchitectureSelectionInput {
    let project_type = read_option(args, "type").unwrap_or("general").to_string();
    let complexity = match read_option(args, "complexity") {
        Some("low") => Complexity::Low,
        Some("high") => Complexity::High,
        _ => Complexity::Medium,
    };
    let team_size = match read_option(args, "team") {
        Some("solo") => TeamSize::Solo,
        Some("medium") => TeamSize::Medium,
        Some("large") => TeamSize::Large,
        _ => TeamSize::Small,
    };
    ArchitectureSelectionInput {
        project_type,
        complexity,
        team_size,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Complexity {
    Low,
    #[default]
    Medium,
    High,
}

impl Complexity {
    pub fn as_str(self) -> &'static str {
        match self {
            Complexity::Low => "low",
            Complexity::Medium => "medium",
            Complexity::High => "high",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TeamSize {
    Solo,
    #[default]
    Small,
    Medium,
    Large,
}

impl TeamSize {
    pub fn as_str(self) -> &'static str {
        match self {
            TeamSize::Solo => "solo",
            TeamSize::Small => "small",
            TeamSize::Medium => "medium",
            TeamSize::Large => "large",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchitectureSelectionInput {
    pub project_type: String,
    pub complexity: Complexity,
    pub team_size: TeamSize,
}

pub fn require_yes(args: &[String], action: &str) -> Result<()> {
    if has_flag(args, "--yes") {
        Ok(())
    } else {
        Err(crate::error::NixError::new(format!(
            "Action '{action}' changes stored state. Re-run with --yes to confirm."
        )))
    }
}
