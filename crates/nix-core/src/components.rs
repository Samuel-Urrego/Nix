use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assets::embedded_skill_file;
use crate::error::{NixError, Result};
use crate::paths::{
    absolute_path, assert_safe_relative_path, is_missing_error, iso_now, resolve_within,
    sha256_hex, Environment,
};

const OWNER_FILE: &str = ".nix-ai-managed.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentSource {
    pub kind: String,
    pub relative_path: String,
    pub license: String,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentFile {
    pub source_path: String,
    pub target_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: String,
    pub agent_targets: Vec<String>,
    pub install_relative_path: String,
    pub source: ComponentSource,
    pub files: Vec<ComponentFile>,
}

pub fn nix_core_skill() -> ComponentManifest {
    ComponentManifest {
        id: "skill.nix-core".to_string(),
        name: "Nix Core".to_string(),
        version: "1.0.0".to_string(),
        kind: "skill".to_string(),
        agent_targets: vec!["codex".to_string()],
        install_relative_path: ".agents/skills/nix-core".to_string(),
        source: ComponentSource {
            kind: "nix-authored".to_string(),
            relative_path: "skills/nix-core".to_string(),
            license: "Apache-2.0".to_string(),
            dependencies: Vec::new(),
        },
        files: vec![ComponentFile {
            source_path: "skills/nix-core/SKILL.md".to_string(),
            target_path: "SKILL.md".to_string(),
        }],
    }
}

pub fn component_catalog() -> Vec<ComponentManifest> {
    vec![nix_core_skill()]
}

