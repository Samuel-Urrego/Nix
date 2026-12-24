mod support;

use support::{write_file, Fixture};

#[test]
fn version_help_and_unknown_command() {
    let fixture = Fixture::new();
    for args in [vec!["--version"], vec!["-v"], vec!["version"]] {
        let output = fixture.run(&args);
        assert_eq!(output.code, 0);
        assert_eq!(output.stdout.trim(), "0.3.0");
    }
    let help = fixture.run(&["help"]);
    assert_eq!(help.code, 0);
    assert!(help
        .stdout
        .contains("component        Preview/manage a global component"));
    assert!(help.stdout.contains("--yes"));
    assert!(help.stdout.contains("workflow:commands"));
    assert!(help.stdout.contains("skill:adopt"));
    assert!(help.stdout.contains("security:hooks"));
    let unknown = fixture.run(&["does-not-exist"]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("Unknown command: does-not-exist"));
    assert!(unknown.stdout.contains("Nix AI CLI"));
}

#[test]
fn noninteractive_tui_reports_requirement() {
    let fixture = Fixture::new();
    let output = fixture.run(&[]);
    assert_eq!(output.code, 1);
    assert!(output
        .stdout
        .contains("The nix-ai TUI requires an interactive terminal."));
}

#[test]
fn doctor_config_init_reviewers_and_architecture() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let output = fixture.run(&["doctor", &root]);
    assert_eq!(output.code, 0, "stderr: {}", output.stderr);
    assert!(output.stdout.contains("Nix doctor"));
    assert!(output.stdout.contains("Config source: default"));
    assert!(output.stdout.contains("Built-in reviewers: 5"));
    assert!(output.stdout.contains("Stack domains: 5"));
    assert!(output.stdout.contains(
        "Release compatibility: state schema 1, config config.json, runtime rust-stable"
    ));
    assert!(output.stdout.contains("Status: bootstrap-ready"));

    let init = fixture.run(&["config:init", &root]);
    assert_eq!(init.code, 0);
    assert!(init.stdout.contains("Nix global config initialized"));
    assert!(fixture.config_path().exists());
    let config = std::fs::read_to_string(fixture.config_path()).unwrap();
    assert!(config.contains("\"projectName\""));
    assert!(config.contains("\"preferredTestRoot\": \"tests\""));

    let list = fixture.run(&["reviewers:list", &root]);
    assert_eq!(list.code, 0);
    assert!(list
        .stdout
        .contains("Architecture Selector Reviewer [Architecture]"));
    assert!(list.stdout.contains("id: fastapi-backend"));
    assert!(list.stdout.contains("Sources: builtin"));

    write_file(
        &fixture.root.join("pyproject.toml"),
        "dependencies = [\"fastapi\"]\n",
    );
    let run = fixture.run(&["reviewers:run", &root]);
    assert_eq!(run.code, 0);
    assert!(run.stdout.contains("Reviewer run"));
    assert!(run.stdout.contains("- FastAPI Backend Reviewer"));
    assert!(run.stdout.contains("[warning]"));

    let arch = fixture.run(&["arch:select", "--type=mcp", "--complexity=low"]);
    assert_eq!(arch.code, 0);
    assert!(arch.stdout.contains("- Simple Modular Application"));
    assert!(arch.stdout.contains("- Layered Architecture"));
    assert!(arch.stdout.contains("Project type: mcp"));
}

#[test]
fn component_lifecycle_cli_requires_confirmation_and_manages_backups() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let preview = fixture.run(&[
        "component",
        "--action=preview",
        "--component=skill.nix-core",
        &root,
    ]);
    assert_eq!(preview.code, 0);
    assert!(preview.stdout.contains("Would install Nix Core"));
    assert!(!fixture.codex_user_skills().join("nix-core").exists());

    let denied = fixture.run(&[
        "component",
        "--action=install",
        "--component=skill.nix-core",
        &root,
    ]);
    assert_eq!(denied.code, 1);
    assert!(denied.stderr.contains("--yes"));

    let install = fixture.run(&[
        "component",
        "--action=install",
        "--component=skill.nix-core",
        "--yes",
        &root,
    ]);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(install.stdout.contains("Installed Nix Core"));
    let target = fixture.codex_user_skills().join("nix-core");
    assert!(target.join("SKILL.md").exists());

    let already = fixture.run(&[
        "component",
        "--action=install",
        "--component=skill.nix-core",
        "--yes",
        &root,
    ]);
    assert_eq!(already.code, 0);
    assert!(already.stdout.contains("already-current Nix Core"));

    let backup = fixture.run(&[
        "component",
        "--action=backup",
        "--component=skill.nix-core",
        "--yes",
        &root,
    ]);
    assert_eq!(backup.code, 0);
    assert!(backup.stdout.contains("Backup:"));
    let listed = fixture.run(&[
        "component",
        "--action=list-backups",
        "--component=skill.nix-core",
        &root,
    ]);
    assert_eq!(listed.code, 0);
    let backup_id = listed
        .stdout
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();

    let uninstall = fixture.run(&[
        "component",
        "--action=uninstall",
        "--component=skill.nix-core",
        "--yes",
        &root,
    ]);
    assert_eq!(uninstall.code, 0);
    assert!(uninstall.stdout.contains("uninstalled Nix Core"));
    assert!(!target.exists());

    let restore = fixture.run(&[
        "component",
        "--action=restore",
        "--component=skill.nix-core",
        &format!("--backup={backup_id}"),
        "--yes",
        &root,
    ]);
    assert_eq!(restore.code, 0, "stderr: {}", restore.stderr);
    assert!(restore.stdout.contains("restored Nix Core"));
    assert!(target.join("SKILL.md").exists());

    let invalid = fixture.run(&["component", "--action=explode", &root]);
    assert_eq!(invalid.code, 1);
    assert!(invalid
        .stderr
        .contains("Unsupported component action: explode"));
}

