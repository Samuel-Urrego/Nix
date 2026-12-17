mod support;

use nix_core::architecture::{architecture_options, recommend_architecture};
use nix_core::config::{
    load_nix_config, load_stack_state, save_stack_state, validate_stack_state,
    write_default_nix_config, ConfigOverrides, StackState, WorkflowSettings,
};
use nix_core::paths::{absolute_path, relative_inside, Agent, Environment};
use nix_core::reviewers::{builtin_reviewers, load_reviewers, run_reviewers, ReviewVerdict};
use nix_core::stack::{scan_repository, stack_inventory};
use nix_core::system::{parse_architecture_selection_args, Complexity, TeamSize};
use nix_core::tasks::{parse_task_rows, read_project_tasks};
use serde_json::json;
use support::{test_context, write_file};

#[test]
fn nix_home_honors_override_and_platform_fallbacks() {
    let ctx = test_context();
    assert_eq!(ctx.env.nix_home(), ctx.dir.path().join("nixhome"));
    let env = Environment::from_pairs([
        (
            "HOME",
            ctx.dir.path().join("home").to_string_lossy().to_string(),
        ),
        (
            "APPDATA",
            ctx.dir.path().join("appdata").to_string_lossy().to_string(),
        ),
    ]);
    assert_eq!(
        env.nix_home(),
        ctx.dir.path().join("appdata").join("Nix AI Stack")
    );
    let xdg = ctx.dir.path().join("xdg");
    let env = Environment::from_pairs([
        (
            "HOME",
            ctx.dir.path().join("home").to_string_lossy().to_string(),
        ),
        ("XDG_CONFIG_HOME", xdg.to_string_lossy().to_string()),
    ]);
    if !cfg!(windows) {
        assert_eq!(env.nix_home(), xdg.join("nix-ai"));
    }
    assert_eq!(
        env.global_skill_target_path(Agent::OpenCode, "brag"),
        env.opencode_skills_directory().join("brag")
    );
    assert_eq!(
        env.global_skill_target_path(Agent::Codex, "brag"),
        env.home_directory()
            .join(".agents")
            .join("skills")
            .join("brag")
    );
}

#[test]
fn environment_keys_are_case_insensitive_on_windows() {
    let mut env = Environment::from_pairs([("Path", "C:\\bin;D:\\tools")]);
    if cfg!(windows) {
        assert_eq!(env.get("PATH"), Some("C:\\bin;D:\\tools"));
        assert_eq!(env.get("path"), Some("C:\\bin;D:\\tools"));
        env.set("Path", "E:\\new");
        assert_eq!(env.get("PATH"), Some("E:\\new"));
        env.remove("path");
        assert_eq!(env.get("PATH"), None);
    }
}

#[test]
fn load_nix_config_defaults_and_preserves_unknown_keys() {
    let ctx = test_context();
    let loaded = load_nix_config(&ctx.root, &ctx.env).unwrap();
    assert_eq!(loaded.source, "default");
    assert_eq!(loaded.config.project_name, "Nix");
    assert_eq!(loaded.config.default_architecture, "simple-modular");
    assert_eq!(loaded.config.reviewer_sources, vec!["builtin"]);

    write_file(
        &ctx.env.nix_config_path(),
        r#"{
  "projectName": "Custom",
  "customKey": 42,
  "preferredTestRoot": "spec"
}"#,
    );
    let loaded = load_nix_config(&ctx.root, &ctx.env).unwrap();
    assert_eq!(loaded.config.project_name, "Custom");
    assert_eq!(loaded.config.default_architecture, "simple-modular");
    assert_eq!(loaded.config.preferred_test_root.as_deref(), Some("spec"));
    assert_eq!(loaded.config.extra.get("customKey"), Some(&json!(42)));

    let path = write_default_nix_config(
        &ctx.root,
        &ConfigOverrides {
            agent_models: Some(std::collections::BTreeMap::from([(
                "codex:rust-specialist".to_string(),
                "test-model".to_string(),
            )])),
            ..ConfigOverrides::default()
        },
        &ctx.env,
    )
    .unwrap();
    assert_eq!(path, ctx.env.nix_config_path().to_string_lossy());
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(raw["customKey"], json!(42));
    assert_eq!(raw["projectName"], json!("Custom"));
    assert_eq!(
        raw["agentModels"]["codex:rust-specialist"],
        json!("test-model")
    );
    assert_eq!(raw["preferredTestRoot"], json!("spec"));
}

