mod support;

use std::io::Write;
use std::process::{Command, Stdio};

use nix_core::assets::SECURITY_HOOK_FILES;
use nix_core::security::{
    evaluate_destructive_command, evaluate_windows_destructive_command, hook_shell_for_tool,
    SecurityDecisionAction, SecurityHooksInstaller, SecurityHooksPlanAction, SecurityShell,
    SupportedShell, CODEX_MATCHER, RUNTIME_FILES,
};
use serde_json::json;
use support::{test_context, write_file};

fn action(decision: &nix_core::security::SecurityDecision) -> SecurityDecisionAction {
    decision.action
}

#[test]
fn security_policy_blocks_broad_deletion_across_supported_windows_shells() {
    for command in [
        "Remove-Item -Recurse -Force C:\\",
        "Remove-Item -Recurse C:\\Windows",
        "ri -Recurse C:\\Users",
        "rd /s /q C:\\",
        "del /s C:\\Windows",
        "rd /s /q",
        "rm -rf /",
        "rm -rf *",
        "rm --recursive /",
        "command1 && rm -rf C:/",
    ] {
        let decision = evaluate_windows_destructive_command(command);
        assert_eq!(
            action(&decision),
            SecurityDecisionAction::Block,
            "expected block for {command}: {decision:?}"
        );
        assert_eq!(decision.rule, Some("broad-file-deletion"));
    }
    assert_eq!(
        action(&evaluate_destructive_command(
            SupportedShell::PowerShell,
            "Remove-Item -Recurse -Force C:\\"
        )),
        SecurityDecisionAction::Block
    );
    assert_eq!(
        action(&evaluate_destructive_command(
            SupportedShell::Cmd,
            "rd /s /q C:\\"
        )),
        SecurityDecisionAction::Block
    );
    assert_eq!(
        action(&evaluate_destructive_command(
            SupportedShell::GitBash,
            "rm -rf /"
        )),
        SecurityDecisionAction::Block
    );
}

#[test]
fn security_policy_allows_benign_and_quoted_commands() {
    let allow_cases = [
        "echo hello",
        "Remove-Item -Recurse .\\build",
        "Remove-Item -Force .\\file.txt",
        "rd /q C:\\",
        "del /q C:\\temp\\file.txt",
        "rm -r ./dist",
        "rm -f file.txt",
        "Write-Output \"Remove-Item -Recurse -Force C:\\temp\"",
        "echo rm -rf /",
        "git status",
    ];
    for command in allow_cases {
        let decision = evaluate_windows_destructive_command(command);
        assert_eq!(
            action(&decision),
            SecurityDecisionAction::Allow,
            "expected allow for {command}: {decision:?}"
        );
    }
    assert_eq!(
        action(&evaluate_destructive_command(
            SupportedShell::PowerShell,
            "   "
        )),
        SecurityDecisionAction::Allow
    );
}

#[test]
fn security_policy_blocks_unscoped_destructive_sql_and_allows_scoped() {
    for command in [
        "psql -c \"DROP TABLE users\"",
        "mysql --execute \"TRUNCATE TABLE orders\"",
        "sqlcmd -Q \"DELETE FROM users\"",
        "mariadb -e \"UPDATE users SET active = 0\"",
        "psql -c \"/* comment */ DROP SCHEMA public;\"",
    ] {
        let decision = evaluate_windows_destructive_command(command);
        assert_eq!(
            action(&decision),
            SecurityDecisionAction::Block,
            "expected sql block for {command}: {decision:?}"
        );
        assert_eq!(decision.rule, Some("destructive-sql"));
    }
    for command in [
        "psql -c \"UPDATE users SET active = 0 WHERE id = 1\"",
        "mysql -e \"DELETE FROM users WHERE id = 1\"",
        "psql -c \"SELECT * FROM users\"",
        "psql -c \"SHOW TABLES\"",
        "git status",
    ] {
        assert_eq!(
            action(&evaluate_windows_destructive_command(command)),
            SecurityDecisionAction::Allow,
            "expected sql allow for {command}"
        );
    }
}

#[test]
fn security_policy_reports_unsupported_encoded_and_dynamic_commands() {
    for command in [
        "powershell -EncodedCommand abc",
        "pwsh -enc abc",
        "$(rm -rf /)",
        "echo `whoami`",
        "echo hi | sh",
        "Remove-Item -Recurse -Force \"unbalanced",
    ] {
        let decision = evaluate_windows_destructive_command(command);
        assert_eq!(
            action(&decision),
            SecurityDecisionAction::Unsupported,
            "expected unsupported for {command}: {decision:?}"
        );
    }
    assert_eq!(
        hook_shell_for_tool("Bash"),
        Some(SecurityShell::WindowsAuto)
    );
    assert_eq!(
        hook_shell_for_tool("PowerShell"),
        Some(SecurityShell::PowerShell)
    );
    assert_eq!(hook_shell_for_tool("Cmd"), Some(SecurityShell::Cmd));
    assert_eq!(hook_shell_for_tool("Read"), None);
}

