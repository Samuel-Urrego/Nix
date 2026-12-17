use std::path::{Path, PathBuf};

use regex::Regex;

use crate::error::{NixError, Result};
use crate::paths::{absolute_path, Environment};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaffoldResult {
    pub target_path: String,
    pub files: Vec<String>,
}

/// Creates a project-authored skill under `skills/<id>` following
/// `agents/skill-style-guide.md`.
pub fn scaffold_project_skill(root: &Path, id: &str) -> Result<ScaffoldResult> {
    validate_id(id)?;
    let root = absolute_path(root);
    let target = root.join("skills").join(id);
    std::fs::create_dir_all(root.join("skills"))?;
    scaffold_at(&target, id)
}

/// Creates a user-scope skill under the selected agent's global skill directory.
pub fn scaffold_global_skill(
    env: &Environment,
    id: &str,
    agent: crate::paths::Agent,
) -> Result<ScaffoldResult> {
    validate_id(id)?;
    let target = env.global_skill_target_path(agent, id);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    scaffold_at(&target, id)
}

/// Creates a project-local skill for one agent target: `.opencode/skills/<id>`
/// or `.agents/skills/<id>`.
pub fn scaffold_project_agent_skill(
    root: &Path,
    id: &str,
    agent: crate::paths::Agent,
) -> Result<ScaffoldResult> {
    validate_id(id)?;
    let base = absolute_path(root);
    let target = match agent {
        crate::paths::Agent::OpenCode => base.join(".opencode").join("skills").join(id),
        crate::paths::Agent::Codex => base.join(".agents").join("skills").join(id),
    };
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::create_dir(&target) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(NixError::new(format!(
                "Skill already exists: {}",
                target.display()
            )))
        }
        Err(error) => return Err(error.into()),
    }

    let skill = format!(
        r#"---
name: {id}
description: "Trigger: work inside this project, project commands, project conventions. Load before domain work."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "0.1.0"
---

## Activation Contract

Load this skill whenever you work inside this project, before choosing a framework, a command, or a file layout.

## Project facts

Fill these in from the repository; they are what an agent gets wrong without reading them.

- Language and frameworks: _(fill in)_
- Package manager and install command: _(fill in)_
- Test command: _(fill in)_
- Build command: _(fill in)_
- Entry point and deployment target: _(fill in)_

## Conventions

- _(fill in: naming, folder layout, error handling, state management)_

## Gotchas

- _(fill in: commands that look right but are not, generated files, required env vars)_

## Verification

- Run the test command above and report the observed result.
- Run the build command above before claiming the change is complete.
"#
    );
    let skill_path = target.join("SKILL.md");
    let result = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&skill_path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, skill.as_bytes()));
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&target);
        return Err(error.into());
    }
    Ok(ScaffoldResult {
        target_path: target.to_string_lossy().to_string(),
        files: vec![skill_path.to_string_lossy().to_string()],
    })
}

fn validate_id(id: &str) -> Result<()> {
    let valid = Regex::new(r"^[a-z0-9][a-z0-9-]*$")
        .expect("valid id regex")
        .is_match(id);
    if !valid {
        return Err(NixError::new(format!(
            "Invalid skill id: {id}. Use lowercase letters, digits, and hyphens."
        )));
    }
    Ok(())
}

fn scaffold_at(target: &Path, id: &str) -> Result<ScaffoldResult> {
    match std::fs::create_dir(target) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(NixError::new(format!(
                "Skill already exists: {}",
                target.display()
            )))
        }
        Err(error) => return Err(error.into()),
    }

    let skill = format!(
        r#"---
name: {id}
description: "Trigger: {id} workflow, repeated {id} task, project convention. Execute one narrow repeatable workflow."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "0.1.0"
---

## Activation Contract

Use this skill when the task is a repeated, stable, {id}-specific workflow.

## Hard Rules

- Stay within one responsibility.
- Keep project artifacts in English unless explicitly requested otherwise.
- Move long examples or templates to `assets/` or `references/`.

## Decision Gates

| Situation | Action |
|-----------|--------|
| One-off task | Do not use this skill |
| Stable repeated task | Use or adapt this skill |
| Large mixed workflow | Split into smaller skills |

## Execution Steps

1. Confirm the task matches this skill's trigger.
2. Follow the project conventions for the workflow.
3. Produce the expected artifact or action.
4. Report what changed and what remains.

## Output Contract

Return:
- files created or modified,
- decisions taken,
- follow-up work if relevant.

## References

- `agents/skill-style-guide.md`
"#
    );

    let references = target.join("references");
    let assets = target.join("assets");
    let files = vec![
        target.join("SKILL.md"),
        references.join(".gitkeep"),
        assets.join(".gitkeep"),
    ];
    let result = (|| -> std::io::Result<()> {
        std::fs::create_dir(&references)?;
        std::fs::create_dir(&assets)?;
        let mut skill_file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&files[0])?;
        std::io::Write::write_all(&mut skill_file, skill.as_bytes())?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&files[1])?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&files[2])?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(target);
        return Err(error.into());
    }
    Ok(ScaffoldResult {
        target_path: target.to_string_lossy().to_string(),
        files: files
            .into_iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect(),
    })
}

pub fn target_parent(target: &Path) -> Option<PathBuf> {
    target.parent().map(Path::to_path_buf)
}
