#![allow(dead_code)]

use std::path::Path;
use std::path::PathBuf;

use nix_core::paths::Environment;
use tempfile::TempDir;

pub struct TestContext {
    pub dir: TempDir,
    pub env: Environment,
    pub root: PathBuf,
}

pub fn test_context() -> TestContext {
    let dir = tempfile::tempdir().expect("tempdir");
    let base = dir.path();
    let home = base.join("home");
    let config = base.join("config");
    let appdata = base.join("appdata");
    let nix_home = base.join("nixhome");
    let root = base.join("project");
    for path in [&home, &config, &appdata, &nix_home, &root] {
        std::fs::create_dir_all(path).expect("create test dir");
    }
    let mut env = Environment::from_pairs([
        ("NIX_AI_HOME", nix_home.to_string_lossy().to_string()),
        ("HOME", home.to_string_lossy().to_string()),
        ("USERPROFILE", home.to_string_lossy().to_string()),
        ("XDG_CONFIG_HOME", config.to_string_lossy().to_string()),
        ("APPDATA", appdata.to_string_lossy().to_string()),
        ("PATH", String::new()),
    ]);
    // Keep CODEX_HOME unset so it resolves under the test home.
    env.remove("CODEX_HOME");
    TestContext { dir, env, root }
}

pub fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent");
    }
    std::fs::write(path, content).expect("write file");
}

pub fn create_fake_command(env: &mut Environment, name: &str, version_output: &str) -> PathBuf {
    let base = env.home_directory().join("fake-bin");
    std::fs::create_dir_all(&base).expect("bin dir");
    let file_name = if cfg!(windows) {
        format!("{name}.cmd")
    } else {
        name.to_string()
    };
    let path = base.join(file_name);
    if cfg!(windows) {
        write_file(&path, &format!("@echo {version_output}\r\n"));
    } else {
        write_file(&path, &format!("#!/bin/sh\necho {version_output}\n"));
    }
    let existing = env.get("PATH").unwrap_or("").to_string();
    let separator = if cfg!(windows) { ";" } else { ":" };
    let new_path = if existing.is_empty() {
        base.to_string_lossy().to_string()
    } else {
        format!("{}{separator}{existing}", base.display())
    };
    env.set("PATH", new_path);
    path
}
