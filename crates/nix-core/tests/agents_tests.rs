mod support;

use std::collections::BTreeMap;

use nix_core::agents::{
    find_specialist_agent, get_specialist_agent_status, install_specialist_agent,
    list_codex_models, list_models_for, list_opencode_models, parse_codex_config_models,
    parse_model_lines, parse_opencode_config_models, preview_specialist_agent,
    remove_specialist_agent, render_specialist_agent, scaffold_project_agent,
    specialist_agent_catalog, update_specialist_agent, AgentInstallerOptions,
    SpecialistAgentAction, SpecialistAgentState,
};
use nix_core::paths::Agent;
use support::{test_context, write_file};

fn codex_options(models: Option<BTreeMap<String, String>>) -> AgentInstallerOptions {
    AgentInstallerOptions {
        catalog: Some(specialist_agent_catalog().to_vec()),
        models,
    }
}

#[test]
fn agent_catalog_contains_required_roles_and_language_specialists() {
    let catalog = specialist_agent_catalog();
    assert_eq!(catalog.len(), 28);
    for id in [
        "explore",
        "worker",
        "verify",
        "review-lens",
        "review-refuter",
        "review-validator",
        "judgment-judge",
    ] {
        let role = find_specialist_agent(id).unwrap_or_else(|| panic!("missing role {id}"));
        assert_eq!(role.mode.as_deref(), Some("subagent"));
        assert_eq!(role.supported_agents, vec![Agent::OpenCode, Agent::Codex]);
        assert!(!role.instructions.trim().is_empty());
    }
    let nix = find_specialist_agent("nix").unwrap();
    assert_eq!(nix.name, "Nix");
    assert_eq!(nix.supported_agents, vec![Agent::OpenCode]);
    assert_eq!(nix.mode.as_deref(), Some("primary"));
    assert!(nix.instructions.contains("Organic Driven Development"));
    assert!(nix.instructions.contains("Skills"));
    assert!(nix.instructions.contains("## Host: Phoenix"));
    assert!(nix.instructions.contains("load the `phoenix` skill"));
    assert!(nix.instructions.contains("phoenix-tasks"));
    assert!(nix.instructions.contains("phoenix-debug"));
    assert!(nix.instructions.contains("harness-exposed"));
    assert!(nix.instructions.contains("`review-lens`"));
    assert!(nix.instructions.contains("`judgment-judge`"));
    let skill_runner = find_specialist_agent("skill-runner").unwrap();
    assert_eq!(
        skill_runner.supported_agents,
        vec![Agent::OpenCode, Agent::Codex]
    );
    assert!(skill_runner.instructions.contains("#Questions"));
    assert!(find_specialist_agent("araxys-specialist")
        .unwrap()
        .instructions
        .contains("consuming application"));
    assert!(find_specialist_agent("python-fastapi-specialist")
        .unwrap()
        .instructions
        .contains("pyproject.toml"));
    let advisor = find_specialist_agent("stack-advisor").unwrap();
    assert!(advisor.instructions.contains("SOLO / MVP"));
    for (id, skill) in [
        ("rust-specialist", "rust-stack"),
        ("go-specialist", "go-stack"),
        ("csharp-specialist", "csharp-stack"),
        ("cpp-specialist", "cpp-stack"),
        ("python-specialist", "python-stack"),
        ("css-specialist", "css-stack"),
        ("javascript-specialist", "javascript-stack"),
        ("typescript-specialist", "typescript-stack"),
    ] {
        let entry = find_specialist_agent(id).unwrap_or_else(|| panic!("missing {id}"));
        assert_eq!(entry.supported_agents, vec![Agent::OpenCode, Agent::Codex]);
        assert!(entry.instructions.contains(&format!("`{skill}`")));
    }
    for (id, skill) in [
        ("visualization-pm", "visualization-pm"),
        ("forge-modeler", "forge-modeler"),
        ("render-engineer", "render-engineer"),
        ("lookdev-artist", "lookdev-artist"),
        ("asset-producer", "asset-producer"),
        ("web-experience-pm", "web-experience-pm"),
        ("web-experience-designer", "web-experience-designer"),
        ("configurator-engineer", "configurator-engineer"),
    ] {
        let entry = find_specialist_agent(id).unwrap_or_else(|| panic!("missing {id}"));
        assert_eq!(entry.supported_agents, vec![Agent::OpenCode, Agent::Codex]);
        assert_eq!(entry.source, "nix-catalog");
        assert!(entry.instructions.contains(&format!("`{skill}`")));
        assert!(entry.instructions.contains("handoff"));
    }
    assert!(find_specialist_agent("visualization-pm")
        .unwrap()
        .instructions
        .contains("client"));
    assert!(find_specialist_agent("forge-modeler")
        .unwrap()
        .instructions
        .contains("No Blender"));
    assert!(find_specialist_agent("render-engineer")
        .unwrap()
        .instructions
        .contains("upscale"));
    assert!(find_specialist_agent("lookdev-artist")
        .unwrap()
        .instructions
        .contains("CC0"));
    assert!(find_specialist_agent("asset-producer")
        .unwrap()
        .instructions
        .contains("sha256"));
    assert!(find_specialist_agent("web-experience-pm")
        .unwrap()
        .instructions
        .contains("never clone"));
    assert!(find_specialist_agent("web-experience-designer")
        .unwrap()
        .instructions
        .contains("never copy"));
    assert!(find_specialist_agent("configurator-engineer")
        .unwrap()
        .instructions
        .contains("manifest.json"));
    assert!(find_specialist_agent("does-not-exist").is_none());
}