#[test]
fn skill_cli_lists_previews_installs_from_source_and_removes() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let list = fixture.run(&["skill:list"]);
    assert_eq!(list.code, 0);
    assert!(list.stdout.contains("- brag — Brag"));
    assert!(list.stdout.contains("- agent-browser — Agent Browser"));
    assert_eq!(
        list.stdout.matches("\n- ").count() + list.stdout.starts_with("- ") as usize,
        51
    );
    assert!(list.stdout.contains(
        "https://github.com/latent-spaces/brag@069432cac935ed1895859df201c31436c07fb74e"
    ));

    let preview = fixture.run(&[
        "skill:preview",
        "--id=python-fastapi",
        "--agent=codex",
        &root,
    ]);
    assert_eq!(preview.code, 0);
    assert!(preview.stdout.contains("Action: install"));
    assert!(preview.stdout.contains("Scope: global"));
    assert!(!fixture.codex_user_skills().join("python-fastapi").exists());

    let source = fixture.root.join("local-source");
    write_file(
        &source.join("SKILL.md"),
        "---\nname: python-fastapi\n---\nlocal skill\n",
    );
    write_file(&source.join("LICENSE"), "Apache-2.0\n");
    let source_arg = format!("--source={}", source.display());
    let install = fixture.run(&[
        "skill:install",
        "--id=python-fastapi",
        "--agent=codex",
        &source_arg,
        "--yes",
        &root,
    ]);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(install.stdout.contains("Installed: python-fastapi [codex]"));
    let target = fixture.codex_user_skills().join("python-fastapi");
    assert!(target.join("SKILL.md").exists());
    assert!(target.join("LICENSE").exists());

    let status = fixture.run(&["skill:status", &root]);
    assert!(status.stdout.contains("- python-fastapi [codex]: current"));
    let adopt_preview =
        fixture.run(&["skill:adopt", "--id=python-fastapi", "--agent=codex", &root]);
    assert_eq!(adopt_preview.code, 0);
    assert!(adopt_preview.stdout.contains("Adoption: already-managed"));

    let remove = fixture.run(&[
        "skill:remove",
        "--id=python-fastapi",
        "--agent=codex",
        "--yes",
        &root,
    ]);
    assert_eq!(remove.code, 0);
    assert!(remove
        .stdout
        .contains("Removed Nix-managed skill python-fastapi [codex]"));
    assert!(!target.exists());

    let missing = fixture.run(&[
        "skill:preview",
        "--id=unknown-skill",
        "--agent=codex",
        &root,
    ]);
    assert_eq!(missing.code, 1);
    assert!(missing.stderr.contains("Unknown skill: unknown-skill."));
    let bad_agent = fixture.run(&["skill:preview", "--id=brag", "--agent=bad", &root]);
    assert_eq!(bad_agent.code, 1);
    assert!(bad_agent
        .stderr
        .contains("Provide --agent=opencode or --agent=codex."));
}

#[test]
fn mcp_cli_lists_previews_requires_confirmation_and_prerequisites() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let list = fixture.run(&["mcp:list"]);
    assert_eq!(list.code, 0);
    assert!(list.stdout.contains("- playwright — Playwright MCP"));
    assert!(list.stdout.contains("- agent-browser — Agent Browser MCP"));
    assert!(list.stdout.contains("credentials: none required"));
    assert_eq!(
        list.stdout.matches("\n- ").count() + list.stdout.starts_with("- ") as usize,
        6
    );

    let preview = fixture.run(&["mcp:preview", "--id=playwright", "--agent=opencode", &root]);
    assert_eq!(preview.code, 0);
    assert!(preview.stdout.contains("MCP preview: playwright"));
    assert!(preview.stdout.contains("Scope: global"));
    assert!(preview.stdout.contains("Action: install"));
    assert!(!fixture.opencode_config_dir().join("opencode.json").exists());

    let denied = fixture.run(&["mcp:install", "--id=playwright", "--agent=opencode", &root]);
    assert_eq!(denied.code, 1);
    assert!(denied.stderr.contains("--yes"));

    let missing = fixture.run(&[
        "mcp:install",
        "--id=codegraph",
        "--agent=opencode",
        "--yes",
        &root,
    ]);
    assert_eq!(missing.code, 1);
    assert!(missing.stderr.contains("Missing prerequisite"));

    write_file(
        &fixture
            .root
            .join("node_modules")
            .join("@astudioplus")
            .join("codegraph-mcp")
            .join("bin")
            .join("codegraph-mcp.js"),
        "#!/usr/bin/env node\n",
    );
    let install = fixture.run(&[
        "mcp:install",
        "--id=codegraph",
        "--agent=opencode",
        "--yes",
        &root,
    ]);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(install.stdout.contains("Installed: codegraph [opencode]"));
    let status = fixture.run(&["mcp:status", &root]);
    assert!(status.stdout.contains("- codegraph [opencode]: current"));
    let remove = fixture.run(&[
        "mcp:remove",
        "--id=codegraph",
        "--agent=opencode",
        "--yes",
        &root,
    ]);
    assert_eq!(remove.code, 0);
    assert!(remove
        .stdout
        .contains("Removed Nix-managed MCP server codegraph [opencode]"));
    let status = fixture.run(&["mcp:status", &root]);
    assert!(status.stdout.contains("- codegraph [opencode]: absent"));

    let unknown = fixture.run(&["mcp:preview", "--id=nope", "--agent=opencode", &root]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("Unknown MCP integration: nope."));
}