#[test]
fn write_default_nix_config_refuses_malformed_existing_config() {
    let ctx = test_context();
    let config_path = ctx.env.nix_config_path();
    write_file(&config_path, "{ not-json");
    let result = write_default_nix_config(&ctx.root, &ConfigOverrides::default(), &ctx.env);
    assert!(result.is_err());
    assert_eq!(std::fs::read_to_string(&config_path).unwrap(), "{ not-json");
}

#[test]
fn stack_state_roundtrips_and_backs_up_previous_file() {
    let ctx = test_context();
    let state_path = ctx.env.stack_state_path();
    let missing = load_stack_state(&state_path).unwrap();
    assert_eq!(missing, StackState::default());
    assert!(!state_path.exists());

    let state = StackState {
        schema_version: 1,
        selected_components: vec!["skill.nix-core".to_string()],
        agent_targets: vec!["codex".to_string()],
        workflows: WorkflowSettings {
            sdd: true,
            tdd: false,
        },
    };
    save_stack_state(&state_path, &state).unwrap();
    assert_eq!(load_stack_state(&state_path).unwrap(), state);

    let second = StackState {
        selected_components: vec!["workflow.sdd".to_string()],
        workflows: WorkflowSettings {
            sdd: true,
            tdd: true,
        },
        ..state.clone()
    };
    save_stack_state(&state_path, &second).unwrap();
    let backup = std::fs::read_to_string(format!("{}.bak", state_path.display())).unwrap();
    let backup_state = validate_stack_state(&serde_json::from_str(&backup).unwrap()).unwrap();
    assert_eq!(backup_state.selected_components, state.selected_components);
    assert_eq!(load_stack_state(&state_path).unwrap(), second);
}

#[test]
fn older_state_without_workflow_settings_derives_flags() {
    let value = json!({
        "schemaVersion": 1,
        "selectedComponents": ["workflow.sdd", "workflow.sdd", "agent.opencode"],
        "agentTargets": ["opencode", "opencode"]
    });
    let state = validate_stack_state(&value).unwrap();
    assert_eq!(
        state.selected_components,
        vec!["workflow.sdd", "agent.opencode"]
    );
    assert_eq!(state.agent_targets, vec!["opencode"]);
    assert!(state.workflows.sdd);
    assert!(!state.workflows.tdd);

    assert!(validate_stack_state(
        &json!({"schemaVersion": 2, "selectedComponents": [], "agentTargets": []})
    )
    .is_err());
    assert!(validate_stack_state(
        &json!({"schemaVersion": 1, "selectedComponents": "x", "agentTargets": []})
    )
    .is_err());
    assert!(validate_stack_state(&json!({"schemaVersion": 1, "selectedComponents": [], "agentTargets": [], "workflows": {"sdd": 1, "tdd": false}})).is_err());
}

#[test]
fn architecture_selection_matches_complexity_and_project_type() {
    assert_eq!(architecture_options().len(), 4);
    let high = parse_architecture_selection_args(&[
        "--type=general".to_string(),
        "--complexity=high".to_string(),
        "--team=large".to_string(),
    ]);
    assert_eq!(high.complexity, Complexity::High);
    assert_eq!(high.team_size, TeamSize::Large);
    let ids: Vec<String> = recommend_architecture(&high)
        .into_iter()
        .map(|o| o.id)
        .collect();
    assert_eq!(ids, vec!["clean-architecture", "modular-monolith"]);

    let mcp = parse_architecture_selection_args(&["--type=mcp".to_string()]);
    let ids: Vec<String> = recommend_architecture(&mcp)
        .into_iter()
        .map(|o| o.id)
        .collect();
    assert_eq!(ids, vec!["simple-modular", "layered"]);

    let medium = parse_architecture_selection_args(&["--complexity=medium".to_string()]);
    let ids: Vec<String> = recommend_architecture(&medium)
        .into_iter()
        .map(|o| o.id)
        .collect();
    assert_eq!(ids, vec!["layered", "modular-monolith"]);

    let low = parse_architecture_selection_args(&["--complexity=low".to_string()]);
    let ids: Vec<String> = recommend_architecture(&low)
        .into_iter()
        .map(|o| o.id)
        .collect();
    assert_eq!(ids, vec!["simple-modular", "layered"]);
}

