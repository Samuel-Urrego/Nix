mod support;

use nix_core::mcp::adapters::{
    create_codex_mcp_adapter, create_open_code_mcp_adapter, McpAgentAdapter,
};
use nix_core::mcp::config_file::{read_configuration_file, write_configuration_file};
use nix_core::mcp::{
    compare_versions, find_mcp_entry, format_version, get_mcp_status, hash_server, install_mcp,
    mcp_catalog, parse_version, preview_mcp, probe_command_version, remove_mcp, satisfies_range,
    update_mcp, McpInstallState, McpPlanAction,
};
use nix_core::paths::Agent;
use serde_json::json;
use support::{create_fake_command, test_context};

#[test]
fn mcp_catalog_declares_independent_global_integrations() {
    let catalog = mcp_catalog();
    assert_eq!(catalog.len(), 6);
    let ids: Vec<&str> = catalog.iter().map(|entry| entry.id.as_str()).collect();
    for id in [
        "playwright",
        "agent-browser",
        "codegraph",
        "engram",
        "rea",
        "context7",
    ] {
        assert!(ids.contains(&id), "missing {id}");
    }
    for entry in &catalog {
        assert_eq!(entry.scope, "global");
        assert_eq!(entry.supported_agents, vec![Agent::OpenCode, Agent::Codex]);
        assert!(!entry.credentials.required);
        assert!(!entry.server.command.is_empty());
        assert_eq!(entry.server.kind, "local");
    }
    let rea = find_mcp_entry("rea").unwrap();
    assert_eq!(rea.network_access, "first-run");
    assert!(rea.prerequisites.iter().any(|prereq| matches!(prereq, nix_core::mcp::McpPrerequisite::Command { name, version_range: Some(range), .. } if name == "node" && range.contains("26.12.1"))));
    let engram = find_mcp_entry("engram").unwrap();
    assert_eq!(engram.network_access, "none");
    assert!(engram.removal.contains("data store is never deleted"));

    let browser = find_mcp_entry("agent-browser").unwrap();
    assert_eq!(browser.name, "Agent Browser MCP");
    assert_eq!(browser.network_access, "first-run");
    assert_eq!(
        browser.server.command,
        vec![
            "npx",
            "-y",
            "agent-browser@0.45.1",
            "mcp",
            "--tools",
            "core",
        ]
    );
    assert!(browser
        .server
        .command
        .iter()
        .all(|part| !part.contains("@latest")));
    assert!(browser.prerequisites.iter().any(|prereq| matches!(
        prereq,
        nix_core::mcp::McpPrerequisite::Command { name, version_range: Some(range), .. }
            if name == "node" && range == ">=22.0.0"
    )));
    assert!(browser.removal.contains("~/.agent-browser"));
}

#[test]
fn agent_browser_mcp_checks_prerequisites_installs_pinned_and_removes() {
    let mut ctx = test_context();
    let blocked = preview_mcp(&ctx.env, &ctx.root, "agent-browser", Agent::OpenCode).unwrap();
    assert_eq!(blocked.action, McpPlanAction::Install);
    assert!(!blocked.prerequisites.satisfied);
    assert!(blocked
        .prerequisites
        .missing
        .iter()
        .any(|item| item.contains("Node.js 22")));

    create_fake_command(&mut ctx.env, "node", "v22.13.0");
    create_fake_command(&mut ctx.env, "npx", "10.0.0");
    let plan = preview_mcp(&ctx.env, &ctx.root, "agent-browser", Agent::OpenCode).unwrap();
    assert_eq!(plan.action, McpPlanAction::Install);
    assert!(plan.prerequisites.satisfied);

    let installed = install_mcp(&ctx.env, &ctx.root, "agent-browser", Agent::OpenCode).unwrap();
    assert_eq!(installed.action, "installed");
    let adapter = create_open_code_mcp_adapter(ctx.env.clone());
    let stored = adapter.read_server("agent-browser").unwrap().unwrap();
    assert_eq!(stored["command"][0], json!("npx"));
    assert_eq!(stored["command"][2], json!("agent-browser@0.45.1"));
    assert_eq!(stored["command"][3], json!("mcp"));
    assert_eq!(stored["command"][4], json!("--tools"));
    assert_eq!(stored["command"][5], json!("core"));
    let statuses = get_mcp_status(&ctx.env, &ctx.root).unwrap();
    assert_eq!(
        statuses
            .iter()
            .find(|item| item.id == "agent-browser" && item.agent == Agent::OpenCode)
            .unwrap()
            .state,
        McpInstallState::Current
    );

    remove_mcp(&ctx.env, &ctx.root, "agent-browser", Agent::OpenCode).unwrap();
    assert!(adapter.read_server("agent-browser").unwrap().is_none());
}