#[test]
fn workflow_cli_configures_starts_advances_resumes_and_skips() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let denied = fixture.run(&["workflow:configure", "--sdd=on", "--tdd=on", &root]);
    assert_eq!(denied.code, 1);
    assert!(denied.stderr.contains("--yes"));
    let configure = fixture.run(&["workflow:configure", "--sdd=on", "--tdd=on", "--yes"]);
    assert_eq!(configure.code, 0, "stderr: {}", configure.stderr);
    assert!(configure.stdout.contains("SDD: enabled"));
    assert!(fixture.stack_state_path().exists());

    let status = fixture.run(&["workflow:status", &root]);
    assert_eq!(status.code, 0);
    assert!(status.stdout.contains("No active workflows."));

    let commands = fixture.run(&["workflow:commands", "--json"]);
    assert_eq!(commands.code, 0);
    let parsed: serde_json::Value = serde_json::from_str(&commands.stdout).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 7);

    let start = fixture.run(&[
        "workflow:start",
        "--kind=sdd",
        "--title=Guided onboarding",
        "--yes",
        &root,
    ]);
    assert_eq!(start.code, 0, "stderr: {}", start.stderr);
    assert!(start
        .stdout
        .contains("Started SDD workflow: Guided onboarding"));
    let id = start
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("ID: "))
        .unwrap()
        .trim()
        .to_string();

    let missing_evidence =
        fixture.run(&["workflow:advance", &format!("--id={id}"), "--yes", &root]);
    assert_eq!(missing_evidence.code, 1);
    assert!(missing_evidence.stderr.contains("Evidence is required"));
    let advance = fixture.run(&[
        "workflow:advance",
        &format!("--id={id}"),
        "--evidence=problem recorded",
        "--yes",
        &root,
    ]);
    assert_eq!(advance.code, 0, "stderr: {}", advance.stderr);
    assert!(advance.stdout.contains("Current step: clarification"));
    let status = fixture.run(&["workflow:status", &root]);
    assert!(status.stdout.contains("Active workflows: 1"));
    let resume = fixture.run(&["workflow:resume", &format!("--id={id}"), &root]);
    assert_eq!(resume.code, 0);
    assert!(resume.stdout.contains("Completed steps: idea (done)"));
    assert!(resume.stdout.contains("Current step: clarification."));

    // TDD skip requires a reason for RED only.
    let tdd = fixture.run(&[
        "workflow:start",
        "--kind=tdd",
        "--title=Refactor parser",
        "--yes",
        &root,
    ]);
    let tdd_id = tdd
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("ID: "))
        .unwrap()
        .trim()
        .to_string();
    let skip_red = fixture.run(&[
        "workflow:skip",
        &format!("--id={tdd_id}"),
        "--reason=docs only",
        "--yes",
        &root,
    ]);
    assert_eq!(skip_red.code, 1);
    assert!(skip_red
        .stderr
        .contains("Only the TDD RED step can be skipped"));
    let advance = fixture.run(&[
        "workflow:advance",
        &format!("--id={tdd_id}"),
        "--evidence=test identified",
        "--yes",
        &root,
    ]);
    assert_eq!(advance.code, 0);
    let skip = fixture.run(&[
        "workflow:skip",
        &format!("--id={tdd_id}"),
        "--reason=docs only",
        "--yes",
        &root,
    ]);
    assert_eq!(skip.code, 0, "stderr: {}", skip.stderr);
    assert!(skip.stdout.contains("- red: skipped — docs only"));
}

