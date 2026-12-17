use serde::{Deserialize, Serialize};

use crate::paths::Agent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SkillDependency {
    Command {
        name: String,
        description: String,
        required: bool,
    },
    File {
        path: String,
        description: String,
        required: bool,
    },
    Runtime {
        name: String,
        description: String,
        required: bool,
    },
    Network {
        name: String,
        description: String,
        required: bool,
    },
}

impl SkillDependency {
    pub fn description(&self) -> &str {
        match self {
            SkillDependency::Command { description, .. }
            | SkillDependency::File { description, .. }
            | SkillDependency::Runtime { description, .. }
            | SkillDependency::Network { description, .. } => description,
        }
    }

    pub fn required(&self) -> bool {
        match self {
            SkillDependency::Command { required, .. }
            | SkillDependency::File { required, .. }
            | SkillDependency::Runtime { required, .. }
            | SkillDependency::Network { required, .. } => *required,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SkillSource {
    Git {
        repo: String,
        #[serde(rename = "ref")]
        git_ref: String,
        path: String,
        #[serde(rename = "licensePath")]
        license_path: String,
        #[serde(rename = "noticePath", skip_serializing_if = "Option::is_none")]
        notice_path: Option<String>,
    },
    Bundled {
        path: String,
    },
}

pub fn describe_skill_source(source: &SkillSource) -> String {
    match source {
        SkillSource::Git {
            repo,
            git_ref,
            path,
            ..
        } => format!("{repo}@{git_ref} ({path})"),
        SkillSource::Bundled { path } => format!("Nix package ({path})"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInstallPaths {
    pub opencode: String,
    pub codex: String,
}

impl SkillInstallPaths {
    pub fn for_id(id: &str) -> Self {
        Self {
            opencode: format!(".opencode/skills/{id}"),
            codex: format!(".agents/skills/{id}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCatalogEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: SkillSource,
    pub license: String,
    pub version: String,
    pub dependencies: Vec<SkillDependency>,
    pub compatible_agents: Vec<Agent>,
    pub install_paths: SkillInstallPaths,
    pub update_policy: String,
    pub stack_tags: Vec<String>,
}

impl SkillCatalogEntry {
    pub fn source_identity(&self) -> String {
        match &self.source {
            SkillSource::Git { git_ref, .. } => git_ref.clone(),
            SkillSource::Bundled { path } => format!("bundled:{path}"),
        }
    }

    pub fn repo_label(&self) -> String {
        match &self.source {
            SkillSource::Git { repo, .. } => repo.clone(),
            SkillSource::Bundled { .. } => "Nix package".to_string(),
        }
    }
}

pub type SkillFileMap = std::collections::BTreeMap<String, Vec<u8>>;
