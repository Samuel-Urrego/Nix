use std::collections::BTreeMap;

use include_dir::{include_dir, Dir, DirEntry};

use crate::error::{NixError, Result};

/// Bundled skills compiled into the native binary so a globally installed
/// `nix-ai` can install them without depending on a repository checkout.
static SKILLS_DIR: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../skills");

pub fn embedded_skill_file(relative: &str) -> Option<&'static [u8]> {
    SKILLS_DIR.get_file(relative).map(|file| file.contents())
}

pub fn read_embedded_skill_dir(relative: &str) -> Result<BTreeMap<String, Vec<u8>>> {
    let dir = if relative.is_empty() {
        &SKILLS_DIR
    } else {
        SKILLS_DIR.get_dir(relative).ok_or_else(|| {
            NixError::new(format!("Bundled skill directory is missing: {relative}"))
        })?
    };
    let mut files = BTreeMap::new();
    collect_embedded(dir, "", &mut files)?;
    if !files.contains_key("SKILL.md") {
        return Err(NixError::new(format!(
            "Bundled skill source is missing SKILL.md: {relative}"
        )));
    }
    Ok(files)
}

fn collect_embedded(
    dir: &Dir<'static>,
    prefix: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    for entry in dir.entries() {
        match entry {
            DirEntry::Dir(sub) => {
                let name = sub
                    .path()
                    .file_name()
                    .map(|value| value.to_string_lossy().to_string())
                    .unwrap_or_default();
                let relative = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}/{name}")
                };
                collect_embedded(sub, &relative, files)?;
            }
            DirEntry::File(file) => {
                let name = file
                    .path()
                    .file_name()
                    .map(|value| value.to_string_lossy().to_string())
                    .unwrap_or_default();
                let relative = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}/{name}")
                };
                files.insert(relative, file.contents().to_vec());
            }
        }
    }
    Ok(())
}

/// Security hook runtime files are Node.js modules because the supported
/// agents execute their hooks as JavaScript. They are embedded verbatim so the
/// installer writes the same self-contained assets it did before the Rust port.
pub static SECURITY_HOOK_FILES: &[(&str, &str)] = &[
    (
        "security-policy.js",
        include_str!("../assets/security/security-policy.js"),
    ),
    (
        "codex-hook-adapter.js",
        include_str!("../assets/security/codex-hook-adapter.js"),
    ),
    (
        "opencode-v1-hook-adapter.js",
        include_str!("../assets/security/opencode-v1-hook-adapter.js"),
    ),
    (
        "opencode-v2-hook-adapter.js",
        include_str!("../assets/security/opencode-v2-hook-adapter.js"),
    ),
    (
        "codex-hook-runtime.js",
        include_str!("../assets/security/codex-hook-runtime.js"),
    ),
    (
        "opencode-plugin.js",
        include_str!("../assets/security/opencode-plugin.js"),
    ),
];

pub fn security_hook_asset(name: &str) -> Option<&'static str> {
    SECURITY_HOOK_FILES
        .iter()
        .find(|(file_name, _)| *file_name == name)
        .map(|(_, contents)| *contents)
}