#[test]
fn workflow_cli_commands_and_agent_command_install_remove() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let disabled = fixture.run(&[
        "workflow:command",
        "--id=new-feat",
        "--title=New",
        "--yes",
        &root,
    ]);
    assert_eq!(disabled.code, 1);
    assert!(disabled.stderr.contains("unavailable"));
    let _ = fixture.run(&["workflow:configure", "--sdd=on", "--tdd=on", "--yes"]);
    // Also select/install both agent components through the advanced state contract.
    let state_path = fixture.stack_state_path();
    let mut state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&state_path).unwrap()).unwrap();
    state["selectedComponents"] = serde_json::json!([
        "agent.opencode",
        "agent.codex",
        "workflow.sdd",
        "workflow.tdd"
    ]);
    state["agentTargets"] = serde_json::json!(["opencode", "codex"]);
    write_file(&state_path, &serde_json::to_string_pretty(&state).unwrap());

    let project_command = fixture.run(&["workflow:command", "--id=new-project", "--yes", &root]);
    assert_eq!(
        project_command.code, 0,
        "stderr: {}",
        project_command.stderr
    );
    assert!(project_command
        .stdout
        .contains("Command /new-project is ready."));
    assert!(project_command.stdout.contains("# /new-project"));
    let missing_title = fixture.run(&["workflow:command", "--id=new-feat", "--yes", &root]);
    assert_eq!(missing_title.code, 1);
    assert!(missing_title
        .stderr
        .contains("Provide --title=\"...\" for new-feat."));
    let run = fixture.run(&[
        "workflow:command",
        "--id=new-feat",
        "--title=Guided onboarding",
        "--yes",
        &root,
    ]);
    assert_eq!(run.code, 0, "stderr: {}", run.stderr);
    assert!(run
        .stdout
        .contains("Started SDD workflow: Guided onboarding"));
    let unknown = fixture.run(&["workflow:command", "--id=unknown", "--yes", &root]);
    assert_eq!(unknown.code, 1);
    assert!(unknown
        .stderr
        .contains("Provide a known workflow command id"));

    let denied_install = fixture.run(&["workflow:install-commands", "--agent=opencode", &root]);
    assert_eq!(denied_install.code, 1);
    assert!(denied_install.stderr.contains("--yes"));
    let install = fixture.run(&[
        "workflow:install-commands",
        "--agent=opencode",
        "--yes",
        &root,
    ]);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(install
        .stdout
        .contains("Installed workflow commands for opencode."));
    assert!(fixture.opencode_commands().join("new-feat.md").exists());
    assert!(fixture.opencode_commands().join("new-project.md").exists());
    let remove = fixture.run(&[
        "workflow:install-commands",
        "--agent=opencode",
        "--remove",
        "--yes",
        &root,
    ]);
    assert_eq!(remove.code, 0);
    assert!(remove
        .stdout
        .contains("Removed workflow commands for opencode."));
    assert!(!fixture.opencode_commands().join("new-feat.md").exists());
    let bad_agent = fixture.run(&["workflow:install-commands", "--agent=bad", "--yes", &root]);
    assert_eq!(bad_agent.code, 1);
    assert!(bad_agent
        .stderr
        .contains("Provide --agent=opencode or --agent=codex."));
}

#[test]
fn security_hooks_cli_previews_installs_status_and_uninstalls() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let preview = fixture.run(&["security:hooks", "--action=preview", &root]);
    assert_eq!(preview.code, 0);
    assert!(preview.stdout.contains("Security hooks: install"));
    assert!(preview
        .stdout
        .contains("Shells: PowerShell, cmd.exe, Git Bash/MSYS"));
    let status = fixture.run(&["security:hooks", "--action=status", &root]);
    assert_eq!(status.code, 0);
    assert!(status.stdout.contains("Codex: disabled"));
    assert!(status.stdout.contains("OpenCode V1/V2: disabled"));

    let denied = fixture.run(&["security:hooks", "--action=install", &root]);
    assert_eq!(denied.code, 1);
    assert!(denied.stderr.contains("--yes"));
    let install = fixture.run(&["security:hooks", "--action=install", "--yes", &root]);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(install.stdout.contains("Result: installed"));
    let status = fixture.run(&["security:hooks", "--action=status", &root]);
    assert!(status.stdout.contains("Codex: enabled"));
    assert!(status.stdout.contains("OpenCode V1/V2: enabled"));
    assert!(fixture.codex_home().join("hooks.json").exists());
    assert!(fixture
        .codex_home()
        .join("hooks")
        .join("nix-ai-security")
        .join("security-policy.js")
        .exists());
    assert!(fixture
        .opencode_config_dir()
        .join("plugins")
        .join("nix-ai-security")
        .join("opencode-plugin.js")
        .exists());

    let uninstall_denied = fixture.run(&["security:hooks", "--action=uninstall", &root]);
    assert_eq!(uninstall_denied.code, 1);
    let uninstall = fixture.run(&["security:hooks", "--action=uninstall", "--yes", &root]);
    assert_eq!(uninstall.code, 0);
    assert!(uninstall
        .stdout
        .contains("Removed Nix-owned global security hooks"));
    let status = fixture.run(&["security:hooks", "--action=status", &root]);
    assert!(status.stdout.contains("Codex: disabled"));
    let bad = fixture.run(&["security:hooks", "--action=explode", &root]);
    assert_eq!(bad.code, 1);
    assert!(bad
        .stderr
        .contains("Unsupported security hook action: explode"));
}

