#![allow(dead_code)]

use std::path::PathBuf;
use std::process::{Command, Stdio};

use nix_core::paths::Environment;
use tempfile::TempDir;

pub struct Fixture {
    pub dir: TempDir,
    pub root: PathBuf,
    pub home: PathBuf,
    pub nix_home: PathBuf,
    pub config_home: PathBuf,
    pub appdata: PathBuf,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let base = dir.path();
        let root = base.join("project");
        let home = base.join("home");
        let nix_home = base.join("nixhome");
        let config_home = base.join("config");
        let appdata = base.join("appdata");
        for path in [&root, &home, &nix_home, &config_home, &appdata] {
            std::fs::create_dir_all(path).unwrap();
        }
        Self {
            dir,
            root,
            home,
            nix_home,
            config_home,
            appdata,
        }
    }

    pub fn apply_env(&self, command: &mut Command, extra: &[(&str, &str)]) {
        command
            .env("NIX_AI_HOME", &self.nix_home)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("XDG_CONFIG_HOME", &self.config_home)
            .env("APPDATA", &self.appdata)
            .env_remove("CODEX_HOME")
            .env("PATH", "")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in extra {
            command.env(key, value);
        }
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.run_with_env(args, &[])
    }

    pub fn run_with_env(&self, args: &[&str], extra: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nix-ai"));
        self.apply_env(&mut command, extra);
        command.args(args);
        let output = command.output().expect("run nix-ai");
        Output {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        }
    }

    pub fn opencode_config_dir(&self) -> PathBuf {
        self.config_home.join("opencode")
    }

    pub fn codex_home(&self) -> PathBuf {
        self.home.join(".codex")
    }

    pub fn codex_user_skills(&self) -> PathBuf {
        self.home.join(".agents").join("skills")
    }

    pub fn opencode_skills(&self) -> PathBuf {
        self.opencode_config_dir().join("skills")
    }

    pub fn opencode_commands(&self) -> PathBuf {
        self.opencode_config_dir().join("commands")
    }

    pub fn opencode_agents(&self) -> PathBuf {
        self.opencode_config_dir().join("agents")
    }

    pub fn codex_agents(&self) -> PathBuf {
        self.codex_home().join("agents")
    }

    pub fn stack_state_path(&self) -> PathBuf {
        self.nix_home.join("state.json")
    }

    pub fn config_path(&self) -> PathBuf {
        self.nix_home.join("config.json")
    }

    pub fn root_arg(&self) -> String {
        format!("--root={}", self.root.display())
    }

    pub fn environment(&self) -> Environment {
        let mut env = Environment::from_pairs([
            ("NIX_AI_HOME", self.nix_home.to_string_lossy().to_string()),
            ("HOME", self.home.to_string_lossy().to_string()),
            ("USERPROFILE", self.home.to_string_lossy().to_string()),
            (
                "XDG_CONFIG_HOME",
                self.config_home.to_string_lossy().to_string(),
            ),
            ("APPDATA", self.appdata.to_string_lossy().to_string()),
            ("PATH", String::new()),
        ]);
        env.remove("CODEX_HOME");
        env
    }

    pub fn environment_with(&self, pairs: &[(&str, &str)]) -> Environment {
        let mut env = self.environment();
        for (key, value) in pairs {
            env.set(*key, (*value).to_string());
        }
        env
    }

    pub fn write_detected_targets(&self) {
        write_file(&self.opencode_config_dir().join("opencode.json"), "{}\n");
        write_file(&self.codex_home().join("config.toml"), "");
    }
}

pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn write_file(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}