#[test]
fn stack_inventory_and_repo_scanner_detect_stack_signals() {
    let ctx = test_context();
    assert_eq!(stack_inventory().len(), 5);
    write_file(&ctx.root.join("pyproject.toml"), "[project]\ndependencies = [\"fastapi\", \"pydantic\", \"pytest\", \"ruff\", \"mypy\", \"typer\", \"pinecone\"]\n");
    write_file(
        &ctx.root.join("package.json"),
        r#"{"dependencies":{"react":"19","astro":"5","tailwindcss":"4"},"devDependencies":{"vite":"8"}}"#,
    );
    write_file(
        &ctx.root.join("tests").join("test_app.py"),
        "def test_ok(): pass\n",
    );
    write_file(&ctx.root.join("App.csproj"), "<PackageReference Include=\"ModelContextProtocol\" /><PackageReference Include=\"Microsoft.Data.SqlClient\" /><PackageReference Include=\"Dapper\" />");
    write_file(&ctx.root.join("nix.config.json"), "{}");

    let scan = scan_repository(&ctx.root).unwrap();
    for tag in [
        "python",
        "uv",
        "backend",
        "node",
        "tooling",
        "react",
        "astro",
        "tailwind",
        "vite",
        "fastapi",
        "pinecone",
        "tests",
        "mcp",
        "tools",
        "sqlserver",
        "dapper",
        ".net",
        "csharp",
        "nix",
    ] {
        if tag == "uv" {
            assert!(!scan.tags.contains(&tag.to_string()));
        } else {
            assert!(
                scan.tags.contains(&tag.to_string()),
                "missing tag {tag}: {:?}",
                scan.tags
            );
        }
    }
    for dependency in [
        "react",
        "astro",
        "tailwindcss",
        "vite",
        "fastapi",
        "pydantic",
        "pytest",
        "ruff",
        "mypy",
        "typer",
        "pinecone",
        "ModelContextProtocol",
        "Microsoft.Data.SqlClient",
        "Dapper",
    ] {
        assert!(
            scan.detected_dependencies.contains(&dependency.to_string()),
            "missing dep {dependency}"
        );
    }
    assert_eq!(scan.probable_architecture, "simple-modular");
    assert!(scan
        .signals
        .iter()
        .any(|signal| signal.name == "React dependency"));
}

#[test]
fn repo_scanner_infers_clean_architecture_from_folder_names() {
    let ctx = test_context();
    write_file(
        &ctx.root.join("src").join("domain").join("model.cs"),
        "class Model {}",
    );
    write_file(
        &ctx.root.join("src").join("application").join("service.cs"),
        "class Service {}",
    );
    write_file(
        &ctx.root.join("src").join("infrastructure").join("db.cs"),
        "class Db {}",
    );
    write_file(&ctx.root.join("pyproject.toml"), "fastapi");
    let scan = scan_repository(&ctx.root).unwrap();
    assert_eq!(scan.probable_architecture, "clean-architecture");
}

#[test]
fn reviewers_load_builtin_and_project_sources_and_run_rules() {
    let ctx = test_context();
    assert_eq!(builtin_reviewers().len(), 5);
    let loaded = load_reviewers(&ctx.env, &ctx.root).unwrap();
    assert_eq!(loaded.sources, vec!["builtin"]);
    assert_eq!(loaded.reviewers.len(), 5);

    let custom = json!([{
        "id": "custom-reviewer",
        "name": "Custom Reviewer",
        "category": "pattern",
        "appliesTo": ["python"],
        "goal": "Check custom rules",
        "signals": [],
        "checks": []
    }]);
    write_file(&ctx.root.join("reviewers.json"), &custom.to_string());
    let loaded = load_reviewers(&ctx.env, &ctx.root).unwrap();
    assert_eq!(loaded.reviewers.len(), 6);
    assert_eq!(loaded.sources.len(), 2);

    write_file(&ctx.root.join("pyproject.toml"), "fastapi");
    write_file(&ctx.root.join("App.csproj"), "<Project />");
    let scan = scan_repository(&ctx.root).unwrap();
    let reports = run_reviewers(&loaded.reviewers, &scan);
    let names: Vec<&str> = reports
        .iter()
        .map(|report| report.reviewer.id.as_str())
        .collect();
    assert!(names.contains(&"architecture-selector"));
    assert!(names.contains(&"fastapi-backend"));
    assert!(names.contains(&"custom-reviewer"));
    let fastapi = reports
        .iter()
        .find(|report| report.reviewer.id == "fastapi-backend")
        .unwrap();
    assert_eq!(fastapi.verdict, ReviewVerdict::PassWithWarnings);
    let custom_report = reports
        .iter()
        .find(|report| report.reviewer.id == "custom-reviewer")
        .unwrap();
    assert_eq!(custom_report.verdict, ReviewVerdict::Pass);
    assert!(custom_report.findings[0]
        .message
        .contains("No executable review rule"));
    let arch = reports
        .iter()
        .find(|report| report.reviewer.id == "architecture-selector")
        .unwrap();
    assert_eq!(arch.findings[0].message, "Add a nix.config.json file so Nix can tune reviewer and architecture behavior per repository.");
}

