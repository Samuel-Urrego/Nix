mod support;

use nix_core::mcp::{find_mcp_entry, install_mcp, preview_mcp, remove_mcp, McpAgentAdapter};
use nix_core::paths::Agent;
use nix_core::phoenix::{detect_phoenix, is_phoenix_managed_mcp, phoenix_status_json};
use support::{test_context, write_file};

#[test]
fn detection_is_false_without_phoenix_markers() {
    let ctx = test_context();
    let detection = detect_phoenix(&ctx.root, &ctx.env);
    assert!(!detection.present);
    assert!(!detection.phoenix_dir);
    assert!(detection.markers.is_empty());
    assert!(detection.doctor_lines().is_empty());
    let json = phoenix_status_json(&detection).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["present"], serde_json::json!(false));
}

#[test]
fn detection_reports_tasks_notes_settings_and_phoenix_mcp_registration() {
    let ctx = test_context();
    write_file(&ctx.root.join(".phoenix").join("tasks.md"), "# Tareas\n");
    write_file(&ctx.root.join(".phoenix").join("notes.md"), "scratch\n");
    write_file(&ctx.root.join("phoenix-settings.json"), "{\"run\":[]}\n");
    write_file(
        &ctx.root.join("opencode.json"),
        r#"{"mcp":{"phoenix-tasks":{"type":"local","command":["node","mcp-tasks.mjs"]}}}"#,
    );
    let detection = detect_phoenix(&ctx.root, &ctx.env);
    assert!(detection.present);
    assert!(detection.phoenix_dir);
    assert_eq!(detection.tasks_path.as_deref(), Some(".phoenix/tasks.md"));
    assert_eq!(detection.notes_path.as_deref(), Some(".phoenix/notes.md"));
    assert_eq!(
        detection.settings_path.as_deref(),
        Some("phoenix-settings.json")
    );
    assert!(detection.mcp_tasks_registered);
    assert!(!detection.mcp_debug_registered);
    let lines = detection.doctor_lines().join("\n");
    assert!(lines.contains("Phoenix: detected"));
    assert!(lines.contains("Tasks board: .phoenix/tasks.md"));
    assert!(lines.contains("MCP: phoenix-tasks=registered, phoenix-debug=absent"));
    let json = phoenix_status_json(&detection).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["mcpTasksRegistered"], serde_json::json!(true));
}

#[test]
fn detection_honors_phoenix_project_dir_and_global_debug_mcp() {
    let ctx = test_context();
    write_file(
        &ctx.env.opencode_config_path(),
        r#"{"mcp":{"phoenix-debug":{"type":"local","command":["node","debug.mjs"]}}}"#,
    );
    let mut env = ctx.env.clone();
    env.set("PHOENIX_PROJECT_DIR", "P:\\example");
    let detection = detect_phoenix(&ctx.root, &env);
    assert!(detection.present);
    assert!(detection.mcp_debug_registered);
    assert!(!detection.mcp_tasks_registered);
}

#[test]
fn phoenix_mcp_names_are_reserved_and_preserved_across_nix_edits() {
    for id in ["phoenix-tasks", "phoenix-debug", "phoenix-future"] {
        assert!(is_phoenix_managed_mcp(id));
    }
    assert!(!is_phoenix_managed_mcp("playwright"));

    let ctx = test_context();
    let config_path = ctx.env.opencode_config_path();
    support::write_file(
        &config_path,
        r#"{
  "mcp": {
    "phoenix-tasks": { "type": "local", "command": ["node", "tasks.mjs"] },
    "engram": { "type": "local", "command": ["engram", "mcp"] }
  }
}
"#,
    );
    let error = preview_mcp(&ctx.env, &ctx.root, "phoenix-tasks", Agent::OpenCode).unwrap_err();
    assert!(error.to_string().contains("owned by Phoenix"));
    let error = install_mcp(&ctx.env, &ctx.root, "phoenix-debug", Agent::OpenCode).unwrap_err();
    assert!(error.to_string().contains("owned by Phoenix"));
    let error = remove_mcp(&ctx.env, &ctx.root, "phoenix-tasks", Agent::OpenCode).unwrap_err();
    assert!(error.to_string().contains("owned by Phoenix"));

    install_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert!(raw.contains("\"phoenix-tasks\""));
    assert!(raw.contains("tasks.mjs"));
    assert!(raw.contains("playwright"));
    let adapter = nix_core::mcp::create_open_code_mcp_adapter(ctx.env.clone());
    let stored = adapter.read_server("phoenix-tasks").unwrap().unwrap();
    assert_eq!(stored["command"][1], serde_json::json!("tasks.mjs"));

    remove_mcp(&ctx.env, &ctx.root, "playwright", Agent::OpenCode).unwrap();
    let raw = std::fs::read_to_string(&config_path).unwrap();
    assert!(raw.contains("\"phoenix-tasks\""));
    assert!(!raw.contains("\"playwright\""));
    assert!(find_mcp_entry("phoenix-tasks").is_none());
    let entry = find_mcp_entry("playwright").unwrap();
    assert_eq!(entry.supported_agents, vec![Agent::OpenCode, Agent::Codex]);
}
