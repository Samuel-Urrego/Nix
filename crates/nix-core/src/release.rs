use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{NixError, Result};
use crate::paths::{absolute_path, iso_now, sha256_hex};

const MANIFEST_FILE: &str = "release-manifest.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseCompatibility {
    pub stack_state_schema: u32,
    pub config_file: String,
    pub runtime: String,
    pub platforms: Vec<String>,
    pub agents: Vec<String>,
}

impl ReleaseCompatibility {
    pub fn current() -> Self {
        Self {
            stack_state_schema: 1,
            config_file: "config.json".to_string(),
            runtime: "rust-stable".to_string(),
            platforms: vec!["windows".to_string()],
            agents: vec!["opencode".to_string(), "codex".to_string()],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseManifest {
    pub schema_version: u32,
    pub name: String,
    pub version: String,
    pub generated_at: String,
    pub compatibility: ReleaseCompatibility,
    pub files: Vec<ReleaseFile>,
}

#[derive(Debug, Clone, Default)]
pub struct CreateReleaseManifestOptions {
    pub dist_directory: PathBuf,
    pub version: String,
    pub generated_at: Option<String>,
    pub excluded_paths: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct VerifyReleaseManifestOptions {
    pub excluded_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseVerification {
    pub ok: bool,
    pub missing: Vec<String>,
    pub modified: Vec<String>,
    pub extra: Vec<String>,
}

pub fn create_release_manifest(options: &CreateReleaseManifestOptions) -> Result<ReleaseManifest> {
    let version = options.version.trim().to_string();
    let version_pattern = Regex::new(r"^\d+\.\d+\.\d+$").expect("valid version regex");
    if !version_pattern.is_match(&version) {
        return Err(NixError::new(format!(
            "Invalid release version: {}",
            options.version
        )));
    }
    let files = collect_release_files(&options.dist_directory, &options.excluded_paths)?;
    Ok(ReleaseManifest {
        schema_version: 1,
        name: "nix-ai-stack".to_string(),
        version,
        generated_at: options.generated_at.clone().unwrap_or_else(iso_now),
        compatibility: ReleaseCompatibility::current(),
        files,
    })
}

pub fn write_release_manifest(manifest: &ReleaseManifest, file: &Path) -> Result<String> {
    validate_release_manifest(&serde_json::to_value(manifest)?)?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(manifest)?;
    text.push('\n');
    std::fs::write(file, text)?;
    Ok(file.to_string_lossy().to_string())
}

pub fn load_release_manifest(file: &Path) -> Result<ReleaseManifest> {
    let raw = std::fs::read_to_string(file)?;
    let value: Value = serde_json::from_str(&raw).map_err(|_| {
        NixError::new(format!(
            "Release manifest is not valid JSON: {}",
            file.display()
        ))
    })?;
    validate_release_manifest(&value)
}

pub fn verify_release_manifest(
    dist_directory: &Path,
    manifest: &ReleaseManifest,
    options: &VerifyReleaseManifestOptions,
) -> Result<ReleaseVerification> {
    validate_release_manifest(&serde_json::to_value(manifest)?)?;
    let actual = collect_release_files(dist_directory, &options.excluded_paths)?;
    let expected: BTreeMap<String, &ReleaseFile> = manifest
        .files
        .iter()
        .map(|file| (file.path.clone(), file))
        .collect();
    let observed: BTreeMap<String, &ReleaseFile> = actual
        .iter()
        .map(|file| (file.path.clone(), file))
        .collect();
    let mut missing = Vec::new();
    let mut modified = Vec::new();
    let mut extra = Vec::new();
    for (file_path, file) in &expected {
        match observed.get(file_path) {
            None => missing.push(file_path.clone()),
            Some(current) => {
                if current.bytes != file.bytes || current.sha256 != file.sha256 {
                    modified.push(file_path.clone());
                }
            }
        }
    }
    for file_path in observed.keys() {
        if !expected.contains_key(file_path) {
            extra.push(file_path.clone());
        }
    }
    missing.sort();
    modified.sort();
    extra.sort();
    Ok(ReleaseVerification {
        ok: missing.is_empty() && modified.is_empty() && extra.is_empty(),
        missing,
        modified,
        extra,
    })
}

fn collect_release_files(
    dist_directory: &Path,
    excluded_paths: &[String],
) -> Result<Vec<ReleaseFile>> {
    let root = absolute_path(dist_directory);
    let metadata = std::fs::symlink_metadata(&root)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(NixError::new("Release dist path must be a real directory"));
    }
    let mut excluded: BTreeSet<String> = BTreeSet::new();
    excluded.insert(MANIFEST_FILE.to_string());
    for path in excluded_paths {
        excluded.insert(normalize_relative_path(path)?);
    }
    let mut files = Vec::new();
    collect_directory(&root, "", &excluded, &mut files)?;
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

fn collect_directory(
    directory: &Path,
    relative: &str,
    excluded: &BTreeSet<String>,
    files: &mut Vec<ReleaseFile>,
) -> Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let relative_path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        let absolute_path = directory.join(&name);
        let metadata = std::fs::symlink_metadata(&absolute_path)?;
        if metadata.file_type().is_symlink() {
            return Err(NixError::new(format!(
                "Refusing symlink in release tree: {relative_path}"
            )));
        }
        if metadata.is_dir() {
            collect_directory(&absolute_path, &relative_path, excluded, files)?;
            continue;
        }
        if !metadata.is_file() {
            return Err(NixError::new(format!(
                "Unsupported file type in release tree: {relative_path}"
            )));
        }
        if excluded.contains(&relative_path) {
            continue;
        }
        let content = std::fs::read(&absolute_path)?;
        files.push(ReleaseFile {
            path: relative_path,
            bytes: content.len() as u64,
            sha256: sha256_hex(&content),
        });
    }
    Ok(())
}

pub fn validate_release_manifest(value: &Value) -> Result<ReleaseManifest> {
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Release manifest must be a JSON object"))?;
    match object.get("schemaVersion") {
        Some(Value::Number(number)) if number.as_u64() == Some(1) => {}
        other => {
            return Err(NixError::new(format!(
                "Unsupported release manifest schema version: {}",
                shown_value(other)
            )))
        }
    }
    if object.get("name").and_then(Value::as_str) != Some("nix-ai-stack") {
        return Err(NixError::new(
            "Release manifest has an unexpected package name",
        ));
    }
    let version_pattern = Regex::new(r"^\d+\.\d+\.\d+$").expect("valid version regex");
    let version = object
        .get("version")
        .and_then(Value::as_str)
        .filter(|value| version_pattern.is_match(value))
        .ok_or_else(|| NixError::new("Release manifest version must use major.minor.patch"))?;
    let generated_at = object
        .get("generatedAt")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| NixError::new("Release manifest generatedAt must be a non-empty string"))?;
    let compatibility = validate_compatibility(object.get("compatibility"))?;
    let files_raw = object
        .get("files")
        .and_then(Value::as_array)
        .ok_or_else(|| NixError::new("Release manifest files must be an array"))?;
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    for file in files_raw {
        let validated = validate_file(file)?;
        if !seen.insert(validated.path.clone()) {
            return Err(NixError::new(format!(
                "Release manifest contains a duplicate file: {}",
                validated.path
            )));
        }
        files.push(validated);
    }
    Ok(ReleaseManifest {
        schema_version: 1,
        name: "nix-ai-stack".to_string(),
        version: version.to_string(),
        generated_at: generated_at.to_string(),
        compatibility,
        files,
    })
}

fn validate_compatibility(value: Option<&Value>) -> Result<ReleaseCompatibility> {
    let Some(Value::Object(object)) = value else {
        return Err(NixError::new("Release manifest compatibility is invalid"));
    };
    let stack_state_schema = object.get("stackStateSchema").and_then(Value::as_u64);
    let config_file = object.get("configFile").and_then(Value::as_str);
    let runtime = object.get("runtime").and_then(Value::as_str);
    let platforms = object.get("platforms").and_then(Value::as_array);
    let agents = object.get("agents").and_then(Value::as_array);
    let valid = stack_state_schema == Some(1)
        && config_file == Some("config.json")
        && runtime == Some("rust-stable")
        && platforms.is_some_and(|items| items.iter().all(|item| item.as_str() == Some("windows")))
        && agents.is_some_and(|items| {
            items
                .iter()
                .all(|item| matches!(item.as_str(), Some("opencode") | Some("codex")))
        });
    if !valid {
        return Err(NixError::new("Release manifest compatibility is invalid"));
    }
    Ok(ReleaseCompatibility {
        stack_state_schema: 1,
        config_file: "config.json".to_string(),
        runtime: "rust-stable".to_string(),
        platforms: platforms
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        agents: agents
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
    })
}

fn validate_file(value: &Value) -> Result<ReleaseFile> {
    let object = value
        .as_object()
        .ok_or_else(|| NixError::new("Release manifest file entry must be an object"))?;
    let path = object
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| NixError::new("Release manifest file path must be a string"))?;
    let file_path = normalize_relative_path(path)?;
    let bytes = object.get("bytes").and_then(Value::as_u64).ok_or_else(|| {
        NixError::new(format!(
            "Release manifest byte count is invalid for {file_path}"
        ))
    })?;
    let sha_pattern = Regex::new(r"^[a-f0-9]{64}$").expect("valid sha regex");
    let sha256 = object
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|value| sha_pattern.is_match(value))
        .ok_or_else(|| {
            NixError::new(format!(
                "Release manifest checksum is invalid for {file_path}"
            ))
        })?;
    Ok(ReleaseFile {
        path: file_path,
        bytes,
        sha256: sha256.to_string(),
    })
}

pub fn normalize_relative_path(value: &str) -> Result<String> {
    let normalized = value.replace('\\', "/");
    let normalized = normalized
        .strip_prefix("./")
        .unwrap_or(&normalized)
        .to_string();
    let bad = normalized.is_empty()
        || normalized.starts_with('/')
        || normalized
            .as_bytes()
            .get(1)
            .is_some_and(|byte| *byte == b':')
        || normalized
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..");
    if bad {
        return Err(NixError::new(format!("Invalid release path: {value}")));
    }
    Ok(normalized)
}

fn shown_value(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(other) => other.to_string(),
        None => "undefined".to_string(),
    }
}