pub fn get_component(id: &str) -> Option<ComponentManifest> {
    component_catalog()
        .into_iter()
        .find(|component| component.id == id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleOperation {
    Install,
    Update,
    Backup,
    Restore,
    Uninstall,
}

impl LifecycleOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            LifecycleOperation::Install => "install",
            LifecycleOperation::Update => "update",
            LifecycleOperation::Backup => "backup",
            LifecycleOperation::Restore => "restore",
            LifecycleOperation::Uninstall => "uninstall",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecyclePlanAction {
    Install,
    Update,
    Backup,
    Restore,
    Uninstall,
    AlreadyCurrent,
    NotInstalled,
    Conflict,
}

impl LifecyclePlanAction {
    pub fn as_str(self) -> &'static str {
        match self {
            LifecyclePlanAction::Install => "install",
            LifecyclePlanAction::Update => "update",
            LifecyclePlanAction::Backup => "backup",
            LifecyclePlanAction::Restore => "restore",
            LifecyclePlanAction::Uninstall => "uninstall",
            LifecyclePlanAction::AlreadyCurrent => "already-current",
            LifecyclePlanAction::NotInstalled => "not-installed",
            LifecyclePlanAction::Conflict => "conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleResultAction {
    Installed,
    Updated,
    BackedUp,
    Restored,
    Uninstalled,
    AlreadyCurrent,
}

impl LifecycleResultAction {
    pub fn as_str(self) -> &'static str {
        match self {
            LifecycleResultAction::Installed => "installed",
            LifecycleResultAction::Updated => "updated",
            LifecycleResultAction::BackedUp => "backed-up",
            LifecycleResultAction::Restored => "restored",
            LifecycleResultAction::Uninstalled => "uninstalled",
            LifecycleResultAction::AlreadyCurrent => "already-current",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LifecyclePlan {
    pub component_id: String,
    pub operation: LifecycleOperation,
    pub action: LifecyclePlanAction,
    pub target_path: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LifecycleResult {
    pub component_id: String,
    pub action: LifecycleResultAction,
    pub target_path: String,
    pub backup_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ComponentBackup {
    pub backup_id: String,
    pub component_id: String,
    pub version: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FileDigest {
    path: String,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OwnerRecord {
    schema_version: u32,
    component_id: String,
    version: String,
    files: Vec<FileDigest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupRecord {
    schema_version: u32,
    backup_id: String,
    component_id: String,
    version: String,
    target_relative_path: String,
    created_at: String,
    files: Vec<FileDigest>,
}

#[derive(Debug, Clone)]
struct Snapshot {
    owner: OwnerRecord,
    files: BTreeMap<String, Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TreeKind {
    File,
    Directory,
}

#[derive(Debug, Clone)]
struct TreeEntry {
    path: String,
    kind: TreeKind,
}

fn lifecycle_error(message: impl Into<String>) -> NixError {
    NixError::new(message.into())
}

pub struct CodexSkillAdapter {
    env: Environment,
    source_root: Option<PathBuf>,
    catalog: Vec<ComponentManifest>,
}

impl CodexSkillAdapter {
    pub fn new(env: Environment, source_root: Option<PathBuf>) -> Self {
        Self {
            env,
            source_root,
            catalog: component_catalog(),
        }
    }

    pub fn with_catalog(
        env: Environment,
        source_root: Option<PathBuf>,
        catalog: Vec<ComponentManifest>,
    ) -> Self {
        Self {
            env,
            source_root,
            catalog,
        }
    }

    pub fn supports(&self, component: &ComponentManifest) -> bool {
        component.kind == "skill"
            && component
                .agent_targets
                .iter()
                .any(|target| target == "codex")
    }

    pub fn target_path(
        &self,
        _project_root: &Path,
        component: &ComponentManifest,
    ) -> Result<String> {
        validate_manifest(component)?;
        let root = &self.env.codex_user_skills_directory();
        Ok(resolve_within(root, &target_relative(component)?)?
            .to_string_lossy()
            .to_string())
    }

    pub fn preview(
        &self,
        _project_root: &Path,
        component_id: &str,
        operation: LifecycleOperation,
        backup_id: Option<&str>,
    ) -> Result<LifecyclePlan> {
        let component = self.require_component(component_id)?;
        let root = inspect_safe_root(&self.env.codex_user_skills_directory())?;
        let target_relative = target_relative(&component)?;
        let target_path = self.target_path(_project_root, &component)?;
        if !self.supports(&component) {
            return Ok(LifecyclePlan {
                component_id: component_id.to_string(),
                operation,
                action: LifecyclePlanAction::Conflict,
                target_path,
                reason: Some("Component is not supported by the Codex adapter".to_string()),
            });
        }
        if operation == LifecycleOperation::Restore {
            let Some(backup_id) = backup_id else {
                return Ok(LifecyclePlan {
                    component_id: component_id.to_string(),
                    operation,
                    action: LifecyclePlanAction::Conflict,
                    target_path,
                    reason: Some("A backup ID is required for restore".to_string()),
                });
            };
            let result = (|| -> Result<()> {
                self.read_backup(&component, backup_id)?;
                assert_safe_path(&root, &target_relative)?;
                if lstat_or_missing(&resolve_within(&root, &target_relative)?)?.is_some() {
                    return Err(lifecycle_error(
                        "Restore refuses to overwrite an existing destination",
                    ));
                }
                Ok(())
            })();
            return match result {
                Ok(()) => Ok(LifecyclePlan {
                    component_id: component_id.to_string(),
                    operation,
                    action: LifecyclePlanAction::Restore,
                    target_path,
                    reason: None,
                }),
                Err(error) => Ok(LifecyclePlan {
                    component_id: component_id.to_string(),
                    operation,
                    action: LifecyclePlanAction::Conflict,
                    target_path,
                    reason: Some(error.to_string()),
                }),
            };
        }

        let current_result = (|| -> Result<Option<Snapshot>> {
            if lstat_or_missing(&root)?.is_none() {
                return Ok(None);
            }
            assert_safe_path(&root, &target_relative)?;
            let target = resolve_within(&root, &target_relative)?;
            if lstat_or_missing(&target)?.is_none() {
                return Ok(None);
            }
            Ok(Some(self.read_owned_target(&root, &component)?))
        })();
        let current = match current_result {
            Ok(snapshot) => snapshot,
            Err(error) => {
                return Ok(LifecyclePlan {
                    component_id: component_id.to_string(),
                    operation,
                    action: LifecyclePlanAction::Conflict,
                    target_path,
                    reason: Some(error.to_string()),
                });
            }
        };
        let Some(current) = current else {
            return Ok(LifecyclePlan {
                component_id: component_id.to_string(),
                operation,
                action: if operation == LifecycleOperation::Install {
                    LifecyclePlanAction::Install
                } else {
                    LifecyclePlanAction::NotInstalled
                },
                target_path,
                reason: None,
            });
        };
        if operation == LifecycleOperation::Uninstall || operation == LifecycleOperation::Backup {
            return Ok(LifecyclePlan {
                component_id: component_id.to_string(),
                operation,
                action: match operation {
                    LifecycleOperation::Uninstall => LifecyclePlanAction::Uninstall,
                    LifecycleOperation::Backup => LifecyclePlanAction::Backup,
                    _ => unreachable!(),
                },
                target_path,
                reason: None,
            });
        }
        let source = self.read_source_files(&component)?;
        let version_order = compare_versions(&component.version, &current.owner.version);
        let source_digests: Vec<FileDigest> = source
            .iter()
            .map(|file| FileDigest {
                path: file.path.clone(),
                sha256: file.sha256.clone(),
            })
            .collect();
        let content_matches = same_digests(&source_digests, &current.owner.files);
        if version_order == 0 && content_matches {
            return Ok(LifecyclePlan {
                component_id: component_id.to_string(),
                operation,
                action: LifecyclePlanAction::AlreadyCurrent,
                target_path,
                reason: None,
            });
        }
        if version_order <= 0 {
            return Ok(LifecyclePlan {
                component_id: component_id.to_string(),
                operation,
                action: LifecyclePlanAction::Conflict,
                target_path,
                reason: Some(
                    "Installed content differs or is newer; refusing a same-version replacement or downgrade"
                        .to_string(),
                ),
            });
        }
        if operation == LifecycleOperation::Update || operation == LifecycleOperation::Install {
            Ok(LifecyclePlan {
                component_id: component_id.to_string(),
                operation,
                action: LifecyclePlanAction::Update,
                target_path,
                reason: None,
            })
        } else {
            Ok(LifecyclePlan {
                component_id: component_id.to_string(),
                operation,
                action: LifecyclePlanAction::Conflict,
                target_path,
                reason: Some(format!("Unsupported operation: {}", operation.as_str())),
            })
        }
    }

    pub fn install(&self, project_root: &Path, component_id: &str) -> Result<LifecycleResult> {
        let component = self.require_component(component_id)?;
        let plan = self.preview(
            project_root,
            component_id,
            LifecycleOperation::Install,
            None,
        )?;
        if plan.action == LifecyclePlanAction::AlreadyCurrent {
            return Ok(lifecycle_result(
                component_id,
                LifecycleResultAction::AlreadyCurrent,
                plan.target_path,
                None,
            ));
        }
        if plan.action == LifecyclePlanAction::Update {
            return self.update(project_root, component_id);
        }
        self.require_plan(&plan, LifecyclePlanAction::Install)?;
        let root = ensure_safe_root(&self.env.codex_user_skills_directory())?;
        let files = self.read_source_files(&component)?;
        let owner = make_owner(&component, &files, None);
        self.write_target(&root, &component, &owner, &files)?;
        Ok(lifecycle_result(
            component_id,
            LifecycleResultAction::Installed,
            plan.target_path,
            None,
        ))
    }

    pub fn update(&self, project_root: &Path, component_id: &str) -> Result<LifecycleResult> {
        let component = self.require_component(component_id)?;
        let plan = self.preview(project_root, component_id, LifecycleOperation::Update, None)?;
        if plan.action == LifecyclePlanAction::AlreadyCurrent {
            return Ok(lifecycle_result(
                component_id,
                LifecycleResultAction::AlreadyCurrent,
                plan.target_path,
                None,
            ));
        }
        self.require_plan(&plan, LifecyclePlanAction::Update)?;
        let root = ensure_safe_root(&self.env.codex_user_skills_directory())?;
        let previous = self.read_owned_target(&root, &component)?;
        let backup = self.create_backup(&component, &previous)?;
        self.remove_owned_target(&root, &component, &previous)?;
        match (|| -> Result<()> {
            let files = self.read_source_files(&component)?;
            self.write_target(
                &root,
                &component,
                &make_owner(&component, &files, None),
                &files,
            )
        })() {
            Ok(()) => Ok(lifecycle_result(
                component_id,
                LifecycleResultAction::Updated,
                plan.target_path,
                Some(backup.backup_id),
            )),
            Err(error) => {
                let restore_files: Vec<SourceFile> = previous
                    .files
                    .iter()
                    .map(|(path, content)| SourceFile {
                        path: path.clone(),
                        content: content.clone(),
                        sha256: sha256_hex(content),
                    })
                    .collect();
                match self.write_target(&root, &component, &previous.owner, &restore_files) {
                    Ok(()) => Err(lifecycle_error(format!(
                        "Update failed; prior version was restored from backup {}: {error}",
                        backup.backup_id
                    ))),
                    Err(restore_error) => Err(lifecycle_error(format!(
                        "Update failed; recovery backup {} is available. Automatic restore failed: {restore_error}",
                        backup.backup_id
                    ))),
                }
            }
        }
    }

    pub fn backup(&self, project_root: &Path, component_id: &str) -> Result<LifecycleResult> {
        let component = self.require_component(component_id)?;
        let plan = self.preview(project_root, component_id, LifecycleOperation::Backup, None)?;
        self.require_plan(&plan, LifecyclePlanAction::Backup)?;
        let root = ensure_safe_root(&self.env.codex_user_skills_directory())?;
        let snapshot = self.read_owned_target(&root, &component)?;
        let backup = self.create_backup(&component, &snapshot)?;
        Ok(lifecycle_result(
            component_id,
            LifecycleResultAction::BackedUp,
            plan.target_path,
            Some(backup.backup_id),
        ))
    }

    pub fn list_backups(&self, component_id: &str) -> Result<Vec<ComponentBackup>> {
        let component = self.require_component(component_id)?;
        let root = inspect_safe_root(&self.env.component_backups_directory())?;
        if lstat_or_missing(&root)?.is_none() {
            return Ok(Vec::new());
        }
        assert_safe_path(&root, &component.id)?;
        let directory = resolve_within(&root, &component.id)?;
        let Some(metadata) = lstat_or_missing(&directory)? else {
            return Ok(Vec::new());
        };
        if !metadata.is_dir() {
            return Err(lifecycle_error("Backup path is not a directory"));
        }
        let mut backups = Vec::new();
        for entry in std::fs::read_dir(&directory)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                return Err(lifecycle_error(
                    "Unexpected file in component backup directory",
                ));
            }
            let backup = self.read_backup(&component, &entry.file_name().to_string_lossy())?;
            backups.push(ComponentBackup {
                backup_id: backup.record.backup_id,
                component_id: backup.record.component_id,
                version: backup.record.version,
                created_at: backup.record.created_at,
            });
        }
        backups.sort_by(|left, right| left.created_at.cmp(&right.created_at));
        Ok(backups)
    }

    pub fn restore(
        &self,
        project_root: &Path,
        component_id: &str,
        backup_id: &str,
    ) -> Result<LifecycleResult> {
        let component = self.require_component(component_id)?;
        let plan = self.preview(
            project_root,
            component_id,
            LifecycleOperation::Restore,
            Some(backup_id),
        )?;
        self.require_plan(&plan, LifecyclePlanAction::Restore)?;
        let root = ensure_safe_root(&self.env.codex_user_skills_directory())?;
        let snapshot = self.read_backup(&component, backup_id)?;
        let files: Vec<SourceFile> = snapshot
            .files
            .iter()
            .map(|(path, content)| SourceFile {
                path: path.clone(),
                content: content.clone(),
                sha256: sha256_hex(content),
            })
            .collect();
        let owner = make_owner(&component, &files, Some(&snapshot.record.version));
        self.write_target(&root, &component, &owner, &files)?;
        Ok(lifecycle_result(
            component_id,
            LifecycleResultAction::Restored,
            plan.target_path,
            None,
        ))
    }

    pub fn uninstall(&self, project_root: &Path, component_id: &str) -> Result<LifecycleResult> {
        let component = self.require_component(component_id)?;
        let plan = self.preview(
            project_root,
            component_id,
            LifecycleOperation::Uninstall,
            None,
        )?;
        self.require_plan(&plan, LifecyclePlanAction::Uninstall)?;
        let root = ensure_safe_root(&self.env.codex_user_skills_directory())?;
        let snapshot = self.read_owned_target(&root, &component)?;
        let backup = self.create_backup(&component, &snapshot)?;
        self.remove_owned_target(&root, &component, &snapshot)?;
        Ok(lifecycle_result(
            component_id,
            LifecycleResultAction::Uninstalled,
            plan.target_path,
            Some(backup.backup_id),
        ))
    }

    fn require_component(&self, component_id: &str) -> Result<ComponentManifest> {
        let component = self
            .catalog
            .iter()
            .find(|entry| entry.id == component_id)
            .cloned()
            .ok_or_else(|| lifecycle_error(format!("Unknown component: {component_id}")))?;
        validate_manifest(&component)?;
        if !self.supports(&component) {
            return Err(lifecycle_error(format!(
                "Component {component_id} is not supported by Codex"
            )));
        }
        Ok(component)
    }

    fn require_plan(&self, plan: &LifecyclePlan, expected: LifecyclePlanAction) -> Result<()> {
        if plan.action != expected {
            return Err(lifecycle_error(plan.reason.clone().unwrap_or_else(|| {
                format!(
                    "Cannot {} {}: plan is {}",
                    expected.as_str(),
                    plan.component_id,
                    plan.action.as_str()
                )
            })));
        }
        Ok(())
    }

    fn read_source_files(&self, component: &ComponentManifest) -> Result<Vec<SourceFile>> {
        let mut seen = std::collections::BTreeSet::new();
        let mut files: Vec<SourceFile> = Vec::new();
        for file in &component.files {
            validate_file(file)?;
            if file.target_path == OWNER_FILE || seen.contains(&file.target_path) {
                return Err(lifecycle_error(format!(
                    "Duplicate or reserved target file: {}",
                    file.target_path
                )));
            }
            seen.insert(file.target_path.clone());
            let content = if let Some(source_root) = &self.source_root {
                assert_safe_path(source_root, &file.source_path).map_err(|error| {
                    lifecycle_error(format!(
                        "Component source file is unavailable: {} ({error})",
                        file.source_path
                    ))
                })?;
                let source = resolve_within(source_root, &file.source_path)?;
                let metadata = std::fs::symlink_metadata(&source)?;
                if !metadata.is_file() {
                    return Err(lifecycle_error(format!(
                        "Component source is not a regular file: {}",
                        file.source_path
                    )));
                }
                std::fs::read(&source)?
            } else {
                let relative = file
                    .source_path
                    .strip_prefix("skills/")
                    .unwrap_or(&file.source_path);
                embedded_skill_file(relative)
                    .map(|bytes| bytes.to_vec())
                    .ok_or_else(|| {
                        lifecycle_error(format!(
                            "Component source is missing from the embedded bundle: {}",
                            file.source_path
                        ))
                    })?
            };
            files.push(SourceFile {
                path: file.target_path.clone(),
                sha256: sha256_hex(&content),
                content,
            });
        }
        if files.is_empty() {
            return Err(lifecycle_error(format!(
                "Component {} has no files",
                component.id
            )));
        }
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(files)
    }

    fn read_owned_target(
        &self,
        project_root: &Path,
        component: &ComponentManifest,
    ) -> Result<Snapshot> {
        let relative_target = target_relative(component)?;
        assert_safe_path(project_root, &relative_target)?;
        let target = resolve_within(project_root, &relative_target)?;
        let target_metadata = std::fs::symlink_metadata(&target)?;
        if !target_metadata.is_dir() {
            return Err(lifecycle_error("Component destination is not a directory"));
        }
        let tree = walk_tree(&target, "")?;
        let mut file_paths: Vec<String> = tree
            .iter()
            .filter(|entry| entry.kind == TreeKind::File)
            .map(|entry| entry.path.clone())
            .collect();
        file_paths.sort();
        if !file_paths.contains(&OWNER_FILE.to_string()) {
            return Err(lifecycle_error(
                "Component destination is unowned; refusing to change it",
            ));
        }
        let owner_content = std::fs::read_to_string(target.join(OWNER_FILE))?;
        let owner = parse_owner(&owner_content, &component.id)?;
        let mut expected_files: Vec<String> =
            owner.files.iter().map(|file| file.path.clone()).collect();
        expected_files.sort();
        let unique_expected: std::collections::BTreeSet<&String> = expected_files.iter().collect();
        if unique_expected.len() != expected_files.len()
            || expected_files.contains(&OWNER_FILE.to_string())
        {
            return Err(lifecycle_error(
                "Ownership record contains duplicate or reserved file paths",
            ));
        }
        let mut expected_all_files = expected_files.clone();
        expected_all_files.push(OWNER_FILE.to_string());
        expected_all_files.sort();
        if !same_strings(&file_paths, &expected_all_files) {
            return Err(lifecycle_error(
                "Managed directory contents differ from the ownership record; refusing to change user data",
            ));
        }
        let mut expected_directories = parent_directories(&expected_all_files);
        expected_directories.sort();
        let mut actual_directories: Vec<String> = tree
            .iter()
            .filter(|entry| entry.kind == TreeKind::Directory)
            .map(|entry| entry.path.clone())
            .collect();
        actual_directories.sort();
        if !same_strings(&actual_directories, &expected_directories) {
            return Err(lifecycle_error(
                "Managed directory structure differs from the ownership record; refusing to change user data",
            ));
        }
        let mut files = BTreeMap::new();
        for file in &owner.files {
            validate_file(&ComponentFile {
                source_path: file.path.clone(),
                target_path: file.path.clone(),
            })?;
            let content = std::fs::read(resolve_within(&target, &file.path)?)?;
            if sha256_hex(&content) != file.sha256 {
                return Err(lifecycle_error(format!(
                    "Managed file was modified: {}",
                    file.path
                )));
            }
            files.insert(file.path.clone(), content);
        }
        Ok(Snapshot { owner, files })
    }

    fn write_target(
        &self,
        project_root: &Path,
        component: &ComponentManifest,
        owner: &OwnerRecord,
        files: &[SourceFile],
    ) -> Result<()> {
        let relative_target = target_relative(component)?;
        let relative_parent = posix_dirname(&relative_target);
        if relative_parent != "." {
            ensure_directory_tree(project_root, &relative_parent, &mut Vec::new())?;
        }
        let target = resolve_within(project_root, &relative_target)?;
        match std::fs::create_dir(&target) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(lifecycle_error(
                    "Component destination already exists; refusing to overwrite it",
                ))
            }
            Err(error) => return Err(error.into()),
        }
        let mut created_files: Vec<PathBuf> = Vec::new();
        let mut created_directories: Vec<PathBuf> = Vec::new();
        let result = (|| -> Result<()> {
            for file in files {
                let directory = posix_dirname(&file.path);
                if directory != "." {
                    ensure_directory_tree(&target, &directory, &mut created_directories)?;
                }
                let file_path = resolve_within(&target, &file.path)?;
                let mut handle = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&file_path)?;
                std::io::Write::write_all(&mut handle, &file.content)?;
                created_files.push(file_path);
            }
            let owner_path = target.join(OWNER_FILE);
            let mut owner_text = serde_json::to_string_pretty(owner)?;
            owner_text.push('\n');
            let mut handle = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&owner_path)?;
            std::io::Write::write_all(&mut handle, owner_text.as_bytes())?;
            created_files.push(owner_path);
            Ok(())
        })();
        if let Err(error) = result {
            for file in created_files.iter().rev() {
                let _ = std::fs::remove_file(file);
            }
            for directory in created_directories.iter().rev() {
                let _ = std::fs::remove_dir(directory);
            }
            let _ = std::fs::remove_dir(&target);
            return Err(error);
        }
        let _ = component;
        Ok(())
    }

    fn remove_owned_target(
        &self,
        project_root: &Path,
        component: &ComponentManifest,
        expected: &Snapshot,
    ) -> Result<()> {
        let fresh = self.read_owned_target(project_root, component)?;
        if fresh.owner.version != expected.owner.version
            || !same_digests(&fresh.owner.files, &expected.owner.files)
        {
            return Err(lifecycle_error(
                "Managed component changed during the operation; refusing to remove it",
            ));
        }
        let target = resolve_within(project_root, &target_relative(component)?)?;
        let mut file_paths: Vec<PathBuf> = expected
            .files
            .keys()
            .map(|file_path| resolve_within(&target, file_path))
            .collect::<Result<Vec<_>>>()?;
        file_paths.push(target.join(OWNER_FILE));
        let mut removed: Vec<(String, Vec<u8>)> = Vec::new();
        let result = (|| -> Result<()> {
            for file_path in &file_paths {
                let relative = file_path
                    .strip_prefix(&target)
                    .map(|value| {
                        value
                            .components()
                            .map(|component| component.as_os_str().to_string_lossy().to_string())
                            .collect::<Vec<_>>()
                            .join("/")
                    })
                    .unwrap_or_default();
                let content = if relative == OWNER_FILE {
                    let mut text = serde_json::to_string_pretty(&expected.owner)?;
                    text.push('\n');
                    text.into_bytes()
                } else {
                    expected.files.get(&relative).cloned().ok_or_else(|| {
                        lifecycle_error(format!("Missing owned file content for {relative}"))
                    })?
                };
                std::fs::remove_file(file_path)?;
                removed.push((relative, content));
            }
            let mut all_paths: Vec<String> = expected.files.keys().cloned().collect();
            all_paths.push(OWNER_FILE.to_string());
            let mut directories = parent_directories(&all_paths);
            directories.sort_by_key(|path| std::cmp::Reverse(path.len()));
            for directory in directories {
                std::fs::remove_dir(resolve_within(&target, &directory)?)?;
            }
            std::fs::remove_dir(&target)?;
            Ok(())
        })();
        if let Err(error) = result {
            let _ = restore_removed_files(&target, &removed, &expected.owner);
            return Err(lifecycle_error(format!(
                "Could not remove the complete Nix-owned directory; user content was preserved: {error}"
            )));
        }
        Ok(())
    }

    fn create_backup(
        &self,
        component: &ComponentManifest,
        snapshot: &Snapshot,
    ) -> Result<ComponentBackup> {
        let backup_id = format!(
            "{}-{}",
            chrono::Utc::now().format("%Y%m%dT%H%M%SZ"),
            uuid::Uuid::new_v4()
        );
        let root = ensure_safe_root(&self.env.component_backups_directory())?;
        ensure_directory_tree(&root, &component.id, &mut Vec::new())?;
        let backup_directory = resolve_within(&root, &format!("{}/{}", component.id, backup_id))?;
        std::fs::create_dir(&backup_directory)?;
        let payload = backup_directory.join("payload");
        std::fs::create_dir(&payload)?;
        let result = (|| -> Result<ComponentBackup> {
            for (file_path, content) in &snapshot.files {
                let directory = posix_dirname(file_path);
                if directory != "." {
                    ensure_directory_tree(&payload, &directory, &mut Vec::new())?;
                }
                let mut handle = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(resolve_within(&payload, file_path)?)?;
                std::io::Write::write_all(&mut handle, content)?;
            }
            let created_at = iso_now();
            let record = BackupRecord {
                schema_version: 1,
                backup_id: backup_id.clone(),
                component_id: component.id.clone(),
                version: snapshot.owner.version.clone(),
                target_relative_path: component.install_relative_path.clone(),
                created_at: created_at.clone(),
                files: snapshot.owner.files.clone(),
            };
            let mut text = serde_json::to_string_pretty(&record)?;
            text.push('\n');
            let mut handle = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(backup_directory.join("backup.json"))?;
            std::io::Write::write_all(&mut handle, text.as_bytes())?;
            Ok(ComponentBackup {
                backup_id,
                component_id: component.id.clone(),
                version: record.version,
                created_at,
            })
        })();
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&backup_directory);
        }
        result
    }

    fn read_backup(
        &self,
        component: &ComponentManifest,
        backup_id: &str,
    ) -> Result<BackupSnapshot> {
        let pattern = Regex::new(r"^\d{8}T\d{6}Z-[0-9a-f-]{36}$").expect("valid backup regex");
        if !pattern.is_match(backup_id) {
            return Err(lifecycle_error("Invalid backup ID"));
        }
        let root = inspect_safe_root(&self.env.component_backups_directory())?;
        let relative = format!("{}/{}", component.id, backup_id);
        assert_safe_path(&root, &relative)?;
        let directory = resolve_within(&root, &relative)?;
        let tree = walk_tree(&directory, "")?;
        let metadata_path = directory.join("backup.json");
        let metadata_exists = tree
            .iter()
            .any(|entry| entry.kind == TreeKind::File && entry.path == "backup.json");
        if !metadata_exists {
            return Err(lifecycle_error("Backup metadata is missing"));
        }
        let record = parse_backup(
            &std::fs::read_to_string(&metadata_path)?,
            component,
            backup_id,
        )?;
        let mut expected_payload_files: Vec<String> = record
            .files
            .iter()
            .map(|file| format!("payload/{}", file.path))
            .collect();
        expected_payload_files.sort();
        let mut actual_files: Vec<String> = tree
            .iter()
            .filter(|entry| entry.kind == TreeKind::File && entry.path != "backup.json")
            .map(|entry| entry.path.clone())
            .collect();
        actual_files.sort();
        if !same_strings(&actual_files, &expected_payload_files) {
            return Err(lifecycle_error(
                "Backup contents are invalid or include unexpected files",
            ));
        }
        let mut all_for_dirs = vec!["backup.json".to_string()];
        all_for_dirs.extend(expected_payload_files.iter().cloned());
        let mut expected_dirs = parent_directories(&all_for_dirs);
        expected_dirs.sort();
        let mut actual_dirs: Vec<String> = tree
            .iter()
            .filter(|entry| entry.kind == TreeKind::Directory)
            .map(|entry| entry.path.clone())
            .collect();
        actual_dirs.sort();
        if !same_strings(&actual_dirs, &expected_dirs) {
            return Err(lifecycle_error("Backup directory structure is invalid"));
        }
        let mut files = BTreeMap::new();
        for file in &record.files {
            validate_file(&ComponentFile {
                source_path: file.path.clone(),
                target_path: file.path.clone(),
            })?;
            let content = std::fs::read(resolve_within(
                &directory,
                &format!("payload/{}", file.path),
            )?)?;
            if sha256_hex(&content) != file.sha256 {
                return Err(lifecycle_error(format!(
                    "Backup digest mismatch for {}",
                    file.path
                )));
            }
            files.insert(file.path.clone(), content);
        }
        Ok(BackupSnapshot { record, files })
    }
}

#[derive(Debug, Clone)]
struct SourceFile {
    path: String,
    content: Vec<u8>,
    sha256: String,
}

struct BackupSnapshot {
    record: BackupRecord,
    files: BTreeMap<String, Vec<u8>>,
}

fn lifecycle_result(
    component_id: &str,
    action: LifecycleResultAction,
    target_path: String,
    backup_id: Option<String>,
) -> LifecycleResult {
    LifecycleResult {
        component_id: component_id.to_string(),
        action,
        target_path,
        backup_id,
    }
}

fn target_relative(component: &ComponentManifest) -> Result<String> {
    let trimmed = component.install_relative_path.trim_end_matches('/');
    let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
    if name.is_empty() {
        return Err(lifecycle_error("Invalid component install path"));
    }
    Ok(name.to_string())
}

fn validate_manifest(component: &ComponentManifest) -> Result<()> {
    let id_pattern = Regex::new(r"^[a-z0-9][a-z0-9._-]*$").expect("valid component id regex");
    if !id_pattern.is_match(&component.id) {
        return Err(lifecycle_error("Invalid component ID"));
    }
    let version_pattern = Regex::new(r"^\d+\.\d+\.\d+$").expect("valid component version regex");
    if component.version.is_empty() || !version_pattern.is_match(&component.version) {
        return Err(lifecycle_error(format!(
            "Invalid component version: {}",
            component.version
        )));
    }
    if !component
        .agent_targets
        .iter()
        .any(|target| target == "codex")
    {
        return Err(lifecycle_error("Component does not target Codex"));
    }
    assert_safe_relative_path(&component.install_relative_path, "install path")
        .map_err(|error| lifecycle_error(error.to_string()))?;
    assert_safe_relative_path(&component.source.relative_path, "source path")
        .map_err(|error| lifecycle_error(error.to_string()))?;
    for file in &component.files {
        validate_file(file)?;
    }
    Ok(())
}

fn validate_file(file: &ComponentFile) -> Result<()> {
    assert_safe_relative_path(&file.source_path, "source file path")
        .map_err(|error| lifecycle_error(error.to_string()))?;
    assert_safe_relative_path(&file.target_path, "target file path")
        .map_err(|error| lifecycle_error(error.to_string()))?;
    Ok(())
}

fn inspect_safe_root(root_path: &Path) -> Result<PathBuf> {
    let root = absolute_path(root_path);
    if let Some(metadata) = lstat_or_missing(&root)? {
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(lifecycle_error(
                "Global target root must be a real directory, not a symlink",
            ));
        }
    }
    Ok(root)
}

fn ensure_safe_root(root_path: &Path) -> Result<PathBuf> {
    let root = absolute_path(root_path);
    std::fs::create_dir_all(&root)?;
    let metadata = std::fs::symlink_metadata(&root)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(lifecycle_error(
            "Global target root must be a real directory, not a symlink",
        ));
    }
    Ok(root)
}

fn assert_safe_path(root: &Path, relative_path: &str) -> Result<()> {
    assert_safe_relative_path(relative_path, "path")
        .map_err(|error| lifecycle_error(error.to_string()))?;
    let root_info = match std::fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if is_missing_error(&error) => return Err(error.into()),
        Err(error) => return Err(error.into()),
    };
    if root_info.file_type().is_symlink() || !root_info.is_dir() {
        return Err(lifecycle_error("Operation root must be a real directory"));
    }
    let mut current = root.to_path_buf();
    for segment in relative_path.split('/') {
        current.push(segment);
        let Some(metadata) = lstat_or_missing(&current)? else {
            return Ok(());
        };
        if metadata.file_type().is_symlink() {
            return Err(lifecycle_error(format!(
                "Refusing to follow symlink: {}",
                current.display()
            )));
        }
    }
    Ok(())
}