#[test]
fn render_specialist_agent_supports_models_modes_and_validation() {
    let ctx = test_context();
    let options = codex_options(None);
    let entry = find_specialist_agent("rust-specialist").unwrap();
    let codex = render_specialist_agent(entry, Agent::Codex, Some("openai/gpt-test")).unwrap();
    assert!(codex.contains("# nix-ai:agent id=rust-specialist"));
    assert!(codex.contains("name = \"rust-specialist\""));
    assert!(codex.contains("model = \"openai/gpt-test\""));
    assert!(codex.contains("developer_instructions = "));
    let codex_no_model = render_specialist_agent(entry, Agent::Codex, None).unwrap();
    assert!(!codex_no_model.contains("model = "));

    let opencode = render_specialist_agent(entry, Agent::OpenCode, Some("provider/model")).unwrap();
    assert!(opencode.starts_with("---\ndescription: \"Own Rust work"));
    assert!(opencode.contains("model: provider/model"));
    assert!(opencode.contains("mode: subagent"));
    assert!(opencode.contains("<!-- nix-ai:agent id=rust-specialist -->"));
    let nix_entry = find_specialist_agent("nix").unwrap();
    let nix_render = render_specialist_agent(nix_entry, Agent::OpenCode, None).unwrap();
    assert!(nix_render.contains("mode: primary"));
    assert!(nix_render.starts_with("---\ndescription: \""));
    let err = render_specialist_agent(nix_entry, Agent::Codex, None).unwrap_err();
    assert!(err.to_string().contains("not compatible with codex"));

    let mut custom = entry.clone();
    custom.description = "Line one\nLine \"two\"".to_string();
    let rendered = render_specialist_agent(&custom, Agent::OpenCode, None).unwrap();
    assert!(rendered.contains("description: \"Line one Line \\\"two\\\"\""));

    let mut bad = entry.clone();
    bad.id = "Bad_ID".to_string();
    assert!(render_specialist_agent(&bad, Agent::OpenCode, None).is_err());
    // Options catalog is only used by preview/install; keep it alive for symmetry.
    let _ = options;
    let _ = ctx;
}