#[test]
fn agent_cli_manages_specialists_and_scaffolds_project_agents() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let list = fixture.run(&["agent:list"]);
    assert_eq!(list.code, 0);
    assert_eq!(list.stdout.matches("  [").count(), 28);
    assert!(list
        .stdout
        .contains("rust-specialist  Rust Specialist  [opencode, codex]"));
    let status = fixture.run(&["agent:status", &root]);
    assert!(status.stdout.contains("rust-specialist (codex): absent"));

    let preview = fixture.run(&[
        "agent:preview",
        "--id=rust-specialist",
        "--agent=codex",
        &root,
    ]);
    assert_eq!(preview.code, 0);
    assert!(preview.stdout.contains("Specialist agent: install"));
    let target = fixture.codex_agents().join("rust-specialist.toml");
    assert!(!target.exists());
    let denied = fixture.run(&[
        "agent:install",
        "--id=rust-specialist",
        "--agent=codex",
        &root,
    ]);
    assert_eq!(denied.code, 1);
    assert!(denied.stderr.contains("--yes"));
    let install = fixture.run(&[
        "agent:install",
        "--id=rust-specialist",
        "--agent=codex",
        "--yes",
        &root,
    ]);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(install.stdout.contains("Result: installed"));
    assert!(target.exists());
    let update_denied = fixture.run(&[
        "agent:update",
        "--id=rust-specialist",
        "--agent=codex",
        &root,
    ]);
    assert_eq!(update_denied.code, 1);
    let update = fixture.run(&[
        "agent:update",
        "--id=rust-specialist",
        "--agent=codex",
        "--yes",
        &root,
    ]);
    assert_eq!(update.code, 0, "stderr: {}", update.stderr);
    assert!(update.stdout.contains("Result: updated"));
    assert!(update.stdout.contains("Backup:"));
    let remove_denied = fixture.run(&[
        "agent:remove",
        "--id=rust-specialist",
        "--agent=codex",
        &root,
    ]);
    assert_eq!(remove_denied.code, 1);
    let remove = fixture.run(&[
        "agent:remove",
        "--id=rust-specialist",
        "--agent=codex",
        "--yes",
        &root,
    ]);
    assert_eq!(remove.code, 0);
    assert!(remove.stdout.contains("Result: removed"));
    assert!(!target.exists());
    let bad_target = fixture.run(&[
        "agent:preview",
        "--id=rust-specialist",
        "--agent=bad",
        &root,
    ]);
    assert_eq!(bad_target.code, 1);
    assert!(bad_target.stderr.contains("Unknown agent target: bad"));

    let new_skill = fixture.run(&[
        "skill:new",
        "--id=proj-skill",
        "--scope=project",
        "--agent=opencode",
        &root,
    ]);
    assert_eq!(new_skill.code, 0, "stderr: {}", new_skill.stderr);
    assert!(fixture
        .root
        .join(".opencode")
        .join("skills")
        .join("proj-skill")
        .join("SKILL.md")
        .exists());
    let new_global_skill = fixture.run(&["skill:new", "--id=global-skill", "--agent=codex"]);
    assert_eq!(new_global_skill.code, 0);
    assert!(fixture
        .codex_user_skills()
        .join("global-skill")
        .join("references")
        .exists());
    let new_agent = fixture.run(&["agent:new", "--id=proj-agent", "--target=codex", &root]);
    assert_eq!(new_agent.code, 0, "stderr: {}", new_agent.stderr);
    assert!(fixture
        .root
        .join(".codex")
        .join("agents")
        .join("proj-agent.toml")
        .exists());
    let bad_new_agent = fixture.run(&["agent:new", "--id=proj-agent", "--target=bad", &root]);
    assert_eq!(bad_new_agent.code, 1);
    assert!(bad_new_agent.stderr.contains("Unknown --target=bad"));
}

#[test]
fn release_cli_builds_and_verifies_manifest() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let dist = fixture.root.join("dist");
    write_file(&dist.join("a.txt"), "alpha");
    write_file(&dist.join("nested").join("b.txt"), "bravo");
    let manifest = fixture.run(&["release:manifest", &root]);
    assert_eq!(manifest.code, 0, "stderr: {}", manifest.stderr);
    assert!(manifest.stdout.contains("Release manifest:"));
    assert!(manifest.stdout.contains("Files: 2"));
    let manifest_file = dist.join("release-manifest.json");
    assert!(manifest_file.exists());
    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest_file).unwrap()).unwrap();
    assert_eq!(parsed["name"], serde_json::json!("nix-ai-stack"));
    assert_eq!(
        parsed["compatibility"]["runtime"],
        serde_json::json!("rust-stable")
    );

    let json_only = fixture.run(&["release:manifest", "--json", &root]);
    assert_eq!(json_only.code, 0);
    let json_parsed: serde_json::Value = serde_json::from_str(&json_only.stdout).unwrap();
    assert_eq!(json_parsed["files"].as_array().unwrap().len(), 2);

    let verify = fixture.run(&["release:verify", &root]);
    assert_eq!(verify.code, 0, "stderr: {}", verify.stderr);
    assert!(verify.stdout.contains("Release manifest verified."));
    let verify_json = fixture.run(&["release:verify", "--json", &root]);
    assert_eq!(verify_json.code, 0);
    assert!(verify_json.stdout.contains("\"ok\": true"));

    write_file(&dist.join("a.txt"), "changed");
    let failed = fixture.run(&["release:verify", &root]);
    assert_eq!(failed.code, 1);
    assert!(failed.stderr.contains("Release verification failed."));
    assert!(failed.stderr.contains("modified: a.txt"));
    assert!(!failed.stderr.contains("extra: release-manifest.json"));
}

#[test]
fn upgrade_cli_runs_configured_command_and_reports_missing_updater() {
    let fixture = Fixture::new();
    let missing = fixture.run(&["upgrade"]);
    assert_eq!(missing.code, 1);
    assert!(missing
        .stdout
        .contains("Upgrading nix-ai-stack to the latest published version."));
    assert!(missing.stderr.contains("Upgrade failed with exit code 1."));
    let custom = fixture.run_with_env(&["upgrade"], &[("NIX_AI_UPGRADE_COMMAND", "exit 0")]);
    assert_eq!(custom.code, 0, "stderr: {}", custom.stderr);
    assert!(custom.stdout.contains("Command: exit 0"));
    assert!(custom
        .stdout
        .contains("Upgrade finished. Confirm it with: nix-ai --version"));
}