fn ensure_directory_tree(
    root: &Path,
    relative_path: &str,
    created_directories: &mut Vec<PathBuf>,
) -> Result<()> {
    let root_info = std::fs::symlink_metadata(root)?;
    if root_info.file_type().is_symlink() || !root_info.is_dir() {
        return Err(lifecycle_error("Directory root must be a real directory"));
    }
    assert_safe_relative_path(relative_path, "directory path")
        .map_err(|error| lifecycle_error(error.to_string()))?;
    let mut current = root.to_path_buf();
    for segment in relative_path.split('/') {
        current.push(segment);
        let mut metadata = lstat_or_missing(&current)?;
        if metadata.is_none() {
            match std::fs::create_dir(&current) {
                Ok(()) => created_directories.push(current.clone()),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
            metadata = lstat_or_missing(&current)?;
        }
        let Some(metadata) = metadata else {
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(lifecycle_error(format!(
                "Expected a real directory at {}",
                current.display()
            )));
        }
    }
    Ok(())
}

fn walk_tree(root: &Path, relative: &str) -> Result<Vec<TreeEntry>> {
    let metadata = std::fs::symlink_metadata(root)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(lifecycle_error(format!(
            "Expected a real directory at {}",
            root.display()
        )));
    }
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let relative_path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        let full_path = root.join(&name);
        let info = std::fs::symlink_metadata(&full_path)?;
        if info.file_type().is_symlink() {
            return Err(lifecycle_error(format!(
                "Refusing to follow symlink: {}",
                full_path.display()
            )));
        }
        if info.is_dir() {
            entries.push(TreeEntry {
                path: relative_path.clone(),
                kind: TreeKind::Directory,
            });
            entries.extend(walk_tree(&full_path, &relative_path)?);
        } else if info.is_file() {
            entries.push(TreeEntry {
                path: relative_path,
                kind: TreeKind::File,
            });
        } else {
            return Err(lifecycle_error(format!(
                "Unsupported file type: {}",
                full_path.display()
            )));
        }
    }
    Ok(entries)
}

