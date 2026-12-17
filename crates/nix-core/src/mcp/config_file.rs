use std::path::Path;

use chrono::Utc;

use crate::error::{NixError, Result};
use crate::paths::{is_missing_error, Agent, Environment};

/// How many previous versions of one configuration file Nix keeps.
const BACKUP_RETENTION: usize = 10;

/// Raised when a configuration file cannot be rewritten safely.
///
/// An agent configuration is the only copy of settings Nix does not own, so a
/// corrupted file must stop the write instead of being silently extended.
pub fn config_corruption_error(file: &Path, evidence: &str) -> NixError {
    NixError::new(format!(
        "Refusing to modify {}: {evidence}. Restore a valid file before Nix touches it again.",
        file.display()
    ))
}

/// Reads a configuration file, refusing content that was damaged outside Nix.
pub fn read_configuration_file(file: &Path) -> Result<Option<String>> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if is_missing_error(&error) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    assert_rewritable(file, &bytes)?;
    String::from_utf8(bytes).map(Some).map_err(|_| {
        config_corruption_error(file, "the file contains bytes that are not valid UTF-8")
    })
}

/// Writes a configuration file after backing up the version it replaces.
///
/// The backup is written first and the new content replaces the old file
/// atomically, so an interrupted write can never leave a half-written config.
pub fn write_configuration_file(
    file: &Path,
    agent: Agent,
    text: &str,
    env: &Environment,
) -> Result<()> {
    let existing = read_configuration_file(file)?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if let Some(existing) = existing {
        if existing != text {
            backup_configuration_file(file, agent, &existing, env)?;
        }
    }
    let temporary = format!("{}.{}.nix-tmp", file.display(), std::process::id());
    std::fs::write(&temporary, text)?;
    if let Err(error) = std::fs::rename(&temporary, file) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(())
}

fn assert_rewritable(file: &Path, bytes: &[u8]) -> Result<()> {
    let nul_count = bytes.iter().filter(|byte| **byte == 0).count();
    if nul_count > 0 {
        return Err(config_corruption_error(
            file,
            &format!(
                "the file is {} bytes and {} of them are NUL bytes, so its contents were lost",
                bytes.len(),
                nul_count
            ),
        ));
    }
    if std::str::from_utf8(bytes).is_err() {
        return Err(config_corruption_error(
            file,
            "the file contains bytes that are not valid UTF-8",
        ));
    }
    Ok(())
}

fn backup_configuration_file(
    file: &Path,
    agent: Agent,
    content: &str,
    env: &Environment,
) -> Result<()> {
    let directory = env.backups_directory().join("config").join(agent.as_str());
    std::fs::create_dir_all(&directory)?;
    let name = file
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "config".to_string());
    let stamp = Utc::now().format("%Y-%m-%dT%H-%M-%S-%3fZ").to_string();
    std::fs::write(directory.join(format!("{name}.{stamp}.bak")), content)?;
    prune_backups(&directory, &name)?;
    Ok(())
}

fn prune_backups(directory: &Path, name: &str) -> Result<()> {
    let prefix = format!("{name}.");
    let mut backups: Vec<String> = std::fs::read_dir(directory)?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|entry| entry.starts_with(&prefix) && entry.ends_with(".bak"))
        .collect();
    backups.sort();
    backups.reverse();
    for stale in backups.into_iter().skip(BACKUP_RETENTION) {
        let _ = std::fs::remove_file(directory.join(stale));
    }
    Ok(())
}