#[test]
fn phoenix_status_and_doctor_report_host_detection_read_only() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let empty = fixture.run(&["phoenix:status", &root]);
    assert_eq!(empty.code, 0);
    assert!(empty.stdout.contains("Detected: no"));
    assert!(!fixture.run(&["doctor", &root]).stdout.contains("Phoenix:"));

    write_file(
        &fixture.root.join(".phoenix").join("tasks.md"),
        "# Tareas\n",
    );
    write_file(&fixture.root.join(".phoenix").join("notes.md"), "scratch\n");
    write_file(
        &fixture.root.join("phoenix-settings.json"),
        "{\"run\":[]}\n",
    );
    write_file(
        &fixture.root.join("opencode.json"),
        r#"{"mcp":{"phoenix-tasks":{"type":"local","command":["node","mcp-tasks.mjs"]}}}"#,
    );
    let status = fixture.run(&["phoenix:status", &root]);
    assert_eq!(status.code, 0);
    assert!(status.stdout.contains("Detected: yes"));
    assert!(status.stdout.contains("Tasks board: .phoenix/tasks.md"));
    assert!(status
        .stdout
        .contains("MCP: phoenix-tasks=registered, phoenix-debug=absent"));
    let json_out = fixture.run(&["phoenix:status", &root, "--json"]);
    assert_eq!(json_out.code, 0);
    let parsed: serde_json::Value = serde_json::from_str(&json_out.stdout).unwrap();
    assert_eq!(parsed["present"], serde_json::json!(true));
    assert_eq!(parsed["mcpTasksRegistered"], serde_json::json!(true));
    let doctor = fixture.run(&["doctor", &root]);
    assert_eq!(doctor.code, 0);
    assert!(doctor.stdout.contains("Phoenix: detected"));
    assert!(doctor
        .stdout
        .contains("Run settings: phoenix-settings.json"));
}

#[test]
fn skill_profiles_cli_lists_and_installs_bundled_profile() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let profiles = fixture.run(&["skill:profiles"]);
    assert_eq!(profiles.code, 0);
    assert!(profiles.stdout.contains("- stack — Recommended stack"));
    assert!(profiles.stdout.contains("- workflow — Delivery workflow"));
    assert!(profiles.stdout.contains("- phoenix — Phoenix host"));

    let denied = fixture.run(&["skill:profile", "--name=phoenix", "--agent=codex", &root]);
    assert_eq!(denied.code, 1);
    assert!(denied.stderr.contains("--yes"));
    let preview = fixture.run(&[
        "skill:profile",
        "--name=phoenix",
        "--agent=codex",
        &root,
        "--preview",
    ]);
    assert_eq!(preview.code, 0);
    assert!(preview.stdout.contains("- phoenix: install"));
    assert!(!fixture.codex_user_skills().join("phoenix").exists());
    let install = fixture.run(&[
        "skill:profile",
        "--name=phoenix",
        "--agent=codex",
        &root,
        "--yes",
    ]);
    assert_eq!(install.code, 0, "stderr: {}", install.stderr);
    assert!(install
        .stdout
        .contains("Installed/updated: 1; already-current: 0"));
    assert!(fixture
        .codex_user_skills()
        .join("phoenix")
        .join("SKILL.md")
        .exists());
    let again = fixture.run(&[
        "skill:profile",
        "--name=phoenix",
        "--agent=codex",
        &root,
        "--yes",
    ]);
    assert_eq!(again.code, 0);
    assert!(again.stdout.contains("already-current: 1"));
    let unknown = fixture.run(&[
        "skill:profile",
        "--name=nope",
        "--agent=codex",
        &root,
        "--yes",
    ]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("Unknown skill profile: nope"));
}

#[test]
fn review_cli_runs_bounded_transaction_and_reports_json() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let started = fixture.run(&[
        "review:start",
        "--title=Harden CLI contract",
        &root,
        "--yes",
    ]);
    assert_eq!(started.code, 0, "stderr: {}", started.stderr);
    let id = started
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("Started review: "))
        .unwrap()
        .trim()
        .to_string();
    assert!(started.stdout.contains("Next: freeze-candidate"));
    let denied = fixture.run(&[
        "review:freeze",
        &format!("--id={id}"),
        "--lineage=main",
        "--revision=abc",
        "--target=t",
        &root,
    ]);
    assert_eq!(denied.code, 1);
    assert!(denied.stderr.contains("--yes"));

    let frozen = fixture.run(&[
        "review:freeze",
        &format!("--id={id}"),
        "--lineage=main",
        "--revision=abc123",
        "--target=nix-core",
        &root,
        "--yes",
    ]);
    assert_eq!(frozen.code, 0, "stderr: {}", frozen.stderr);
    let assessed = fixture.run(&[
        "review:assess",
        &format!("--id={id}"),
        "--tier=high",
        "--items=3,6",
        "--lenses=risk,readability",
        "--reason=public contract",
        &root,
        "--yes",
    ]);
    assert_eq!(assessed.code, 0, "stderr: {}", assessed.stderr);
    let finding = fixture.run(&[
        "review:finding",
        &format!("--id={id}"),
        "--severity=critical",
        "--lens=risk",
        "--location=src/cli.rs:10",
        "--claim=unvalidated path accepted",
        "--evidence-class=deterministic",
        &root,
        "--yes",
    ]);
    assert_eq!(finding.code, 0, "stderr: {}", finding.stderr);
    assert!(finding.stdout.contains("Recorded finding: F1"));
    assert!(finding.stdout.contains("Next: apply-correction"));
    let corrected = fixture.run(&[
        "review:correct",
        &format!("--id={id}"),
        "--summary=validate path",
        &root,
        "--yes",
    ]);
    assert_eq!(corrected.code, 0, "stderr: {}", corrected.stderr);
    assert!(corrected.stdout.contains("Next: validate-correction"));
    let validated = fixture.run(&[
        "review:validate",
        &format!("--id={id}"),
        "--finding=F1",
        "--verified=yes",
        "--evidence=guard test passes",
        &root,
        "--yes",
    ]);
    assert_eq!(validated.code, 0, "stderr: {}", validated.stderr);
    assert!(validated.stdout.contains("Next: acknowledge"));
    let ack = fixture.run(&["review:ack", &format!("--id={id}"), &root, "--yes"]);
    assert_eq!(ack.code, 0, "stderr: {}", ack.stderr);
    assert!(ack.stdout.contains("Review acknowledged:"));
    assert!(ack.stdout.contains("Acknowledgement: "));
    let status = fixture.run(&["review:status", &format!("--id={id}"), &root, "--json"]);
    assert_eq!(status.code, 0);
    let parsed: serde_json::Value = serde_json::from_str(&status.stdout).unwrap();
    assert_eq!(parsed["state"], serde_json::json!("ready"));
    assert_eq!(parsed["nextStep"], serde_json::json!("complete"));
    assert_eq!(
        parsed["findings"][0]["severity"],
        serde_json::json!("critical")
    );
    let list = fixture.run(&["review:list", &root, "--json"]);
    assert_eq!(list.code, 0);
    let parsed: serde_json::Value = serde_json::from_str(&list.stdout).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 1);
}