fn parse_owner(raw: &str, expected_component: &str) -> Result<OwnerRecord> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|_| lifecycle_error("Ownership record is invalid JSON"))?;
    let object = value.as_object().ok_or_else(|| {
        lifecycle_error("Ownership record is invalid or belongs to another component")
    })?;
    if object.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || object.get("componentId").and_then(Value::as_str) != Some(expected_component)
    {
        return Err(lifecycle_error(
            "Ownership record is invalid or belongs to another component",
        ));
    }
    let version = object
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            lifecycle_error("Ownership record is invalid or belongs to another component")
        })?;
    let files_raw = object
        .get("files")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            lifecycle_error("Ownership record is invalid or belongs to another component")
        })?;
    let files = files_raw
        .iter()
        .map(parse_digest)
        .collect::<Result<Vec<_>>>()?;
    Ok(OwnerRecord {
        schema_version: 1,
        component_id: expected_component.to_string(),
        version: version.to_string(),
        files,
    })
}

fn parse_backup(
    raw: &str,
    component: &ComponentManifest,
    expected_backup_id: &str,
) -> Result<BackupRecord> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|_| lifecycle_error("Backup metadata is invalid JSON"))?;
    let object = value.as_object().ok_or_else(|| {
        lifecycle_error("Backup metadata is invalid or does not match this component")
    })?;
    let valid = object.get("schemaVersion").and_then(Value::as_u64) == Some(1)
        && object.get("backupId").and_then(Value::as_str) == Some(expected_backup_id)
        && object.get("componentId").and_then(Value::as_str) == Some(component.id.as_str())
        && object.get("targetRelativePath").and_then(Value::as_str)
            == Some(component.install_relative_path.as_str());
    let version = object.get("version").and_then(Value::as_str);
    let created_at = object.get("createdAt").and_then(Value::as_str);
    let files_raw = object.get("files").and_then(Value::as_array);
    if !valid || version.is_none() || created_at.is_none() || files_raw.is_none() {
        return Err(lifecycle_error(
            "Backup metadata is invalid or does not match this component",
        ));
    }
    let files = files_raw
        .unwrap()
        .iter()
        .map(parse_digest)
        .collect::<Result<Vec<_>>>()?;
    Ok(BackupRecord {
        schema_version: 1,
        backup_id: expected_backup_id.to_string(),
        component_id: component.id.clone(),
        version: version.unwrap().to_string(),
        target_relative_path: component.install_relative_path.clone(),
        created_at: created_at.unwrap().to_string(),
        files,
    })
}