#[test]
fn version_ranges_match_npm_style_grammar() {
    let version = parse_version("v26.13.0 (build abc)").unwrap();
    assert_eq!(format_version(&version), "26.13.0");
    assert!(parse_version("no version").is_none());
    assert!(
        compare_versions(
            &parse_version("1.2.3").unwrap(),
            &parse_version("1.2.4").unwrap()
        ) < 0
    );
    let range = "^22.23.4 || ^24.22.1 || >=26.12.1";
    assert!(satisfies_range(&parse_version("22.23.4").unwrap(), range));
    assert!(!satisfies_range(&parse_version("22.23.3").unwrap(), range));
    assert!(!satisfies_range(&parse_version("23.0.0").unwrap(), range));
    assert!(satisfies_range(&parse_version("24.22.1").unwrap(), range));
    assert!(!satisfies_range(&parse_version("24.22.0").unwrap(), range));
    assert!(!satisfies_range(&parse_version("25.0.0").unwrap(), range));
    assert!(satisfies_range(&parse_version("26.12.1").unwrap(), range));
    assert!(!satisfies_range(&parse_version("26.12.0").unwrap(), range));
    assert!(satisfies_range(&parse_version("1.5.0").unwrap(), "^1.2.3"));
    assert!(!satisfies_range(&parse_version("2.0.0").unwrap(), "^1.2.3"));
    assert!(satisfies_range(&parse_version("0.2.9").unwrap(), "^0.2.3"));
    assert!(!satisfies_range(&parse_version("0.3.0").unwrap(), "^0.2.3"));
    assert!(satisfies_range(
        &parse_version("1.9.0").unwrap(),
        "1.x >=1.5"
    ));
    assert!(satisfies_range(
        &parse_version("26.12.4").unwrap(),
        "=26.12"
    ));
}

#[test]
fn opencode_adapter_preserves_unrelated_settings_and_comments() {
    let ctx = test_context();
    let config_path = ctx.env.opencode_config_path();
    support::write_file(
        &config_path,
        "{\n  // keep this comment\n  \"theme\": \"dark\",\n  \"mcp\": {\n    \"existing\": { \"type\": \"local\", \"command\": [\"x\"] }\n  }\n}\n",
    );
    let adapter = create_open_code_mcp_adapter(ctx.env.clone());
    let entry = find_mcp_entry("playwright").unwrap();
    adapter.write_server("playwright", &entry.server).unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert!(raw.contains("// keep this comment"));
    assert!(raw.contains("\"theme\": \"dark\""));
    assert!(raw.contains("\"existing\""));
    assert!(raw.contains("\"playwright\""));
    let stored = adapter.read_server("playwright").unwrap().unwrap();
    assert_eq!(stored["type"], json!("local"));
    assert_eq!(stored["command"][0], json!("npx"));
    let servers = adapter.list_servers().unwrap();
    assert_eq!(
        servers,
        vec!["existing".to_string(), "playwright".to_string()]
    );

    // Updating an existing server replaces its value without duplicating it.
    let mut updated = entry.server.clone();
    updated.timeout = Some(5000);
    adapter.write_server("playwright", &updated).unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert_eq!(raw.matches("\"playwright\"").count(), 1);
    assert!(raw.contains("5000"));

    adapter.remove_server("playwright").unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert!(!raw.contains("playwright"));
    assert!(raw.contains("existing"));
    assert!(raw.contains("// keep this comment"));
    assert!(adapter.read_server("playwright").unwrap().is_none());
}