#[test]
fn security_hooks_installer_preview_install_status_and_uninstall() {
    let ctx = test_context();
    let hooks_path = ctx.env.codex_hooks_path();
    write_file(
        &hooks_path,
        &serde_json::to_string_pretty(&json!({
            "userKey": true,
            "hooks": {
                "PreToolUse": [
                    { "matcher": "Read", "hooks": [{ "type": "command", "command": "user-hook" }] }
                ]
            }
        }))
        .unwrap(),
    );
    let installer = SecurityHooksInstaller::new(ctx.env.clone());
    let plan = installer.preview(&ctx.root);
    assert_eq!(plan.action, SecurityHooksPlanAction::Install);
    assert_eq!(plan.targets.codex, hooks_path.to_string_lossy());
    assert!(plan.targets.opencode.contains("nix-ai-security"));
    assert_eq!(
        plan.targets.shells,
        vec!["PowerShell", "cmd.exe", "Git Bash/MSYS"]
    );
    assert!(!hooks_path.to_string_lossy().contains("nix-ai-security"));

    let status = installer.status(&ctx.root);
    assert!(!status.enabled);
    assert!(!status.codex_enabled && !status.opencode_enabled);

    let result = installer.install(&ctx.root).unwrap();
    assert_eq!(result, "installed");
    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&hooks_path).unwrap()).unwrap();
    assert_eq!(config["userKey"], json!(true));
    let entries = config["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["matcher"], json!("Read"));
    assert_eq!(entries[1]["matcher"], json!(CODEX_MATCHER));
    let managed_command = entries[1]["hooks"][0]["command"].as_str().unwrap();
    assert!(managed_command.starts_with("node \""));
    assert!(managed_command.ends_with("codex-hook-runtime.js\""));

    let codex_assets = ctx.env.codex_home().join("hooks").join("nix-ai-security");
    let opencode_assets = ctx.env.opencode_plugins_directory().join("nix-ai-security");
    for file in RUNTIME_FILES {
        assert!(codex_assets.join(file).exists(), "missing codex {file}");
        assert!(
            opencode_assets.join(file).exists(),
            "missing opencode {file}"
        );
    }

    let status = installer.status(&ctx.root);
    assert!(status.enabled && status.codex_enabled && status.opencode_enabled);
    assert_eq!(
        installer.preview(&ctx.root).action,
        SecurityHooksPlanAction::AlreadyCurrent
    );
    assert_eq!(installer.install(&ctx.root).unwrap(), "already-current");

    installer.uninstall(&ctx.root).unwrap();
    assert!(!codex_assets.exists());
    assert!(!opencode_assets.exists());
    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&hooks_path).unwrap()).unwrap();
    assert_eq!(config["userKey"], json!(true));
    let entries = config["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["matcher"], json!("Read"));
    assert!(!installer.status(&ctx.root).enabled);
}

#[test]
fn security_hooks_installer_refuses_malformed_or_modified_targets() {
    let ctx = test_context();
    let hooks_path = ctx.env.codex_hooks_path();
    write_file(&hooks_path, "{ broken json");
    let installer = SecurityHooksInstaller::new(ctx.env.clone());
    let plan = installer.preview(&ctx.root);
    assert_eq!(plan.action, SecurityHooksPlanAction::Conflict);
    assert!(plan.reason.unwrap().contains("malformed JSON"));
    assert!(installer.install(&ctx.root).is_err());
    assert_eq!(
        std::fs::read_to_string(&hooks_path).unwrap(),
        "{ broken json"
    );

    std::fs::remove_file(&hooks_path).unwrap();
    let opencode_assets = ctx.env.opencode_plugins_directory().join("nix-ai-security");
    write_file(&opencode_assets.join("opencode-plugin.js"), "modified");
    let plan = installer.preview(&ctx.root);
    assert_eq!(plan.action, SecurityHooksPlanAction::Conflict);
    assert!(plan.reason.unwrap().contains("unowned or modified files"));

    // A modified owned asset blocks removal.
    std::fs::remove_dir_all(&opencode_assets).unwrap();
    installer.install(&ctx.root).unwrap();
    write_file(
        &ctx.env
            .codex_home()
            .join("hooks")
            .join("nix-ai-security")
            .join("security-policy.js"),
        "modified",
    );
    let error = installer.uninstall(&ctx.root).unwrap_err();
    assert!(error.to_string().contains("modified security hook file"));
}

#[test]
fn embedded_hook_runtime_assets_are_executable_by_node() {
    let node_ok = Command::new("node")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !node_ok {
        return;
    }
    assert_eq!(SECURITY_HOOK_FILES.len(), 6);
    let dir = tempfile::tempdir().unwrap();
    for (name, contents) in SECURITY_HOOK_FILES {
        std::fs::write(dir.path().join(name), contents).unwrap();
    }
    // package.json marks the hook files as ESM, mirroring the installed layout.
    std::fs::write(dir.path().join("package.json"), "{\"type\":\"module\"}").unwrap();
    let script = dir.path().join("codex-hook-runtime.js");
    let run = |payload: &str| -> (i32, String, String) {
        let mut child = Command::new("node")
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn node");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(payload.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    };
    let (code, stdout, stderr) = run(&json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": { "command": "rm -rf /" }
    })
    .to_string());
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(stdout.contains("permissionDecision"));
    assert!(stdout.contains("deny"));

    let (code, stdout, _stderr) = run(&json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": { "command": "echo hello" }
    })
    .to_string());
    assert_eq!(code, 0);
    assert!(stdout.trim().is_empty());
}