#[test]
fn task_documents_parse_rows_and_missing_directory_is_empty() {
    let ctx = test_context();
    assert_eq!(read_project_tasks(&ctx.root).unwrap().len(), 0);
    write_file(
        &ctx.root.join("odd").join("tasks").join("feature.md"),
        "# Feature\n\n| T1 | S1 | inline | done |\n| T2 | S2-S3 | delegated | in progress |\n",
    );
    let docs = read_project_tasks(&ctx.root).unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].file, "feature.md");
    assert_eq!(docs[0].title, "Feature");
    assert_eq!(docs[0].tasks.len(), 2);
    assert!(docs[0].tasks[0].done);
    assert!(!docs[0].tasks[1].done);
    assert_eq!(docs[0].tasks[1].specs, "S2-S3");
    let rows = parse_task_rows("| T3 | S4 | inline | done now |\nbad row");
    assert_eq!(rows.len(), 1);
    assert!(rows[0].done);
}

#[test]
fn path_helpers_resolve_inside_and_shorten() {
    let ctx = test_context();
    let absolute = absolute_path(&ctx.root.join("a").join("..").join("b"));
    assert_eq!(absolute, ctx.root.join("b"));
    assert_eq!(
        relative_inside(&ctx.root, &ctx.root.join("a").join("b")),
        Some("a/b".to_string())
    );
    assert_eq!(relative_inside(&ctx.root, &ctx.root), None);
}

#[test]
fn agent_detection_requires_observed_config_or_cli_evidence() {
    use nix_core::detection::detect_agent_targets;
    let ctx = test_context();
    let detections = detect_agent_targets(&ctx.env);
    assert_eq!(
        detections.iter().map(|item| item.agent).collect::<Vec<_>>(),
        vec![Agent::OpenCode, Agent::Codex]
    );
    assert!(detections.iter().all(|item| !item.detected));
    assert!(detections.iter().all(|item| item.evidence.is_empty()));

    write_file(&ctx.env.opencode_config_path(), "{}\n");
    let detections = detect_agent_targets(&ctx.env);
    let opencode = detections
        .iter()
        .find(|item| item.agent == Agent::OpenCode)
        .unwrap();
    let codex = detections
        .iter()
        .find(|item| item.agent == Agent::Codex)
        .unwrap();
    assert!(opencode.detected);
    assert!(opencode
        .evidence
        .iter()
        .any(|line| line.contains("config:") && line.contains("opencode.json")));
    assert!(!codex.detected);

    let mut env = ctx.env.clone();
    let bin = ctx.root.join("bin");
    let name = if cfg!(windows) { "codex.cmd" } else { "codex" };
    write_file(&bin.join(name), "");
    env.set("PATH", bin.to_string_lossy().to_string());
    let detections = detect_agent_targets(&env);
    let codex = detections
        .iter()
        .find(|item| item.agent == Agent::Codex)
        .unwrap();
    assert!(codex.detected);
    assert!(codex
        .evidence
        .iter()
        .any(|line| line.contains("cli:") && line.contains("codex")));

    let metadata = nix_core::system::project_metadata();
    assert_eq!(metadata.name, "Nix");
    assert_eq!(metadata.package_name, "nix-ai-stack");
    assert_eq!(metadata.version, "0.3.0");
    assert_eq!(metadata.runtime, "Rust (single native binary)");
    assert_eq!(metadata.package_manager, "cargo / GitHub Releases");
}