#[test]
fn opencode_adapter_refuses_malformed_json_and_handles_new_files() {
    let ctx = test_context();
    let config_path = ctx.env.opencode_config_path();
    let adapter = create_open_code_mcp_adapter(ctx.env.clone());
    support::write_file(&config_path, "{ \"mcp\": ");
    let error = adapter.read_server("x").unwrap_err();
    assert!(error.to_string().contains("Invalid OpenCode JSONC"));
    let error = adapter.list_servers().unwrap_err();
    assert!(error.to_string().contains("Invalid OpenCode JSONC"));

    std::fs::remove_file(&config_path).unwrap();
    let entry = find_mcp_entry("engram").unwrap();
    adapter.write_server("engram", &entry.server).unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert!(raw.contains("\"$schema\""));
    assert!(raw.contains("engram"));
    assert_eq!(adapter.list_servers().unwrap(), vec!["engram".to_string()]);
    adapter.remove_server("engram").unwrap();
    assert!(adapter.list_servers().unwrap().is_empty());
}

#[test]
fn codex_adapter_writes_reads_and_removes_only_managed_section() {
    let ctx = test_context();
    let config_path = ctx.env.codex_config_path();
    support::write_file(
        &config_path,
        "model = \"gpt-test\"\n# user comment\n[mcp_servers.other]\ncommand = \"other\"\n",
    );
    let adapter = create_codex_mcp_adapter(ctx.env.clone());
    let entry = find_mcp_entry("codegraph").unwrap();
    adapter.write_server("codegraph", &entry.server).unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert!(raw.contains("model = \"gpt-test\""));
    assert!(raw.contains("# user comment"));
    assert!(raw.contains("[mcp_servers.other]"));
    assert!(raw.contains("[mcp_servers.codegraph]"));
    assert!(raw.contains("startup_timeout_sec = 30000"));
    assert!(raw.contains("env = { CODEGRAPH_TELEMETRY = \"off\" }"));

    let stored = adapter.read_server("codegraph").unwrap().unwrap();
    assert_eq!(stored["type"], json!("local"));
    assert_eq!(stored["timeout"], json!(30000));
    assert_eq!(stored["environment"]["CODEGRAPH_TELEMETRY"], json!("off"));
    assert_eq!(
        adapter.list_servers().unwrap(),
        vec!["codegraph".to_string(), "other".to_string()]
    );

    adapter.remove_server("codegraph").unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert!(!raw.contains("codegraph"));
    assert!(raw.contains("[mcp_servers.other]"));
    assert!(raw.contains("# user comment"));
}

#[test]
fn codex_adapter_rejects_duplicate_managed_sections() {
    let ctx = test_context();
    support::write_file(
        &ctx.env.codex_config_path(),
        "[mcp_servers.dup]\ncommand = \"a\"\n\n[mcp_servers.dup]\ncommand = \"b\"\n",
    );
    let adapter = create_codex_mcp_adapter(ctx.env.clone());
    let error = adapter.read_server("dup").unwrap_err();
    assert!(error
        .to_string()
        .contains("duplicate [mcp_servers.dup] section"));
    let error = adapter
        .write_server("dup", &find_mcp_entry("playwright").unwrap().server)
        .unwrap_err();
    assert!(error
        .to_string()
        .contains("duplicate [mcp_servers.dup] section"));
}

#[test]
fn configuration_file_safety_refuses_corruption_and_keeps_backups() {
    let ctx = test_context();
    let path = ctx.root.join("config.toml");
    std::fs::write(&path, [0u8, 1, 2]).unwrap();
    let error = read_configuration_file(&path).unwrap_err();
    assert!(error.to_string().contains("NUL bytes"));
    std::fs::write(&path, [0xff, 0xfe]).unwrap();
    let error = read_configuration_file(&path).unwrap_err();
    assert!(error.to_string().contains("not valid UTF-8"));
    std::fs::remove_file(&path).unwrap();

    for index in 1..=12 {
        write_configuration_file(&path, Agent::Codex, &format!("value = {index}\n"), &ctx.env)
            .unwrap();
    }
    let backup_dir = ctx.env.backups_directory().join("config").join("codex");
    let backups: Vec<_> = std::fs::read_dir(&backup_dir).unwrap().flatten().collect();
    assert_eq!(backups.len(), 10);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "value = 12\n");
    assert_eq!(
        std::fs::read_to_string(path.with_extension("toml")).unwrap(),
        "value = 12\n"
    );
}

