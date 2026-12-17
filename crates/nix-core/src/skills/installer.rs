use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assets::read_embedded_skill_dir;
use crate::error::{NixError, Result};
use crate::paths::{
    absolute_path, assert_safe_relative_path, is_missing_error, iso_now, read_optional_string,
    resolve_within, sha256_hex, write_json_pretty, Agent, Environment,
};
use crate::skills::catalog::skill_catalog;
use crate::skills::contracts::{SkillCatalogEntry, SkillDependency, SkillFileMap, SkillSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillPlanAction {
    Install,
    Update,
    AlreadyCurrent,
    Conflict,
    Incompatible,
}

impl SkillPlanAction {
    pub fn as_str(self) -> &'static str {
        match self {
            SkillPlanAction::Install => "install",
            SkillPlanAction::Update => "update",
            SkillPlanAction::AlreadyCurrent => "already-current",
            SkillPlanAction::Conflict => "conflict",
            SkillPlanAction::Incompatible => "incompatible",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDependencyStatus {
    pub description: String,
    pub required: bool,
    pub satisfied: bool,
}

#[derive(Debug, Clone)]
pub struct SkillPlan {
    pub id: String,
    pub agent: Agent,
    pub action: SkillPlanAction,
    pub target_path: String,
    pub repo: String,
    pub git_ref: String,
    pub version: String,
    pub license: String,
    pub dependencies: Vec<SkillDependencyStatus>,
    pub missing: Vec<String>,
    pub network: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillInstallState {
    Absent,
    Current,
    UpdateAvailable,
    Modified,
    Conflict,
    Incompatible,
    Invalid,
}

impl SkillInstallState {
    pub fn as_str(self) -> &'static str {
        match self {
            SkillInstallState::Absent => "absent",
            SkillInstallState::Current => "current",
            SkillInstallState::UpdateAvailable => "update-available",
            SkillInstallState::Modified => "modified",
            SkillInstallState::Conflict => "conflict",
            SkillInstallState::Incompatible => "incompatible",
            SkillInstallState::Invalid => "invalid",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SkillStatusEntry {
    pub id: String,
    pub agent: Agent,
    pub state: SkillInstallState,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SkillInstallerOptions {
    pub catalog: Option<Vec<SkillCatalogEntry>>,
    /// Local directory override used by `--source=<dir>` and tests instead of
    /// fetching the pinned Git ref or reading a bundled skill.
    pub source_override: Option<PathBuf>,
    /// Override for the package root containing `skills/`. Defaults to the
    /// skills embedded at compile time.
    pub package_root: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FileDigest {
    path: String,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManagedSkillRecord {
    id: String,
    agent: Agent,
    version: String,
    #[serde(rename = "ref")]
    git_ref: String,
    installed_at: String,
    files: Vec<FileDigest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManagedSkillState {
    schema_version: u32,
    entries: BTreeMap<String, ManagedSkillRecord>,
}

impl Default for ManagedSkillState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            entries: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct TargetSnapshot {
    files: BTreeMap<String, Vec<u8>>,
    directories: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SkillAdoptionPlan {
    pub id: String,
    pub agent: Agent,
    pub target_path: String,
    pub additions: Vec<String>,
    pub differences: Vec<String>,
    pub unexpected: Vec<String>,
    pub action: SkillAdoptionAction,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillAdoptionAction {
    Adopt,
    AlreadyManaged,
    NothingToAdopt,
    Conflict,
    Incompatible,
}

impl SkillAdoptionAction {
    pub fn as_str(self) -> &'static str {
        match self {
            SkillAdoptionAction::Adopt => "adopt",
            SkillAdoptionAction::AlreadyManaged => "already-managed",
            SkillAdoptionAction::NothingToAdopt => "nothing-to-adopt",
            SkillAdoptionAction::Conflict => "conflict",
            SkillAdoptionAction::Incompatible => "incompatible",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SkillInstallResult {
    pub action: &'static str,
    pub target_path: String,
    pub file_count: usize,
}

#[derive(Debug, Clone)]
pub struct SkillAdoptionResult {
    pub action: &'static str,
    pub target_path: String,
    pub added_files: Vec<String>,
}

fn catalog_or_default(options: &SkillInstallerOptions) -> Vec<SkillCatalogEntry> {
    options.catalog.clone().unwrap_or_else(skill_catalog)
}

fn require_entry(options: &SkillInstallerOptions, id: &str) -> Result<SkillCatalogEntry> {
    let catalog = catalog_or_default(options);
    let entry = catalog
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| NixError::new(format!("Unknown skill: {id}.")))?;
    assert_safe_relative_path(&entry.id, "skill id")?;
    Ok(entry)
}

pub fn managed_skill_key(agent: Agent, id: &str) -> String {
    format!("{agent}:{id}")
}

pub fn managed_skill_state_path(env: &Environment) -> PathBuf {
    env.managed_skills_path()
}

pub fn global_skill_target_path(env: &Environment, agent: Agent, id: &str) -> PathBuf {
    env.global_skill_target_path(agent, id)
}

fn target_path_for(env: &Environment, entry: &SkillCatalogEntry, agent: Agent) -> PathBuf {
    global_skill_target_path(env, agent, &entry.id)
}

pub fn preview_skill(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &SkillInstallerOptions,
) -> Result<SkillPlan> {
    let entry = require_entry(options, id)?;
    let target_path = target_path_for(env, &entry, agent);
    let dependencies = dependency_statuses(env, root, &entry.dependencies)?;
    let missing: Vec<String> = dependencies
        .iter()
        .filter(|item| item.required && !item.satisfied)
        .map(|item| item.description.clone())
        .collect();
    let base = |action: SkillPlanAction, reason: Option<String>| SkillPlan {
        id: id.to_string(),
        agent,
        action,
        target_path: target_path.to_string_lossy().to_string(),
        repo: entry.repo_label(),
        git_ref: entry.source_identity(),
        version: entry.version.clone(),
        license: entry.license.clone(),
        dependencies: dependencies.clone(),
        missing: missing.clone(),
        network: matches!(entry.source, SkillSource::Git { .. }),
        reason,
    };

    if !entry.compatible_agents.contains(&agent) {
        return Ok(base(
            SkillPlanAction::Incompatible,
            Some(format!("{} is not compatible with {agent}.", entry.name)),
        ));
    }

    let snapshot = match read_target_snapshot(&target_path) {
        Ok(snapshot) => snapshot,
        Err(error) => return Ok(base(SkillPlanAction::Conflict, Some(error.to_string()))),
    };
    let state = read_managed_state(env)?;
    let record = state.entries.get(&managed_skill_key(agent, id));
    match (snapshot, record) {
        (None, Some(_)) => Ok(base(
            SkillPlanAction::Update,
            Some("The ownership record exists but the installed files are missing.".to_string()),
        )),
        (None, None) => Ok(base(SkillPlanAction::Install, None)),
        (Some(_), None) => Ok(base(
            SkillPlanAction::Conflict,
            Some("An existing skill directory with this id is not managed by Nix.".to_string()),
        )),
        (Some(snapshot), Some(record)) => {
            if !matches_record(&snapshot, record) {
                return Ok(base(
                    SkillPlanAction::Conflict,
                    Some(
                        "The Nix-managed skill was modified outside Nix; run skill:update to restore it."
                            .to_string(),
                    ),
                ));
            }
            if record.version != entry.version || record.git_ref != entry.source_identity() {
                Ok(base(SkillPlanAction::Update, None))
            } else {
                Ok(base(SkillPlanAction::AlreadyCurrent, None))
            }
        }
    }
}

pub fn install_skill(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &SkillInstallerOptions,
) -> Result<SkillInstallResult> {
    let plan = preview_skill(env, root, id, agent, options)?;
    if matches!(
        plan.action,
        SkillPlanAction::Incompatible | SkillPlanAction::Conflict
    ) {
        return Err(NixError::new(
            plan.reason
                .unwrap_or_else(|| format!("Cannot install skill {id}.")),
        ));
    }
    if !plan.missing.is_empty() {
        return Err(NixError::new(format!(
            "Missing dependency: {}.",
            plan.missing.join("; ")
        )));
    }
    if plan.action == SkillPlanAction::AlreadyCurrent {
        return Ok(SkillInstallResult {
            action: "already-current",
            target_path: plan.target_path,
            file_count: 0,
        });
    }

    let entry = require_entry(options, id)?;
    let target_path = target_path_for(env, &entry, agent);
    let fetched = validate_files(fetch_for(env, options, &entry)?)?;
    let previous = if plan.action == SkillPlanAction::Update {
        read_target_snapshot(&target_path)?
    } else {
        None
    };
    if let Some(previous) = &previous {
        remove_snapshot(&target_path, previous)?;
    }
    if let Err(error) = write_skill_tree(&target_path, &fetched) {
        if let Some(previous) = &previous {
            let _ = write_skill_tree(&target_path, &previous.files);
        }
        return Err(error);
    }
    record_install(env, &entry, agent, &fetched)?;
    Ok(SkillInstallResult {
        action: if plan.action == SkillPlanAction::Update {
            "updated"
        } else {
            "installed"
        },
        target_path: target_path.to_string_lossy().to_string(),
        file_count: fetched.len(),
    })
}

pub fn preview_skill_adoption(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &SkillInstallerOptions,
) -> Result<SkillAdoptionPlan> {
    let entry = require_entry(options, id)?;
    let target_path = target_path_for(env, &entry, agent);
    let empty = || SkillAdoptionPlan {
        id: id.to_string(),
        agent,
        target_path: target_path.to_string_lossy().to_string(),
        additions: Vec::new(),
        differences: Vec::new(),
        unexpected: Vec::new(),
        action: SkillAdoptionAction::Adopt,
        reason: None,
    };
    if !entry.compatible_agents.contains(&agent) {
        let mut plan = empty();
        plan.action = SkillAdoptionAction::Incompatible;
        plan.reason = Some(format!("{} is not compatible with {agent}.", entry.name));
        return Ok(plan);
    }
    let snapshot = match read_target_snapshot(&target_path) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let mut plan = empty();
            plan.action = SkillAdoptionAction::Conflict;
            plan.reason = Some(error.to_string());
            return Ok(plan);
        }
    };
    let Some(snapshot) = snapshot else {
        let mut plan = empty();
        plan.action = SkillAdoptionAction::NothingToAdopt;
        plan.reason =
            Some("Nothing exists at the target path; install the skill instead.".to_string());
        return Ok(plan);
    };
    let state = read_managed_state(env)?;
    if state.entries.contains_key(&managed_skill_key(agent, id)) {
        let mut plan = empty();
        plan.action = SkillAdoptionAction::AlreadyManaged;
        plan.reason = Some("This skill is already managed by Nix.".to_string());
        return Ok(plan);
    }
    let fetched = validate_files(fetch_for(env, options, &entry)?)?;
    let mut additions = Vec::new();
    let mut differences = Vec::new();
    for (relative, content) in &fetched {
        match snapshot.files.get(relative) {
            None => additions.push(relative.clone()),
            Some(existing) if existing != content => differences.push(relative.clone()),
            Some(_) => {}
        }
    }
    let unexpected: Vec<String> = snapshot
        .files
        .keys()
        .filter(|relative| !fetched.contains_key(*relative))
        .cloned()
        .collect();
    additions.sort();
    differences.sort();
    let mut unexpected = unexpected;
    unexpected.sort();
    let mut plan = SkillAdoptionPlan {
        id: id.to_string(),
        agent,
        target_path: target_path.to_string_lossy().to_string(),
        additions,
        differences,
        unexpected,
        action: SkillAdoptionAction::Adopt,
        reason: None,
    };
    if !plan.differences.is_empty() {
        plan.action = SkillAdoptionAction::Conflict;
        plan.reason = Some(format!(
            "The existing files differ from what Nix would install: {}.",
            plan.differences.join(", ")
        ));
        return Ok(plan);
    }
    if !plan.unexpected.is_empty() {
        plan.action = SkillAdoptionAction::Conflict;
        plan.reason = Some(format!(
            "The existing directory holds files Nix would not install: {}.",
            plan.unexpected.join(", ")
        ));
        return Ok(plan);
    }
    let _ = root;
    Ok(plan)
}

pub fn adopt_skill(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &SkillInstallerOptions,
) -> Result<SkillAdoptionResult> {
    let plan = preview_skill_adoption(env, root, id, agent, options)?;
    if matches!(
        plan.action,
        SkillAdoptionAction::Conflict | SkillAdoptionAction::Incompatible
    ) {
        return Err(NixError::new(
            plan.reason
                .unwrap_or_else(|| format!("Cannot adopt skill {id}.")),
        ));
    }
    if plan.action != SkillAdoptionAction::Adopt {
        return Err(NixError::new(
            plan.reason
                .unwrap_or_else(|| format!("Nothing to adopt for {id}.")),
        ));
    }
    let entry = require_entry(options, id)?;
    let fetched = validate_files(fetch_for(env, options, &entry)?)?;
    for relative in &plan.additions {
        let content = fetched.get(relative).ok_or_else(|| {
            NixError::new(format!(
                "Adoption lost file {relative} between preview and apply."
            ))
        })?;
        let target = resolve_within(Path::new(&plan.target_path), relative)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(target, content)?;
    }
    record_install(env, &entry, agent, &fetched)?;
    Ok(SkillAdoptionResult {
        action: "adopted",
        target_path: plan.target_path,
        added_files: plan.additions,
    })
}

pub fn update_skill(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &SkillInstallerOptions,
) -> Result<SkillInstallResult> {
    let _ = root;
    let entry = require_entry(options, id)?;
    let target_path = target_path_for(env, &entry, agent);
    let state = read_managed_state(env)?;
    let record = state
        .entries
        .get(&managed_skill_key(agent, id))
        .ok_or_else(|| NixError::new(format!("Skill {id} is not managed by Nix for {agent}.")))?;
    let _ = record;
    let previous = read_target_snapshot(&target_path)?;
    let fetched = validate_files(fetch_for(env, options, &entry)?)?;
    if let Some(previous) = &previous {
        remove_snapshot(&target_path, previous)?;
    }
    if let Err(error) = write_skill_tree(&target_path, &fetched) {
        if let Some(previous) = &previous {
            let _ = write_skill_tree(&target_path, &previous.files);
        }
        return Err(error);
    }
    record_install(env, &entry, agent, &fetched)?;
    Ok(SkillInstallResult {
        action: "updated",
        target_path: target_path.to_string_lossy().to_string(),
        file_count: fetched.len(),
    })
}

pub fn remove_skill(
    env: &Environment,
    root: &Path,
    id: &str,
    agent: Agent,
    options: &SkillInstallerOptions,
) -> Result<SkillInstallResult> {
    let _ = root;
    let entry = require_entry(options, id)?;
    let target_path = target_path_for(env, &entry, agent);
    let state = read_managed_state(env)?;
    let key = managed_skill_key(agent, id);
    let record = state
        .entries
        .get(&key)
        .ok_or_else(|| NixError::new(format!("Skill {id} is not managed by Nix for {agent}.")))?;
    let snapshot = read_target_snapshot(&target_path)?;
    if let Some(snapshot) = &snapshot {
        if !matches_record(snapshot, record) {
            return Err(NixError::new(format!(
                "The Nix-managed skill {id} was modified outside Nix; refusing to remove it."
            )));
        }
        remove_snapshot(&target_path, snapshot)?;
    }
    let mut state = state;
    state.entries.remove(&key);
    write_managed_state(env, &state)?;
    Ok(SkillInstallResult {
        action: "removed",
        target_path: target_path.to_string_lossy().to_string(),
        file_count: 0,
    })
}

pub fn get_skill_status(
    env: &Environment,
    _root: &Path,
    options: &SkillInstallerOptions,
) -> Result<Vec<SkillStatusEntry>> {
    let catalog = catalog_or_default(options);
    let mut state: Option<ManagedSkillState> = None;
    let mut state_error: Option<String> = None;
    match read_managed_state(env) {
        Ok(loaded) => state = Some(loaded),
        Err(error) => state_error = Some(error.to_string()),
    }
    let mut result = Vec::new();
    for entry in &catalog {
        for agent in Agent::ALL {
            if !entry.compatible_agents.contains(&agent) {
                result.push(SkillStatusEntry {
                    id: entry.id.clone(),
                    agent,
                    state: SkillInstallState::Incompatible,
                    detail: Some(format!(
                        "{} requires {}.",
                        entry.name,
                        entry
                            .compatible_agents
                            .iter()
                            .map(|item| item.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                });
                continue;
            }
            if let Some(error) = &state_error {
                result.push(SkillStatusEntry {
                    id: entry.id.clone(),
                    agent,
                    state: SkillInstallState::Invalid,
                    detail: Some(error.clone()),
                });
                continue;
            }
            let snapshot = match read_target_snapshot(&target_path_for(env, entry, agent)) {
                Ok(snapshot) => snapshot,
                Err(error) => {
                    result.push(SkillStatusEntry {
                        id: entry.id.clone(),
                        agent,
                        state: SkillInstallState::Invalid,
                        detail: Some(error.to_string()),
                    });
                    continue;
                }
            };
            let record = state
                .as_ref()
                .and_then(|state| state.entries.get(&managed_skill_key(agent, &entry.id)));
            let Some(snapshot) = snapshot else {
                result.push(if record.is_some() {
                    SkillStatusEntry {
                        id: entry.id.clone(),
                        agent,
                        state: SkillInstallState::Modified,
                        detail: Some(
                            "Ownership record exists but installed files are missing.".to_string(),
                        ),
                    }
                } else {
                    SkillStatusEntry {
                        id: entry.id.clone(),
                        agent,
                        state: SkillInstallState::Absent,
                        detail: None,
                    }
                });
                continue;
            };
            let Some(record) = record else {
                result.push(SkillStatusEntry {
                    id: entry.id.clone(),
                    agent,
                    state: SkillInstallState::Conflict,
                    detail: Some("Existing skill directory is not managed by Nix.".to_string()),
                });
                continue;
            };
            if !matches_record(&snapshot, record) {
                result.push(SkillStatusEntry {
                    id: entry.id.clone(),
                    agent,
                    state: SkillInstallState::Modified,
                    detail: Some("Managed files differ from the ownership record.".to_string()),
                });
                continue;
            }
            result.push(SkillStatusEntry {
                id: entry.id.clone(),
                agent,
                state: if record.version == entry.version
                    && record.git_ref == entry.source_identity()
                {
                    SkillInstallState::Current
                } else {
                    SkillInstallState::UpdateAvailable
                },
                detail: None,
            });
        }
    }
    Ok(result)
}

pub fn local_skill_files(source_directory: &Path) -> Result<SkillFileMap> {
    let directory = absolute_path(source_directory);
    let mut files = read_skill_directory(&directory)?;
    attach_repository_files(&mut files, &directory, "LICENSE", None)?;
    Ok(files)
}

fn fetch_for(
    _env: &Environment,
    options: &SkillInstallerOptions,
    entry: &SkillCatalogEntry,
) -> Result<SkillFileMap> {
    if let Some(source) = &options.source_override {
        return local_skill_files(source);
    }
    match &entry.source {
        SkillSource::Bundled { path } => {
            if let Some(package_root) = &options.package_root {
                return read_skill_directory(&package_root.join(path));
            }
            let relative = path.strip_prefix("skills/").unwrap_or(path);
            read_embedded_skill_dir(relative)
        }
        SkillSource::Git { .. } => fetch_pinned_skill(entry),
    }
}

fn fetch_pinned_skill(entry: &SkillCatalogEntry) -> Result<SkillFileMap> {
    let SkillSource::Git {
        repo,
        git_ref,
        path,
        license_path,
        notice_path,
    } = &entry.source
    else {
        return Err(NixError::new(format!(
            "Skill {} does not use a Git source.",
            entry.id
        )));
    };
    let directory = tempfile::Builder::new()
        .prefix("nix-skill-fetch-")
        .tempdir()
        .map_err(|error| NixError::new(error.to_string()))?;
    let dir = directory.path();
    run_git(dir, &["init", "-q"])?;
    run_git(dir, &["remote", "add", "origin", repo])?;
    run_git(dir, &["fetch", "--depth", "1", "origin", git_ref])?;
    run_git(dir, &["checkout", "-q", "FETCH_HEAD"])?;
    let source = dir.join(path);
    let mut files = read_skill_directory(&source)?;
    attach_repository_files(&mut files, dir, license_path, notice_path.as_deref())?;
    let _ = directory.close();
    Ok(files)
}

fn run_git(cwd: &Path, args: &[&str]) -> Result<()> {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| NixError::new(error.to_string()))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(NixError::new(format!(
            "git {} failed ({}): {}",
            args.first().copied().unwrap_or(""),
            output
                .status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            if stderr.is_empty() {
                "no stderr"
            } else {
                stderr.as_str()
            }
        )))
    }
}

fn attach_repository_files(
    files: &mut BTreeMap<String, Vec<u8>>,
    repository_root: &Path,
    license_path: &str,
    notice_path: Option<&str>,
) -> Result<()> {
    let license = repository_root.join(license_path);
    if license.is_file() {
        files.insert("LICENSE".to_string(), std::fs::read(license)?);
    }
    if let Some(notice_path) = notice_path {
        let notice = repository_root.join(notice_path);
        if notice.is_file() {
            files.insert("NOTICE".to_string(), std::fs::read(notice)?);
        }
    }
    let _ = read_optional_string;
    Ok(())
}

fn read_skill_directory(directory: &Path) -> Result<SkillFileMap> {
    let metadata = std::fs::symlink_metadata(directory)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(NixError::new(format!(
            "Skill source is not a real directory: {}",
            directory.display()
        )));
    }
    let mut files = BTreeMap::new();
    walk_skill_source(directory, "", &mut files)?;
    if !files.contains_key("SKILL.md") {
        return Err(NixError::new(format!(
            "Skill source is missing SKILL.md: {}",
            directory.display()
        )));
    }
    Ok(files)
}

fn walk_skill_source(
    root: &Path,
    relative: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".git" {
            continue;
        }
        let relative_path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        let full_path = root.join(&name);
        let metadata = std::fs::symlink_metadata(&full_path)?;
        if metadata.file_type().is_symlink() {
            return Err(NixError::new(format!(
                "Refusing to follow skill source symlink: {relative_path}"
            )));
        }
        if metadata.is_dir() {
            walk_skill_source(&full_path, &relative_path, files)?;
        } else if metadata.is_file() {
            assert_safe_relative_path(&relative_path, "skill file path")?;
            files.insert(relative_path, std::fs::read(&full_path)?);
        } else {
            return Err(NixError::new(format!(
                "Unsupported skill source entry: {relative_path}"
            )));
        }
    }
    Ok(())
}

fn validate_files(files: SkillFileMap) -> Result<SkillFileMap> {
    let mut validated = BTreeMap::new();
    for (relative, content) in files {
        assert_safe_relative_path(&relative, "skill file path")?;
        if validated.contains_key(&relative) {
            return Err(NixError::new(format!("Duplicate skill file: {relative}")));
        }
        validated.insert(relative, content);
    }
    if !validated.contains_key("SKILL.md") {
        return Err(NixError::new("A skill must contain SKILL.md."));
    }
    Ok(validated)
}

fn write_skill_tree(target_path: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let target = absolute_path(target_path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::create_dir(&target) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(NixError::new(
                "Skill destination already exists; refusing to overwrite it.",
            ))
        }
        Err(error) => return Err(error.into()),
    }
    let result = (|| -> Result<()> {
        for (relative, content) in files {
            let file_path = resolve_within(&target, relative)?;
            if let Some(parent) = file_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&file_path)?;
            std::io::Write::write_all(&mut file, content)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&target);
        return Err(error);
    }
    Ok(())
}

fn read_target_snapshot(target_path: &Path) -> Result<Option<TargetSnapshot>> {
    let target = absolute_path(target_path);
    let metadata = match std::fs::symlink_metadata(&target) {
        Ok(metadata) => metadata,
        Err(error) if is_missing_error(&error) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(NixError::new(format!(
            "Skill destination is not a real directory: {}",
            target_path.display()
        )));
    }
    let mut files = BTreeMap::new();
    let mut directories = Vec::new();
    walk_target(&target, "", &mut files, &mut directories)?;
    Ok(Some(TargetSnapshot { files, directories }))
}

fn walk_target(
    root: &Path,
    relative: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
    directories: &mut Vec<String>,
) -> Result<()> {
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let relative_path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        let full_path = root.join(&name);
        let metadata = std::fs::symlink_metadata(&full_path)?;
        if metadata.file_type().is_symlink() {
            return Err(NixError::new(format!(
                "Refusing to follow installed skill symlink: {relative_path}"
            )));
        }
        if metadata.is_dir() {
            directories.push(relative_path.clone());
            walk_target(&full_path, &relative_path, files, directories)?;
        } else if metadata.is_file() {
            files.insert(relative_path, std::fs::read(&full_path)?);
        } else {
            return Err(NixError::new(format!(
                "Unsupported installed skill entry: {relative_path}"
            )));
        }
    }
    Ok(())
}

fn remove_snapshot(target_path: &Path, snapshot: &TargetSnapshot) -> Result<()> {
    let target = absolute_path(target_path);
    for relative in snapshot.files.keys() {
        std::fs::remove_file(resolve_within(&target, relative)?)?;
    }
    let mut directories = snapshot.directories.clone();
    directories.sort_by_key(|path| std::cmp::Reverse(path.split('/').count()));
    for directory in directories {
        std::fs::remove_dir(resolve_within(&target, &directory)?)?;
    }
    std::fs::remove_dir(&target)?;
    Ok(())
}

fn record_install(
    env: &Environment,
    entry: &SkillCatalogEntry,
    agent: Agent,
    files: &SkillFileMap,
) -> Result<()> {
    let mut state = read_managed_state(env)?;
    let mut digests: Vec<FileDigest> = files
        .iter()
        .map(|(relative, content)| FileDigest {
            path: relative.clone(),
            sha256: sha256_hex(content),
        })
        .collect();
    digests.sort_by(|left, right| left.path.cmp(&right.path));
    let record = ManagedSkillRecord {
        id: entry.id.clone(),
        agent,
        version: entry.version.clone(),
        git_ref: entry.source_identity(),
        installed_at: iso_now(),
        files: digests,
    };
    state
        .entries
        .insert(managed_skill_key(agent, &entry.id), record);
    write_managed_state(env, &state)
}

fn matches_record(snapshot: &TargetSnapshot, record: &ManagedSkillRecord) -> bool {
    let mut expected = record.files.clone();
    expected.sort_by(|left, right| left.path.cmp(&right.path));
    let actual: Vec<(&String, &Vec<u8>)> = snapshot.files.iter().collect();
    if expected.len() != actual.len() {
        return false;
    }
    expected
        .iter()
        .zip(actual.iter())
        .all(|(file, (path, content))| file.path == **path && file.sha256 == sha256_hex(content))
}

fn read_managed_state(env: &Environment) -> Result<ManagedSkillState> {
    let file = managed_skill_state_path(env);
    let Some(raw) = read_optional_string(&file)? else {
        return Ok(ManagedSkillState::default());
    };
    let value: Value = serde_json::from_str(&raw).map_err(|_| {
        NixError::new(format!(
            "Invalid managed skill state JSON at {}",
            file.display()
        ))
    })?;
    validate_managed_state(&value)
}

fn write_managed_state(env: &Environment, state: &ManagedSkillState) -> Result<()> {
    let value = serde_json::to_value(state)?;
    let validated = validate_managed_state(&value)?;
    write_json_pretty(&managed_skill_state_path(env), &validated)
}

fn validate_managed_state(value: &Value) -> Result<ManagedSkillState> {
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Managed skill state is invalid."))?;
    if object.get("schemaVersion").and_then(Value::as_u64) != Some(1) {
        return Err(NixError::new("Managed skill state is invalid."));
    }
    let entries_obj = object
        .get("entries")
        .and_then(Value::as_object)
        .ok_or_else(|| NixError::new("Managed skill state is invalid."))?;
    let mut entries = BTreeMap::new();
    let sha_pattern = regex::Regex::new(r"^[a-f0-9]{64}$").expect("valid sha regex");
    for (key, raw) in entries_obj {
        let record = raw
            .as_object()
            .ok_or_else(|| NixError::new(format!("Invalid managed skill record: {key}")))?;
        let id = record
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| NixError::new(format!("Invalid managed skill record: {key}")))?;
        let agent = record
            .get("agent")
            .and_then(Value::as_str)
            .and_then(Agent::parse)
            .ok_or_else(|| NixError::new(format!("Invalid managed skill record: {key}")))?;
        let version = record
            .get("version")
            .and_then(Value::as_str)
            .ok_or_else(|| NixError::new(format!("Invalid managed skill metadata: {key}")))?;
        let git_ref = record
            .get("ref")
            .and_then(Value::as_str)
            .ok_or_else(|| NixError::new(format!("Invalid managed skill metadata: {key}")))?;
        let installed_at = record
            .get("installedAt")
            .and_then(Value::as_str)
            .ok_or_else(|| NixError::new(format!("Invalid managed skill metadata: {key}")))?;
        let files_raw = record
            .get("files")
            .and_then(Value::as_array)
            .ok_or_else(|| NixError::new(format!("Invalid managed skill metadata: {key}")))?;
        let mut files = Vec::new();
        for file in files_raw {
            let file_obj = file.as_object().ok_or_else(|| {
                NixError::new(format!("Invalid managed skill file record: {key}"))
            })?;
            let path = file_obj
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NixError::new(format!("Invalid managed skill file record: {key}"))
                })?;
            let sha256 = file_obj
                .get("sha256")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    NixError::new(format!("Invalid managed skill file record: {key}"))
                })?;
            if !sha_pattern.is_match(sha256) {
                return Err(NixError::new(format!(
                    "Invalid managed skill file record: {key}"
                )));
            }
            assert_safe_relative_path(path, "recorded skill file path")?;
            files.push(FileDigest {
                path: path.to_string(),
                sha256: sha256.to_string(),
            });
        }
        entries.insert(
            key.clone(),
            ManagedSkillRecord {
                id: id.to_string(),
                agent,
                version: version.to_string(),
                git_ref: git_ref.to_string(),
                installed_at: installed_at.to_string(),
                files,
            },
        );
    }
    Ok(ManagedSkillState {
        schema_version: 1,
        entries,
    })
}

fn dependency_statuses(
    env: &Environment,
    root: &Path,
    dependencies: &[SkillDependency],
) -> Result<Vec<SkillDependencyStatus>> {
    let mut result = Vec::new();
    for dependency in dependencies {
        result.push(SkillDependencyStatus {
            description: dependency.description().to_string(),
            required: dependency.required(),
            satisfied: dependency_satisfied(env, root, dependency)?,
        });
    }
    Ok(result)
}

fn dependency_satisfied(
    env: &Environment,
    root: &Path,
    dependency: &SkillDependency,
) -> Result<bool> {
    match dependency {
        SkillDependency::Network { .. } => Ok(true),
        SkillDependency::File { path, .. } => Ok(root.join(path).exists()),
        SkillDependency::Command { name, .. } => Ok(env.find_executable(name).is_some()),
        SkillDependency::Runtime { name, .. } => {
            if name == "chrome" {
                Ok(env.find_executables_for_chrome().is_some())
            } else {
                Ok(env.find_executable(name).is_some())
            }
        }
    }
}