fn parse_digest(value: &Value) -> Result<FileDigest> {
    let object = value
        .as_object()
        .ok_or_else(|| lifecycle_error("File digest record is invalid"))?;
    let path = object
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| lifecycle_error("File digest record is invalid"))?;
    let sha256 = object
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| lifecycle_error("File digest record is invalid"))?;
    let pattern = Regex::new(r"^[a-f0-9]{64}$").expect("valid sha regex");
    if !pattern.is_match(sha256) {
        return Err(lifecycle_error("File digest record is invalid"));
    }
    assert_safe_relative_path(path, "recorded file path")
        .map_err(|error| lifecycle_error(error.to_string()))?;
    Ok(FileDigest {
        path: path.to_string(),
        sha256: sha256.to_string(),
    })
}

fn lstat_or_missing(target: &Path) -> Result<Option<std::fs::Metadata>> {
    match std::fs::symlink_metadata(target) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if is_missing_error(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn make_owner(
    component: &ComponentManifest,
    files: &[SourceFile],
    version: Option<&str>,
) -> OwnerRecord {
    OwnerRecord {
        schema_version: 1,
        component_id: component.id.clone(),
        version: version
            .map(str::to_string)
            .unwrap_or_else(|| component.version.clone()),
        files: files
            .iter()
            .map(|file| FileDigest {
                path: file.path.clone(),
                sha256: file.sha256.clone(),
            })
            .collect(),
    }
}

fn parent_directories(files: &[String]) -> Vec<String> {
    let mut directories = std::collections::BTreeSet::new();
    for file in files {
        let mut parent = posix_dirname(file);
        while parent != "." {
            directories.insert(parent.clone());
            parent = posix_dirname(&parent);
        }
    }
    directories.into_iter().collect()
}

fn posix_dirname(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((parent, _)) if !parent.is_empty() => parent.to_string(),
        _ => ".".to_string(),
    }
}

fn same_strings(left: &[String], right: &[String]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(a, b)| a == b)
}