#[test]
fn agent_installer_preview_install_update_backup_remove_and_conflicts() {
    let ctx = test_context();
    let options = codex_options(None);
    let target = ctx
        .env
        .codex_agents_directory()
        .join("rust-specialist.toml");
    let plan = preview_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &options,
    )
    .unwrap();
    assert_eq!(plan.action, SpecialistAgentAction::Install);
    assert_eq!(plan.target_path, target.to_string_lossy());
    assert!(!target.exists());

    let installed = install_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &options,
    )
    .unwrap();
    assert_eq!(installed.action, SpecialistAgentAction::Install);
    assert!(target.exists());
    let statuses = get_specialist_agent_status(&ctx.env, &ctx.root, &options).unwrap();
    assert_eq!(
        statuses
            .iter()
            .find(|item| item.id == "rust-specialist" && item.agent == Agent::Codex)
            .unwrap()
            .state,
        SpecialistAgentState::Current
    );

    let again = install_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &options,
    )
    .unwrap();
    assert_eq!(again.action, SpecialistAgentAction::AlreadyCurrent);

    // Assigning a model changes the rendered content -> update + backup.
    let models = BTreeMap::from([(
        "codex:rust-specialist".to_string(),
        "test-model".to_string(),
    )]);
    let modeled_options = codex_options(Some(models));
    let plan = preview_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &modeled_options,
    )
    .unwrap();
    assert_eq!(plan.action, SpecialistAgentAction::Update);
    let updated = update_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &modeled_options,
    )
    .unwrap();
    assert_eq!(updated.action, "updated");
    assert!(updated.backup_path.is_some());
    assert!(std::path::Path::new(updated.backup_path.as_ref().unwrap()).exists());
    assert!(std::fs::read_to_string(&target)
        .unwrap()
        .contains("model = \"test-model\""));
    let backup_content = std::fs::read_to_string(updated.backup_path.as_ref().unwrap()).unwrap();
    assert!(!backup_content.contains("model = \"test-model\""));

    // Tampering with the managed file turns preview into conflict and update/remove fail.
    write_file(&target, "tampered");
    let plan = preview_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &modeled_options,
    )
    .unwrap();
    assert_eq!(plan.action, SpecialistAgentAction::Conflict);
    assert!(plan.reason.unwrap().contains("modified outside Nix"));
    assert!(update_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &modeled_options
    )
    .is_err());
    assert!(remove_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &modeled_options
    )
    .is_err());

    // Restore original content and remove.
    let original = render_specialist_agent(
        find_specialist_agent("rust-specialist").unwrap(),
        Agent::Codex,
        Some("test-model"),
    )
    .unwrap();
    write_file(&target, &original);
    let removed = remove_specialist_agent(
        &ctx.env,
        &ctx.root,
        "rust-specialist",
        Agent::Codex,
        &modeled_options,
    )
    .unwrap();
    assert_eq!(removed.action, "removed");
    assert!(!target.exists());
}

#[test]
fn agent_installer_refuses_unowned_target_and_missing_installed_file_reports_update() {
    let ctx = test_context();
    let options = codex_options(None);
    let target = ctx.env.codex_agents_directory().join("go-specialist.toml");
    write_file(&target, "user-owned");
    let plan =
        preview_specialist_agent(&ctx.env, &ctx.root, "go-specialist", Agent::Codex, &options)
            .unwrap();
    assert_eq!(plan.action, SpecialistAgentAction::Conflict);
    assert!(plan.reason.unwrap().contains("not managed by Nix"));
    assert!(
        install_specialist_agent(&ctx.env, &ctx.root, "go-specialist", Agent::Codex, &options)
            .is_err()
    );

    std::fs::remove_file(&target).unwrap();
    install_specialist_agent(&ctx.env, &ctx.root, "go-specialist", Agent::Codex, &options).unwrap();
    std::fs::remove_file(&target).unwrap();
    let plan =
        preview_specialist_agent(&ctx.env, &ctx.root, "go-specialist", Agent::Codex, &options)
            .unwrap();
    assert_eq!(plan.action, SpecialistAgentAction::Update);
    assert!(plan.reason.unwrap().contains("ownership record exists"));
}