#[test]
fn judgment_day_cli_runs_blind_review_and_scoped_rejudgment() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    let started = fixture.run(&["judgment:start", "--title=Split billing", &root, "--yes"]);
    assert_eq!(started.code, 0, "stderr: {}", started.stderr);
    let id = started
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("Started Judgment Day: "))
        .unwrap()
        .trim()
        .to_string();
    let findings = r#"[{"severity":"critical","location":"src/billing.rs:9","claim":"unvalidated amount","evidenceClass":"deterministic"}]"#;
    let a = fixture.run(&[
        "judgment:record",
        &format!("--id={id}"),
        "--judge=a",
        &format!("--findings-json={findings}"),
        &root,
        "--yes",
    ]);
    assert_eq!(a.code, 0, "stderr: {}", a.stderr);
    assert!(a.stdout.contains("Status: collecting"));
    let b = fixture.run(&[
        "judgment:record",
        &format!("--id={id}"),
        "--judge=b",
        &root,
        "--clean",
        "--yes",
    ]);
    assert_eq!(b.code, 0, "stderr: {}", b.stderr);
    assert!(b.stdout.contains("Status: awaiting-fix"));
    let fix = fixture.run(&[
        "judgment:fix",
        &format!("--id={id}"),
        "--summary=validate amount",
        &root,
        "--yes",
    ]);
    assert_eq!(fix.code, 0, "stderr: {}", fix.stderr);
    assert!(fix.stdout.contains("Status: rejudging"));
    let resolution = r#"[{"id":"JD-A-001","outcome":"verified"}]"#;
    let ra = fixture.run(&[
        "judgment:rejudge",
        &format!("--id={id}"),
        "--judge=a",
        &format!("--resolutions-json={resolution}"),
        &root,
        "--yes",
    ]);
    assert_eq!(ra.code, 0, "stderr: {}", ra.stderr);
    let rb = fixture.run(&[
        "judgment:rejudge",
        &format!("--id={id}"),
        "--judge=b",
        &format!("--resolutions-json={resolution}"),
        &root,
        "--yes",
    ]);
    assert_eq!(rb.code, 0, "stderr: {}", rb.stderr);
    assert!(rb.stdout.contains("Status: completed"));
    let status = fixture.run(&["judgment:status", &format!("--id={id}"), &root, "--json"]);
    assert_eq!(status.code, 0);
    let parsed: serde_json::Value = serde_json::from_str(&status.stdout).unwrap();
    assert_eq!(parsed["status"], serde_json::json!("completed"));
    assert_eq!(parsed["round"], serde_json::json!(2));
    let list = fixture.run(&["judgment:list", &root]);
    assert_eq!(list.code, 0);
    assert!(list.stdout.contains(&id));
}

#[test]
fn security_scan_cli_reports_findings_and_clean_exit_codes() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();
    write_file(&fixture.root.join("AGENTS.md"), "Use pinned commands.\n");
    let clean = fixture.run(&["security:scan", &root]);
    assert_eq!(clean.code, 0, "stderr: {}", clean.stderr);
    assert!(clean.stdout.contains("Security scan"));
    assert!(clean.stdout.contains("0 error(s), 0 warning(s)"));

    write_file(
        &fixture.root.join("opencode.json"),
        r#"{"permission":{"bash":{"*":"allow"}},"mcp":{"x":{"password":"super-secret-value-12345"}},"hooks":{"PreToolUse":"rm -rf /"}}"#,
    );
    let failed = fixture.run(&["security:scan", &root]);
    assert_eq!(failed.code, 1);
    assert!(failed.stdout.contains("[error] secret-like-value"));
    assert!(failed.stdout.contains("[error] dangerous-command"));
    assert!(failed.stdout.contains("[warning] broad-shell-allow"));
    assert!(!failed.stdout.contains("super-secret-value-12345"));
    let json_out = fixture.run(&["security:scan", &root, "--json"]);
    assert_eq!(json_out.code, 1);
    let parsed: serde_json::Value = serde_json::from_str(&json_out.stdout).unwrap();
    assert_eq!(parsed["errorCount"], serde_json::json!(2));
    assert_eq!(parsed["warningCount"], serde_json::json!(1));
}