fn same_digests(left: &[FileDigest], right: &[FileDigest]) -> bool {
    let normalize = |items: &[FileDigest]| -> Vec<String> {
        let mut values: Vec<String> = items
            .iter()
            .map(|item| format!("{}:{}", item.path, item.sha256))
            .collect();
        values.sort();
        values
    };
    same_strings(&normalize(left), &normalize(right))
}

fn compare_versions(left: &str, right: &str) -> i32 {
    let left_parts: Vec<i32> = left
        .split('.')
        .map(|part| part.parse::<i32>().unwrap_or(0))
        .collect();
    let right_parts: Vec<i32> = right
        .split('.')
        .map(|part| part.parse::<i32>().unwrap_or(0))
        .collect();
    for index in 0..3 {
        let a = left_parts.get(index).copied().unwrap_or(0);
        let b = right_parts.get(index).copied().unwrap_or(0);
        if a > b {
            return 1;
        }
        if a < b {
            return -1;
        }
    }
    0
}

fn restore_removed_files(
    target: &Path,
    removed: &[(String, Vec<u8>)],
    _owner: &OwnerRecord,
) -> Result<()> {
    let mut result = Ok(());
    for (relative, content) in removed {
        let directory = posix_dirname(relative);
        if directory != "." {
            if let Err(error) = ensure_directory_tree(target, &directory, &mut Vec::new()) {
                result = Err(error);
                break;
            }
        }
        match resolve_within(target, relative) {
            Ok(path) => {
                match std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                {
                    Ok(mut handle) => {
                        if let Err(error) = std::io::Write::write_all(&mut handle, content) {
                            result = Err(error.into());
                            break;
                        }
                    }
                    Err(error) => {
                        result = Err(error.into());
                        break;
                    }
                }
            }
            Err(error) => {
                result = Err(error);
                break;
            }
        }
    }
    result
}