#[test]
fn mcp_service_preview_install_status_update_and_remove() {
    let ctx = test_context();
    let plan = preview_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    assert_eq!(plan.action, McpPlanAction::Install);
    assert_eq!(plan.scope, "global");
    assert_eq!(plan.network_access, "first-run");
    assert!(plan.prerequisites.satisfied);
    assert_eq!(
        plan.target_path,
        ctx.env.opencode_config_path().to_string_lossy()
    );
    assert!(!ctx.env.opencode_config_path().exists());

    let result = install_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    assert_eq!(result.action, "installed");
    let statuses = get_mcp_status(&ctx.env, &ctx.root).unwrap();
    let status = statuses
        .iter()
        .find(|item| item.id == "playwright" && item.agent == Agent::OpenCode)
        .unwrap();
    assert_eq!(status.state, McpInstallState::Current);

    let again = install_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    assert_eq!(again.action, "already-current");

    // Modify the managed entry outside Nix -> modified + conflict + update restores.
    let adapter = create_open_code_mcp_adapter(ctx.env.clone());
    let mut tampered = find_mcp_entry("playwright").unwrap().server;
    tampered.timeout = Some(1);
    adapter.write_server("playwright", &tampered).unwrap();
    let statuses = get_mcp_status(&ctx.env, &ctx.root).unwrap();
    assert_eq!(
        statuses
            .iter()
            .find(|item| item.id == "playwright" && item.agent == Agent::OpenCode)
            .unwrap()
            .state,
        McpInstallState::Modified
    );
    let plan = preview_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    assert_eq!(plan.action, McpPlanAction::Conflict);
    assert!(plan.reason.unwrap().contains("modified outside Nix"));
    let updated = update_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    assert_eq!(updated.action, "updated");
    let stored = adapter.read_server("playwright").unwrap().unwrap();
    assert_eq!(
        hash_server(&stored),
        hash_server(&serde_json::to_value(find_mcp_entry("playwright").unwrap().server).unwrap())
    );

    remove_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    assert!(adapter.read_server("playwright").unwrap().is_none());
}

#[test]
fn mcp_install_requires_prerequisites_and_protects_user_owned_entries() {
    let ctx = test_context();
    let error = install_mcp(&ctx.env, &ctx.root, "engram", Agent::OpenCode).unwrap_err();
    assert!(error.to_string().contains("Missing prerequisite"));
    let plan = preview_mcp(&ctx.env, &ctx.root, "codegraph", Agent::Codex).unwrap();
    assert!(!plan.prerequisites.satisfied);

    // File prerequisite satisfied.
    support::write_file(
        &ctx.root
            .join("node_modules")
            .join("@astudioplus")
            .join("codegraph-mcp")
            .join("bin")
            .join("codegraph-mcp.js"),
        "#!/usr/bin/env node\n",
    );
    let plan = preview_mcp(&ctx.env, &ctx.root, "codegraph", Agent::Codex).unwrap();
    assert_eq!(plan.action, McpPlanAction::Install);
    assert!(plan.prerequisites.satisfied);

    // Same-name user-owned server is a conflict, never overwritten.
    support::write_file(
        &ctx.env.codex_config_path(),
        "[mcp_servers.codegraph]\ncommand = \"custom\"\n",
    );
    let plan = preview_mcp(&ctx.env, &ctx.root, "codegraph", Agent::Codex).unwrap();
    assert_eq!(plan.action, McpPlanAction::Conflict);
    assert!(plan.reason.unwrap().contains("not managed by Nix"));
    let error = install_mcp(&ctx.env, &ctx.root, "codegraph", Agent::Codex).unwrap_err();
    assert!(error.to_string().contains("not managed by Nix"));
}

#[test]
fn command_prerequisite_version_probe_reads_output() {
    let mut ctx = test_context();
    let _path = create_fake_command(&mut ctx.env, "probe-tool", "probe-tool 26.13.0");
    let version =
        probe_command_version(&ctx.env, "probe-tool", &["--version".to_string()]).unwrap();
    assert_eq!(format_version(&version), "26.13.0");
    assert!(probe_command_version(&ctx.env, "missing-tool-xyz", &[]).is_none());
}