#[test]
fn agent_authoring_scaffolds_native_project_files() {
    let ctx = test_context();
    let opencode = scaffold_project_agent(&ctx.root, "my-agent", Agent::OpenCode).unwrap();
    let opencode_path = ctx.root.join(".opencode").join("agent").join("my-agent.md");
    assert_eq!(opencode.target_path, opencode_path.to_string_lossy());
    let content = std::fs::read_to_string(&opencode_path).unwrap();
    assert!(content.contains("mode: subagent"));
    assert!(content.contains("nix-ai:agent id=my-agent scope=project"));
    let err = scaffold_project_agent(&ctx.root, "my-agent", Agent::OpenCode).unwrap_err();
    assert!(err.to_string().contains("Agent already exists"));

    let codex = scaffold_project_agent(&ctx.root, "my-agent", Agent::Codex).unwrap();
    let codex_path = ctx.root.join(".codex").join("agents").join("my-agent.toml");
    assert_eq!(codex.target_path, codex_path.to_string_lossy());
    let content = std::fs::read_to_string(&codex_path).unwrap();
    assert!(content.contains("# nix-ai:agent id=my-agent scope=project"));
    assert!(content.contains("name = \"my-agent\""));
    assert!(scaffold_project_agent(&ctx.root, "Bad Agent", Agent::Codex).is_err());
}

#[test]
fn model_catalog_parses_cli_and_config_sources() {
    assert_eq!(
        parse_model_lines(
            "# comment\nopenai/gpt-5\n> provider/claude-sonnet-4\nopenai/gpt-5\nnoise\n"
        ),
        vec![
            "openai/gpt-5".to_string(),
            "provider/claude-sonnet-4".to_string()
        ]
    );
    assert_eq!(
        parse_opencode_config_models(Some(
            r#"{"model":"openai/gpt-5","provider":{"anthropic":{"models":{"claude":{}}}}}"#
        )),
        vec!["anthropic/claude".to_string(), "openai/gpt-5".to_string()]
    );
    assert!(parse_opencode_config_models(Some("not json")).is_empty());
    assert_eq!(
        parse_codex_config_models(Some(
            "# model = \"ignored\"\nmodel = \"gpt-5\"\n  model = \"claude\"\nmodel = \"gpt-5\"\n"
        )),
        vec!["claude".to_string(), "gpt-5".to_string()]
    );
    assert!(parse_codex_config_models(None).is_empty());

    let ctx = test_context();
    let run = |_command: &str, _args: &[String]| Some("openai/gpt-5\n".to_string());
    let from_cli = list_opencode_models(&ctx.env, Some(&run));
    assert_eq!(from_cli.source, "opencode CLI");
    assert_eq!(from_cli.models, vec!["openai/gpt-5".to_string()]);

    write_file(
        &ctx.env.opencode_config_path(),
        r#"{"provider":{"local":{"models":{"m1":{}}}}}"#,
    );
    let from_config = list_opencode_models(&ctx.env, Some(&|_, _| None));
    assert_eq!(from_config.source, "opencode config");
    assert_eq!(from_config.models, vec!["local/m1".to_string()]);
    let none = list_opencode_models(
        &Environment::from_pairs([("HOME", ctx.dir.path().to_string_lossy().to_string())]),
        Some(&|_, _| None),
    );
    assert_eq!(none.source, "none");
    assert!(none.models.is_empty());

    write_file(&ctx.env.codex_config_path(), "model = \"codex-model\"\n");
    let codex = list_codex_models(&ctx.env);
    assert_eq!(codex.source, "codex config");
    assert_eq!(codex.models, vec!["codex-model".to_string()]);
    assert_eq!(list_models_for(&ctx.env, Agent::Codex).models, codex.models);
}

use nix_core::paths::Environment;