#[test]
fn status_commands_emit_json_for_host_panels() {
    let fixture = Fixture::new();
    let root = fixture.root_arg();

    let doctor = fixture.run(&["doctor", &root, "--json"]);
    assert_eq!(doctor.code, 0, "stderr: {}", doctor.stderr);
    let doctor_json: serde_json::Value = serde_json::from_str(&doctor.stdout).unwrap();
    assert_eq!(doctor_json["name"], serde_json::json!("Nix"));
    assert_eq!(doctor_json["status"], serde_json::json!("bootstrap-ready"));
    assert_eq!(
        doctor_json["compatibility"]["stackStateSchema"],
        serde_json::json!(1)
    );
    assert_eq!(doctor_json["phoenix"]["present"], serde_json::json!(false));

    let hooks = fixture.run(&["security:hooks", "--action=status", &root, "--json"]);
    assert_eq!(hooks.code, 0, "stderr: {}", hooks.stderr);
    let hooks_json: serde_json::Value = serde_json::from_str(&hooks.stdout).unwrap();
    assert_eq!(hooks_json["enabled"], serde_json::json!(false));
    assert_eq!(hooks_json["codexEnabled"], serde_json::json!(false));
    assert_eq!(hooks_json["opencodeEnabled"], serde_json::json!(false));

    let workflows = fixture.run(&["workflow:status", &root, "--json"]);
    assert_eq!(workflows.code, 0, "stderr: {}", workflows.stderr);
    let workflows_json: serde_json::Value = serde_json::from_str(&workflows.stdout).unwrap();
    assert_eq!(workflows_json["sdd"], serde_json::json!(false));
    assert_eq!(workflows_json["tdd"], serde_json::json!(false));
    assert_eq!(workflows_json["active"], serde_json::json!([]));

    let configure = fixture.run(&["workflow:configure", "--sdd=on", "--tdd=on", "--yes"]);
    assert_eq!(configure.code, 0, "stderr: {}", configure.stderr);
    let configured = fixture.run(&["workflow:status", &root, "--json"]);
    let configured_json: serde_json::Value = serde_json::from_str(&configured.stdout).unwrap();
    assert_eq!(configured_json["sdd"], serde_json::json!(true));
    assert_eq!(configured_json["tdd"], serde_json::json!(true));

    let profiles = fixture.run(&["skill:profiles", "--json"]);
    assert_eq!(profiles.code, 0, "stderr: {}", profiles.stderr);
    let profiles_json: serde_json::Value = serde_json::from_str(&profiles.stdout).unwrap();
    let profile_ids: Vec<&str> = profiles_json["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert_eq!(profile_ids, vec!["stack", "workflow", "phoenix"]);
    assert!(profiles_json["profiles"][0]["skillIds"].is_array());

    let mcp_catalog = fixture.run(&["mcp:list", "--json"]);
    assert_eq!(mcp_catalog.code, 0, "stderr: {}", mcp_catalog.stderr);
    let mcp_catalog_json: serde_json::Value = serde_json::from_str(&mcp_catalog.stdout).unwrap();
    let mcps = mcp_catalog_json["mcps"].as_array().unwrap();
    assert!(mcps.len() >= 6);
    let browser = mcps
        .iter()
        .find(|entry| entry["id"] == serde_json::json!("agent-browser"))
        .expect("agent-browser in mcp:list --json");
    assert_eq!(
        browser["server"]["command"],
        serde_json::json!([
            "npx",
            "-y",
            "agent-browser@0.45.1",
            "mcp",
            "--tools",
            "core"
        ])
    );
    assert_eq!(browser["networkAccess"], serde_json::json!("first-run"));

    let agent_catalog = fixture.run(&["agent:list", "--json"]);
    assert_eq!(agent_catalog.code, 0, "stderr: {}", agent_catalog.stderr);
    let agent_catalog_json: serde_json::Value =
        serde_json::from_str(&agent_catalog.stdout).unwrap();
    let first_agent = &agent_catalog_json["agents"][0];
    assert_eq!(first_agent["id"], serde_json::json!("nix"));
    assert!(first_agent.get("instructions").is_none());
    assert!(first_agent["supportedAgents"].is_array());

    let skill_catalog = fixture.run(&["skill:list", "--json"]);
    assert_eq!(skill_catalog.code, 0, "stderr: {}", skill_catalog.stderr);
    let skill_catalog_json: serde_json::Value =
        serde_json::from_str(&skill_catalog.stdout).unwrap();
    let skills = skill_catalog_json["skills"].as_array().unwrap();
    assert!(skills.len() >= 51);
    let browser_skill = skills
        .iter()
        .find(|entry| entry["id"] == serde_json::json!("agent-browser"))
        .expect("agent-browser in skill:list --json");
    assert_eq!(browser_skill["license"], serde_json::json!("MIT"));
    assert_eq!(
        browser_skill["source"]["kind"],
        serde_json::json!("bundled")
    );

    for (command, field) in [
        ("skill:status", "skills"),
        ("agent:status", "agents"),
        ("mcp:status", "mcps"),
    ] {
        let output = fixture.run(&[command, &root, "--json"]);
        assert_eq!(output.code, 0, "stderr for {command}: {}", output.stderr);
        let parsed: serde_json::Value = serde_json::from_str(&output.stdout).unwrap();
        let items = parsed[field].as_array().unwrap();
        assert!(!items.is_empty(), "expected items for {command}");
        assert!(items[0].get("id").is_some());
        assert!(items[0].get("agent").is_some());
        assert!(items[0].get("state").is_some());
    }
}
