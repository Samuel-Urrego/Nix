use std::path::{Path, PathBuf};

use nix_core::agents::{
    get_specialist_agent_status, install_specialist_agent, list_models_for,
    parse_codex_config_models, parse_model_lines, parse_opencode_config_models,
    preview_specialist_agent, remove_specialist_agent, scaffold_project_agent,
    specialist_agent_catalog, update_specialist_agent, AgentInstallerOptions,
    SpecialistAgentAction, SpecialistAgentState,
};
use nix_core::architecture::recommend_architecture;
use nix_core::commands::{
    get_command_availability, install_agent_commands, is_workflow_command_id,
    remove_agent_commands, resolve_command_availability, run_workflow_command,
    workflow_command_catalog,
};
use nix_core::components::{
    component_catalog, get_component, CodexSkillAdapter, LifecycleOperation, LifecyclePlanAction,
};
use nix_core::config::{
    load_nix_config, load_stack_state, save_stack_state, write_default_nix_config, ConfigOverrides,
    StackState, WorkflowSettings,
};
use nix_core::detection::detect_agent_targets;
use nix_core::error::{NixError, Result};
use nix_core::mcp::{
    find_mcp_entry, get_mcp_status, install_mcp, mcp_catalog, preview_mcp, remove_mcp, update_mcp,
};
use nix_core::paths::{absolute_path, relative_inside, Agent, Environment};
use nix_core::phoenix::{detect_phoenix, phoenix_status_json};
use nix_core::release::{
    create_release_manifest, load_release_manifest, verify_release_manifest,
    CreateReleaseManifestOptions, ReleaseCompatibility, VerifyReleaseManifestOptions,
};
use nix_core::reviewers::{builtin_reviewers, load_reviewers, run_reviewers};
use nix_core::security::{SecurityHooksInstaller, SecurityHooksPlanAction};
use nix_core::security_scan::scan_agent_surface;
use nix_core::skills::{
    adopt_skill, describe_skill_source, find_skill_entry, find_skill_profile, get_skill_status,
    global_skill_target_path, install_skill, local_skill_files, preview_skill,
    preview_skill_adoption, remove_skill, skill_profiles, update_skill, SkillAdoptionAction,
    SkillCatalogEntry, SkillInstallerOptions, SkillPlanAction,
};
use nix_core::stack::{scan_repository, stack_inventory};
use nix_core::system::{
    create_upgrade_plan, has_flag, parse_architecture_selection_args, project_metadata,
    read_option, require_yes, run_configured_upgrade,
};
use nix_core::workflows::{
    advance_workflow, create_workflow, describe_next_action, is_workflow_kind,
    list_workflow_records, load_workflow_record, save_workflow_record, skip_workflow_step,
    WorkflowKind, WorkflowRecord, WorkflowStatus, WorkflowStepStatus,
};

pub fn run(args: &[String], env: &Environment) -> Result<i32> {
    let Some(command) = args.first().map(|value| value.as_str()) else {
        return crate::tui::run_tui(env);
    };
    if command == "--version" || command == "-v" {
        println!("{}", project_metadata().version);
        return Ok(0);
    }
    let tail = &args[1..];
    match command {
        "version" => {
            println!("{}", project_metadata().version);
            Ok(0)
        }
        "upgrade" => upgrade_nix(env),
        "doctor" => print_doctor(tail, env),
        "phoenix:status" => print_phoenix_status(tail, env),
        command if command.starts_with("review:") || command.starts_with("judgment:") => {
            crate::review_cli::run(command, tail, env)
        }
        "config:init" => init_config_command(tail, env),
        "reviewers:list" => print_reviewers(tail, env),
        "reviewers:run" => run_reviewers_command(tail, env),
        "arch:select" => print_architecture_selection(tail),
        "component" => manage_component(tail, env),
        "security:hooks" => manage_security_hooks(tail, env),
        "security:scan" => run_security_scan(tail, env),
        "workflow:configure" => configure_workflows(tail, env),
        "workflow:status" => print_workflow_status(tail, env),
        "workflow:start" => start_workflow(tail, env),
        "workflow:advance" => advance_workflow_command(tail, env),
        "workflow:skip" => skip_workflow_command(tail, env),
        "workflow:resume" => resume_workflow(tail, env),
        "workflow:commands" => print_workflow_commands(tail, env),
        "workflow:command" => run_workflow_command_cli(tail, env),
        "workflow:install-commands" => install_workflow_commands(tail, env),
        "mcp:list" => print_mcp_catalog(tail),
        "mcp:status" => print_mcp_status(tail, env),
        "mcp:preview" => preview_mcp_command(tail, env),
        "mcp:install" => install_mcp_command(tail, env),
        "mcp:update" => update_mcp_command(tail, env),
        "mcp:remove" => remove_mcp_command(tail, env),
        "skill:list" => print_skill_catalog(env, tail),
        "skill:profiles" => print_skill_profiles(tail),
        "skill:profile" => apply_skill_profile(tail, env),
        "skill:status" => print_skill_status(tail, env),
        "skill:preview" => preview_skill_command(tail, env),
        "skill:install" => install_skill_command(tail, env),
        "skill:adopt" => adopt_skill_command(tail, env),
        "skill:update" => update_skill_command(tail, env),
        "skill:remove" => remove_skill_command(tail, env),
        "agent:list" => print_agent_catalog(tail),
        "agent:status" => print_agent_status(tail, env),
        "agent:preview" => preview_specialist_agent_command(tail, env),
        "agent:install" => install_specialist_agent_command(tail, env),
        "agent:update" => update_specialist_agent_command(tail, env),
        "agent:remove" => remove_specialist_agent_command(tail, env),
        "skill:new" => new_skill_command(tail, env),
        "agent:new" => new_agent_command(tail, env),
        "release:manifest" => release_manifest_command(tail),
        "release:verify" => verify_release_command(tail),
        "help" => {
            print_help(env);
            Ok(0)
        }
        _ => {
            eprintln!("Unknown command: {command}");
            eprintln!();
            print_help(env);
            Ok(1)
        }
    }
}

fn upgrade_nix(env: &Environment) -> Result<i32> {
    let metadata = project_metadata();
    let configured = env.get("NIX_AI_UPGRADE_COMMAND").map(str::to_string);
    let plan = create_upgrade_plan(configured.clone());
    println!(
        "Upgrading {} to the latest published version.",
        metadata.package_name
    );
    println!("Command: {}", plan.command_line);
    println!();
    let outcome = run_configured_upgrade(&plan, configured.as_deref());
    if outcome.exit_code != 0 {
        if let Some(failure) = outcome.failure {
            eprintln!("Upgrade failed: {failure}");
        }
        eprintln!(
            "Upgrade failed with exit code {}. Run the printed command manually to see the output.",
            outcome.exit_code
        );
        return Ok(outcome.exit_code);
    }
    println!();
    println!("Upgrade finished. Confirm it with: nix-ai --version");
    Ok(0)
}

fn resolve_root_from_args(args: &[String]) -> PathBuf {
    absolute_path(Path::new(read_option(args, "root").unwrap_or(".")))
}

fn release_manifest_command(args: &[String]) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let dist_option = read_option(args, "dist").unwrap_or("dist");
    let dist_directory = if Path::new(dist_option).is_absolute() {
        absolute_path(Path::new(dist_option))
    } else {
        root.join(dist_option)
    };
    let out_file = {
        let raw = read_option(args, "out").unwrap_or("dist/release-manifest.json");
        if Path::new(raw).is_absolute() {
            PathBuf::from(raw)
        } else {
            root.join(raw)
        }
    };
    let excluded = relative_inside(&dist_directory, &out_file);
    let manifest = create_release_manifest(&CreateReleaseManifestOptions {
        dist_directory,
        version: project_metadata().version.to_string(),
        generated_at: None,
        excluded_paths: excluded.into_iter().collect(),
    })?;
    if has_flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&manifest)?);
        return Ok(0);
    }
    let _ = nix_core::release::write_release_manifest(&manifest, &out_file)?;
    println!("Release manifest: {}", out_file.display());
    println!("Version: {}", manifest.version);
    println!("Files: {}", manifest.files.len());
    Ok(0)
}

fn verify_release_command(args: &[String]) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let dist_raw = read_option(args, "dist").unwrap_or("dist");
    let dist_directory = if Path::new(dist_raw).is_absolute() {
        PathBuf::from(dist_raw)
    } else {
        root.join(dist_raw)
    };
    let manifest_raw = read_option(args, "manifest").unwrap_or("dist/release-manifest.json");
    let manifest_file = if Path::new(manifest_raw).is_absolute() {
        PathBuf::from(manifest_raw)
    } else {
        root.join(manifest_raw)
    };
    let excluded = relative_inside(&dist_directory, &manifest_file);
    let manifest = load_release_manifest(&manifest_file)?;
    let result = verify_release_manifest(
        &dist_directory,
        &manifest,
        &VerifyReleaseManifestOptions {
            excluded_paths: excluded.into_iter().collect(),
        },
    )?;
    if has_flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else if result.ok {
        println!("Release manifest verified.");
    } else {
        eprintln!("Release verification failed.");
        for file in &result.missing {
            eprintln!("  missing: {file}");
        }
        for file in &result.modified {
            eprintln!("  modified: {file}");
        }
        for file in &result.extra {
            eprintln!("  extra: {file}");
        }
    }
    Ok(if result.ok { 0 } else { 1 })
}

fn print_doctor(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let loaded = load_nix_config(&root, env)?;
    let reviewers_loaded = load_reviewers(env, &root)?;
    let stack_state = load_stack_state(&env.stack_state_path());
    let stack_state_status = match &stack_state {
        Ok(state) => format!(
            "valid (schema {}, {} selected)",
            state.schema_version,
            state.selected_components.len()
        ),
        Err(error) => format!("invalid ({error})"),
    };
    let metadata = project_metadata();
    let phoenix = detect_phoenix(&root, env);
    if has_flag(args, "--json") {
        let compatibility = ReleaseCompatibility::current();
        let stack_preferences = match &stack_state {
            Ok(state) => serde_json::json!({
                "valid": true,
                "schemaVersion": state.schema_version,
                "selected": state.selected_components.len(),
                "path": env.stack_state_path().to_string_lossy(),
            }),
            Err(error) => serde_json::json!({
                "valid": false,
                "error": error.to_string(),
                "path": env.stack_state_path().to_string_lossy(),
            }),
        };
        let workflows = match &stack_state {
            Ok(state) => serde_json::json!({
                "sdd": state.workflows.sdd,
                "tdd": state.workflows.tdd,
            }),
            Err(_) => serde_json::Value::Null,
        };
        let report = serde_json::json!({
            "name": metadata.name,
            "version": metadata.version,
            "runtime": metadata.runtime,
            "packageManager": metadata.package_manager,
            "projectRoot": root.to_string_lossy(),
            "nixHome": env.nix_home().to_string_lossy(),
            "builtinReviewers": builtin_reviewers().len(),
            "loadedReviewers": reviewers_loaded.reviewers.len(),
            "stackDomains": stack_inventory().len(),
            "configSource": loaded.source,
            "compatibility": {
                "stackStateSchema": compatibility.stack_state_schema,
                "configFile": compatibility.config_file,
                "runtime": compatibility.runtime,
            },
            "stackPreferences": stack_preferences,
            "workflows": workflows,
            "reviewerSources": reviewers_loaded.sources,
            "defaultArchitecture": loaded.config.default_architecture,
            "phoenix": serde_json::from_str::<serde_json::Value>(&phoenix_status_json(&phoenix)?)?,
            "status": "bootstrap-ready",
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    println!("{} doctor", metadata.name);
    println!();
    println!("Project context: {}", root.display());
    println!("Nix home: {}", env.nix_home().display());
    println!("Version: {}", metadata.version);
    println!("Runtime: {}", metadata.runtime);
    println!("Package manager: {}", metadata.package_manager);
    println!("Built-in reviewers: {}", builtin_reviewers().len());
    println!("Loaded reviewers: {}", reviewers_loaded.reviewers.len());
    println!("Stack domains: {}", stack_inventory().len());
    println!("Config source: {}", loaded.source);
    println!(
        "Release compatibility: state schema {}, config {}, runtime {}",
        ReleaseCompatibility::current().stack_state_schema,
        ReleaseCompatibility::current().config_file,
        ReleaseCompatibility::current().runtime
    );
    println!("Stack preferences: {stack_state_status}");
    println!(
        "Stack preferences path: {}",
        env.stack_state_path().display()
    );
    match &stack_state {
        Ok(state) => println!(
            "Workflows: SDD {}, TDD {}",
            if state.workflows.sdd {
                "enabled"
            } else {
                "disabled"
            },
            if state.workflows.tdd {
                "enabled"
            } else {
                "disabled"
            }
        ),
        Err(_) => println!("Workflows: unavailable (stack preferences are invalid)"),
    }
    println!("Reviewer sources: {}", reviewers_loaded.sources.join(", "));
    println!(
        "Default architecture: {}",
        loaded.config.default_architecture
    );
    for line in phoenix.doctor_lines() {
        println!("{line}");
    }
    println!();
    println!("Status: bootstrap-ready");
    Ok(0)
}

fn run_security_scan(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let report = scan_agent_surface(&root, env)?;
    if has_flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(if report.ok() { 0 } else { 1 });
    }
    println!("Security scan");
    println!("Root: {}", report.root);
    println!("Scanned files: {}", report.scanned_files);
    println!(
        "Findings: {} error(s), {} warning(s)",
        report.error_count, report.warning_count
    );
    for finding in &report.findings {
        println!(
            "- [{}] {} at {}: {}",
            finding.severity, finding.rule, finding.path, finding.message
        );
    }
    if !report.ok() {
        eprintln!("Security scan found blocking diagnostics.");
    }
    Ok(if report.ok() { 0 } else { 1 })
}

fn print_phoenix_status(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let detection = detect_phoenix(&root, env);
    if has_flag(args, "--json") {
        println!("{}", phoenix_status_json(&detection)?);
        return Ok(0);
    }
    println!("Phoenix status");
    println!("Project context: {}", detection.root);
    if !detection.present {
        println!("Detected: no");
        return Ok(0);
    }
    println!("Detected: yes");
    println!(
        "Markers: {}",
        if detection.markers.is_empty() {
            "none".to_string()
        } else {
            detection.markers.join(", ")
        }
    );
    for line in detection.doctor_lines().into_iter().skip(1) {
        println!("{line}");
    }
    Ok(0)
}

fn init_config_command(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let project_name = root
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| root.to_string_lossy().to_string());
    let config_path = write_default_nix_config(
        &root,
        &ConfigOverrides {
            project_name: Some(project_name),
            scan_roots: Some(vec![".".to_string()]),
            preferred_test_root: Some("tests".to_string()),
            ..ConfigOverrides::default()
        },
        env,
    )?;
    println!("Nix global config initialized");
    println!();
    println!("Project context: {}", root.display());
    println!("Nix home: {}", env.nix_home().display());
    println!("Config: {config_path}");
    Ok(0)
}

fn print_reviewers(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let loaded = load_reviewers(env, &root)?;
    println!("Loaded reviewers");
    println!("Root: {}", root.display());
    println!("Sources: {}", loaded.sources.join(", "));
    println!();
    for reviewer in &loaded.reviewers {
        println!("- {} [{:?}]", reviewer.name, reviewer.category);
        println!("  id: {}", reviewer.id);
        println!("  goal: {}", reviewer.goal);
        println!("  appliesTo: {}", reviewer.applies_to.join(", "));
        println!();
    }
    Ok(0)
}

fn run_reviewers_command(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let loaded = load_reviewers(env, &root)?;
    let scan = scan_repository(&root)?;
    let reports = run_reviewers(&loaded.reviewers, &scan);
    println!("Reviewer run");
    println!();
    println!("Root: {}", scan.root);
    println!(
        "Tags: {}",
        if scan.tags.is_empty() {
            "none".to_string()
        } else {
            scan.tags.join(", ")
        }
    );
    println!("Probable architecture: {}", scan.probable_architecture);
    println!("Applicable reviewers: {}", reports.len());
    println!();
    if reports.is_empty() {
        println!("No reviewers applied to the current repository context.");
        return Ok(0);
    }
    for report in &reports {
        println!("- {}", report.reviewer.name);
        println!("  category: {:?}", report.reviewer.category);
        println!("  verdict: {}", report.verdict.as_str());
        for finding in &report.findings {
            println!("  [{}] {}", finding.severity.as_str(), finding.message);
        }
        println!();
    }
    Ok(0)
}

fn print_architecture_selection(args: &[String]) -> Result<i32> {
    let input = parse_architecture_selection_args(args);
    let recommendations = recommend_architecture(&input);
    println!("Architecture selection");
    println!();
    println!("Project type: {}", input.project_type);
    println!("Complexity: {}", input.complexity.as_str());
    println!("Team size: {}", input.team_size.as_str());
    println!();
    for recommendation in recommendations {
        println!("- {}", recommendation.name);
        println!("  id: {}", recommendation.id);
        println!("  fitFor: {}", recommendation.fit_for.join(", "));
        println!("  avoidWhen: {}", recommendation.avoid_when.join(", "));
        println!();
    }
    Ok(0)
}

fn manage_component(args: &[String], env: &Environment) -> Result<i32> {
    let operation = read_option(args, "action").unwrap_or("preview");
    let component_id = read_option(args, "component").unwrap_or("skill.nix-core");
    let root = resolve_root_from_args(args);
    let supported = [
        "preview",
        "install",
        "update",
        "backup",
        "restore",
        "uninstall",
        "list-backups",
    ];
    if !supported.contains(&operation) {
        return Err(NixError::new(format!(
            "Unsupported component action: {operation}"
        )));
    }
    let adapter = CodexSkillAdapter::new(env.clone(), None);
    let backup_id = read_option(args, "backup");
    let name = component_catalog()
        .into_iter()
        .find(|item| item.id == component_id)
        .map(|item| item.name)
        .unwrap_or_else(|| component_id.to_string());
    if operation == "preview" {
        let plan = adapter.preview(&root, component_id, LifecycleOperation::Install, None)?;
        println!(
            "{} {}",
            if plan.action == LifecyclePlanAction::Install {
                "Would install".to_string()
            } else {
                format!("Preview: {}", plan.action.as_str())
            },
            name
        );
        println!("Target: {}", plan.target_path);
        if let Some(reason) = plan.reason {
            println!("Reason: {reason}");
        }
        return Ok(if plan.action == LifecyclePlanAction::Conflict {
            1
        } else {
            0
        });
    }
    if operation == "list-backups" {
        let backups = adapter.list_backups(component_id)?;
        if backups.is_empty() {
            println!("No backups found.");
        }
        for item in backups {
            println!("{}  {}  {}", item.backup_id, item.version, item.created_at);
        }
        return Ok(0);
    }
    if !has_flag(args, "--yes") {
        return Err(NixError::new(format!(
            "Action '{operation}' changes global agent files. Re-run with --yes to confirm."
        )));
    }
    let result = match operation {
        "install" => adapter.install(&root, component_id)?,
        "update" => adapter.update(&root, component_id)?,
        "backup" => adapter.backup(&root, component_id)?,
        "restore" => adapter.restore(&root, component_id, backup_id.unwrap_or(""))?,
        _ => adapter.uninstall(&root, component_id)?,
    };
    println!(
        "{} {}",
        if result.action.as_str() == "installed" {
            "Installed".to_string()
        } else {
            result.action.as_str().to_string()
        },
        name
    );
    println!("Target: {}", result.target_path);
    if let Some(backup) = result.backup_id {
        println!("Backup: {backup}");
    }
    Ok(0)
}

fn manage_security_hooks(args: &[String], env: &Environment) -> Result<i32> {
    let action = read_option(args, "action").unwrap_or("preview");
    if !["preview", "status", "install", "uninstall"].contains(&action) {
        return Err(NixError::new(format!(
            "Unsupported security hook action: {action}"
        )));
    }
    let root = resolve_root_from_args(args);
    let installer = SecurityHooksInstaller::new(env.clone());
    if action == "status" {
        let status = installer.status(&root);
        if has_flag(args, "--json") {
            let report = serde_json::json!({
                "root": root.to_string_lossy(),
                "nixHome": env.nix_home().to_string_lossy(),
                "enabled": status.enabled,
                "codexEnabled": status.codex_enabled,
                "opencodeEnabled": status.opencode_enabled,
                "shells": ["PowerShell", "cmd.exe", "Git Bash/MSYS"],
            });
            println!("{}", serde_json::to_string_pretty(&report)?);
            return Ok(0);
        }
        println!("Scope: global");
        println!("Project context: {}", root.display());
        println!("Nix home: {}", env.nix_home().display());
        println!(
            "Codex: {}",
            if status.codex_enabled {
                "enabled"
            } else {
                "disabled"
            }
        );
        println!(
            "OpenCode V1/V2: {}",
            if status.opencode_enabled {
                "enabled"
            } else {
                "disabled"
            }
        );
        println!("Shell coverage: PowerShell, cmd.exe, Git Bash/MSYS");
        return Ok(0);
    }
    if action == "preview" {
        let plan = installer.preview(&root);
        println!("Security hooks: {}", plan.action.as_str());
        println!("Codex: {}", plan.targets.codex);
        println!("OpenCode: {}", plan.targets.opencode);
        println!("Shells: {}", plan.targets.shells.join(", "));
        if let Some(reason) = plan.reason {
            println!("Reason: {reason}");
        }
        return Ok(if plan.action == SecurityHooksPlanAction::Conflict {
            1
        } else {
            0
        });
    }
    if !has_flag(args, "--yes") {
        return Err(NixError::new(format!(
            "Action '{action}' changes global agent files. Re-run with --yes to confirm."
        )));
    }
    if action == "install" {
        let plan = installer.preview(&root);
        println!("Security hooks: {}", plan.action.as_str());
        println!("Codex: {}", plan.targets.codex);
        println!("OpenCode: {}", plan.targets.opencode);
        if let Some(reason) = plan.reason {
            println!("Reason: {reason}");
        }
        if plan.action == SecurityHooksPlanAction::Conflict {
            return Err(NixError::new(
                "Resolve the global target conflict before installing.",
            ));
        }
        let result = installer.install(&root)?;
        println!("Result: {result}");
        return Ok(0);
    }
    installer.uninstall(&root)?;
    println!("Removed Nix-owned global security hooks; user-owned entries were preserved.");
    Ok(0)
}

fn read_toggle(args: &[String], name: &str) -> Result<Option<bool>> {
    match read_option(args, name) {
        None => Ok(None),
        Some("on") => Ok(Some(true)),
        Some("off") => Ok(Some(false)),
        Some(_) => Err(NixError::new(format!("--{name} must be on or off."))),
    }
}

fn with_workflow_setting(mut state: StackState, kind: WorkflowKind, enabled: bool) -> StackState {
    let component_id = format!("workflow.{}", kind.as_str());
    state
        .selected_components
        .retain(|item| item != &component_id);
    if enabled {
        state.selected_components.push(component_id);
    }
    match kind {
        WorkflowKind::Sdd => state.workflows.sdd = enabled,
        WorkflowKind::Tdd => state.workflows.tdd = enabled,
    }
    state
}

fn configure_workflows(args: &[String], env: &Environment) -> Result<i32> {
    let sdd = read_toggle(args, "sdd")?;
    let tdd = read_toggle(args, "tdd")?;
    if sdd.is_none() && tdd.is_none() {
        return Err(NixError::new("Provide --sdd=on|off and/or --tdd=on|off."));
    }
    require_yes(args, "configure workflows")?;
    let state_path = env.stack_state_path();
    let mut state = load_stack_state(&state_path)?;
    if let Some(sdd) = sdd {
        state = with_workflow_setting(state, WorkflowKind::Sdd, sdd);
    }
    if let Some(tdd) = tdd {
        state = with_workflow_setting(state, WorkflowKind::Tdd, tdd);
    }
    save_stack_state(&state_path, &state)?;
    println!("Workflow settings saved");
    println!();
    println!(
        "SDD: {}",
        if state.workflows.sdd {
            "enabled"
        } else {
            "disabled"
        }
    );
    println!(
        "TDD: {}",
        if state.workflows.tdd {
            "enabled"
        } else {
            "disabled"
        }
    );
    println!("State: {}", state_path.display());
    Ok(0)
}

fn print_workflow_status(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let state = load_stack_state(&env.stack_state_path())?;
    let records = list_workflow_records(env, &root)?;
    let active: Vec<&WorkflowRecord> = records
        .iter()
        .filter(|record| record.status == WorkflowStatus::Active)
        .collect();
    if has_flag(args, "--json") {
        let report = serde_json::json!({
            "root": root.to_string_lossy(),
            "sdd": state.workflows.sdd,
            "tdd": state.workflows.tdd,
            "active": active,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    println!("Workflow settings");
    println!(
        "SDD: {}",
        if state.workflows.sdd {
            "enabled"
        } else {
            "disabled"
        }
    );
    println!(
        "TDD: {}",
        if state.workflows.tdd {
            "enabled"
        } else {
            "disabled"
        }
    );
    println!();
    println!("Project: {}", root.display());
    if active.is_empty() {
        println!("No active workflows.");
        return Ok(0);
    }
    println!("Active workflows: {}", active.len());
    for record in active {
        println!(
            "- {} [{}] {} — current: {}",
            record.id,
            record.kind.as_str(),
            record.title,
            record.current_step.as_deref().unwrap_or("none")
        );
    }
    Ok(0)
}

fn start_workflow(args: &[String], env: &Environment) -> Result<i32> {
    let kind_value = read_option(args, "kind");
    if !is_workflow_kind(kind_value) {
        return Err(NixError::new("Provide --kind=sdd or --kind=tdd."));
    }
    let kind = WorkflowKind::parse(kind_value.unwrap()).expect("validated kind");
    let title = read_option(args, "title")
        .ok_or_else(|| NixError::new("Provide --title=\"...\" for the workflow."))?;
    require_yes(args, "start a workflow")?;
    let root = resolve_root_from_args(args);
    let state = load_stack_state(&env.stack_state_path())?;
    let enabled = match kind {
        WorkflowKind::Sdd => state.workflows.sdd,
        WorkflowKind::Tdd => state.workflows.tdd,
    };
    if !enabled {
        return Err(NixError::new(format!(
            "{} workflows are disabled. Enable them in the TUI or run workflow:configure --{}=on --yes.",
            kind.as_str().to_uppercase(),
            kind.as_str()
        )));
    }
    let record = create_workflow(kind, title)?;
    save_workflow_record(env, &root, &record)?;
    println!(
        "Started {} workflow: {}",
        kind.as_str().to_uppercase(),
        record.title
    );
    println!("ID: {}", record.id);
    println!(
        "Current step: {}",
        record.current_step.as_deref().unwrap_or("none")
    );
    println!("Project: {}", root.display());
    Ok(0)
}

fn advance_workflow_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id").ok_or_else(|| NixError::new("Provide --id=<workflow-id>."))?;
    let evidence = read_option(args, "evidence").ok_or_else(|| {
        NixError::new(
            "Evidence is required to advance a workflow step; provide --evidence=\"...\".",
        )
    })?;
    require_yes(args, "advance a workflow")?;
    let root = resolve_root_from_args(args);
    let record = advance_workflow(&load_workflow_record(env, &root, id)?, evidence)?;
    save_workflow_record(env, &root, &record)?;
    print_workflow_record(&record);
    Ok(0)
}

fn skip_workflow_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id").ok_or_else(|| NixError::new("Provide --id=<workflow-id>."))?;
    let reason = read_option(args, "reason").ok_or_else(|| {
        NixError::new("A reason is required to skip the TDD RED step; provide --reason=\"...\".")
    })?;
    require_yes(args, "skip a workflow step")?;
    let root = resolve_root_from_args(args);
    let record = skip_workflow_step(&load_workflow_record(env, &root, id)?, reason)?;
    save_workflow_record(env, &root, &record)?;
    print_workflow_record(&record);
    Ok(0)
}

fn resume_workflow(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id").ok_or_else(|| NixError::new("Provide --id=<workflow-id>."))?;
    let root = resolve_root_from_args(args);
    let record = load_workflow_record(env, &root, id)?;
    println!(
        "Workflow {} [{}] {}",
        record.id,
        record.kind.as_str(),
        record.title
    );
    println!(
        "Status: {}",
        if record.status == WorkflowStatus::Completed {
            "completed"
        } else {
            "active"
        }
    );
    let completed: Vec<String> = record
        .steps
        .iter()
        .filter(|step| step.status != WorkflowStepStatus::Pending)
        .map(|step| {
            format!(
                "{} ({})",
                step.id,
                match step.status {
                    WorkflowStepStatus::Done => "done",
                    WorkflowStepStatus::Skipped => "skipped",
                    WorkflowStepStatus::Pending => "pending",
                }
            )
        })
        .collect();
    println!(
        "Completed steps: {}",
        if completed.is_empty() {
            "none".to_string()
        } else {
            completed.join(", ")
        }
    );
    println!("{}", describe_next_action(&record));
    Ok(0)
}

fn print_workflow_commands(args: &[String], env: &Environment) -> Result<i32> {
    let state = load_stack_state(&env.stack_state_path())?;
    let availabilities = resolve_command_availability(&state);
    if has_flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&availabilities)?);
        return Ok(0);
    }
    println!("Workflow commands");
    println!();
    for availability in &availabilities {
        let command = &availability.command;
        println!("{} — {} [{}]", command.slash, command.name, command.kind);
        println!("  {}", command.description);
        println!(
            "  CLI: {}",
            if availability.cli_available {
                "available".to_string()
            } else {
                format!(
                    "unavailable — {}",
                    availability
                        .cli_reason
                        .as_deref()
                        .unwrap_or("unknown reason")
                )
            }
        );
        println!(
            "  Slash: {}",
            if availability.slash_available {
                "available".to_string()
            } else {
                format!(
                    "unavailable — {}",
                    availability
                        .slash_reason
                        .as_deref()
                        .unwrap_or("unknown reason")
                )
            }
        );
        println!(
            "  Workflow: {}",
            command
                .workflow_kind
                .map(|kind| kind.as_str().to_string())
                .or_else(|| command.skill_id.clone())
                .unwrap_or_else(|| "none".to_string())
        );
        println!("  Artifacts: {}", command.artifacts.join(", "));
        println!();
    }
    println!("Install global OpenCode commands with: nix-ai workflow:install-commands --agent=opencode --root=. --yes");
    println!("Install global Codex skills with: nix-ai workflow:install-commands --agent=codex --root=. --yes");
    Ok(0)
}

fn run_workflow_command_cli(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id").unwrap_or("");
    if !is_workflow_command_id(id) {
        return Err(NixError::new(
            "Provide a known workflow command id (new-feat, refactor, new-idea, new-project, araxys, or security-audit).",
        ));
    }
    let title = read_option(args, "title").unwrap_or("");
    if title.is_empty() && id != "new-project" && id != "araxys" && id != "security-audit" {
        return Err(NixError::new(format!("Provide --title=\"...\" for {id}.")));
    }
    require_yes(args, &format!("run the {id} command"))?;
    let root = resolve_root_from_args(args);
    let state = load_stack_state(&env.stack_state_path())?;
    let result = run_workflow_command(env, &root, &state, id, title)?;
    if let Some(workflow) = &result.workflow {
        println!(
            "Started {} workflow: {}",
            workflow.kind.as_str().to_uppercase(),
            workflow.title
        );
        println!("Command: {}", result.command.slash);
        println!("ID: {}", workflow.id);
        println!(
            "Current step: {}",
            workflow.current_step.as_deref().unwrap_or("none")
        );
        println!("Project: {}", root.display());
        return Ok(0);
    }
    println!("Command {} is ready.", result.command.slash);
    println!("{}", result.prompt);
    Ok(0)
}

fn install_workflow_commands(args: &[String], env: &Environment) -> Result<i32> {
    let agent_value = read_option(args, "agent");
    if agent_value != Some("opencode") && agent_value != Some("codex") {
        return Err(NixError::new("Provide --agent=opencode or --agent=codex."));
    }
    let agent = Agent::parse(agent_value.unwrap()).expect("validated agent");
    let remove = has_flag(args, "--remove");
    require_yes(
        args,
        if remove {
            "remove workflow commands"
        } else {
            "install workflow commands"
        },
    )?;
    let root = resolve_root_from_args(args);
    let state = load_stack_state(&env.stack_state_path())?;
    let result = if remove {
        remove_agent_commands(env, &root, agent)?
    } else {
        install_agent_commands(env, &root, &state, agent)?
    };
    println!(
        "{} workflow commands for {}.",
        if remove { "Removed" } else { "Installed" },
        agent
    );
    for item in &result.installed {
        println!("  installed: {item}");
    }
    for item in &result.removed {
        println!("  removed: {item}");
    }
    for item in &result.skipped {
        println!("  skipped: {} — {}", item.path, item.reason);
    }
    Ok(0)
}

fn print_workflow_record(record: &WorkflowRecord) {
    println!("Workflow: {} [{}]", record.id, record.kind.as_str());
    println!(
        "Status: {}",
        if record.status == WorkflowStatus::Completed {
            "completed"
        } else {
            "active"
        }
    );
    if let Some(current) = &record.current_step {
        println!("Current step: {current}");
    }
    for step in &record.steps {
        let detail = step.evidence.as_ref().or(step.reason.as_ref());
        println!(
            "- {}: {}{}",
            step.id,
            match step.status {
                WorkflowStepStatus::Pending => "pending",
                WorkflowStepStatus::Done => "done",
                WorkflowStepStatus::Skipped => "skipped",
            },
            detail
                .map(|value| format!(" — {value}"))
                .unwrap_or_default()
        );
    }
}

fn print_mcp_catalog(args: &[String]) -> Result<i32> {
    if has_flag(args, "--json") {
        let report = serde_json::json!({ "mcps": mcp_catalog() });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    println!("MCP catalog");
    println!();
    for entry in mcp_catalog() {
        println!("- {} — {}", entry.id, entry.name);
        println!("  purpose: {}", entry.purpose);
        println!(
            "  agents: {}",
            entry
                .supported_agents
                .iter()
                .map(|agent| agent.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        println!("  scope: {}", entry.scope);
        println!("  network: {}", entry.network_access);
        println!(
            "  credentials: {}",
            if entry.credentials.required {
                format!("required ({})", entry.credentials.env_vars.join(", "))
            } else {
                "none required".to_string()
            }
        );
        println!(
            "  prerequisites: {}",
            if entry.prerequisites.is_empty() {
                "none".to_string()
            } else {
                entry
                    .prerequisites
                    .iter()
                    .map(|item| item.description().to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            }
        );
        println!("  removal: {}", entry.removal);
        println!();
    }
    Ok(0)
}

fn print_mcp_status(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let statuses = get_mcp_status(env, &root)?;
    if has_flag(args, "--json") {
        let items: Vec<serde_json::Value> = statuses
            .iter()
            .map(|status| {
                serde_json::json!({
                    "id": status.id,
                    "agent": status.agent,
                    "state": status.state.as_str(),
                    "detail": status.detail,
                })
            })
            .collect();
        let report = serde_json::json!({
            "root": root.to_string_lossy(),
            "nixHome": env.nix_home().to_string_lossy(),
            "scope": "global",
            "mcps": items,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    println!("MCP status");
    println!("Project context: {}", root.display());
    println!("Nix home: {}", env.nix_home().display());
    println!("Scope: global");
    println!();
    for status in statuses {
        println!(
            "- {} [{}]: {}{}",
            status.id,
            status.agent,
            status.state.as_str(),
            status
                .detail
                .map(|detail| format!(" — {detail}"))
                .unwrap_or_default()
        );
    }
    Ok(0)
}

fn read_mcp_id(args: &[String]) -> Result<String> {
    let id = read_option(args, "id").ok_or_else(|| NixError::new("Provide --id=<integration>."))?;
    if find_mcp_entry(id).is_none() {
        return Err(NixError::new(format!("Unknown MCP integration: {id}.")));
    }
    Ok(id.to_string())
}

fn read_mcp_agent(args: &[String]) -> Result<Agent> {
    let agent = read_option(args, "agent");
    match agent {
        Some("opencode") => Ok(Agent::OpenCode),
        Some("codex") => Ok(Agent::Codex),
        _ => Err(NixError::new("Provide --agent=opencode or --agent=codex.")),
    }
}

fn preview_mcp_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_mcp_id(args)?;
    let agent = read_mcp_agent(args)?;
    let root = resolve_root_from_args(args);
    print_mcp_plan(&id, agent, &preview_mcp(env, &root, &id, agent)?);
    Ok(0)
}

fn print_mcp_plan(id: &str, agent: Agent, plan: &nix_core::mcp::McpPlan) {
    println!("MCP preview: {id}");
    println!("Agent: {agent}");
    println!("Scope: {}", plan.scope);
    println!("Target: {}", plan.target_path);
    println!("Action: {}", plan.action.as_str());
    println!("Network: {}", plan.network_access);
    println!(
        "Credentials: {}",
        if plan.credentials.required {
            format!("required ({})", plan.credentials.env_vars.join(", "))
        } else {
            "none required".to_string()
        }
    );
    if !plan.credentials.note.is_empty() {
        println!("Credential note: {}", plan.credentials.note);
    }
    println!(
        "Prerequisites: {}",
        if plan.prerequisites.satisfied {
            "satisfied".to_string()
        } else {
            format!(
                "Missing prerequisites: {}",
                plan.prerequisites.missing.join("; ")
            )
        }
    );
    if let Some(reason) = &plan.reason {
        println!("Reason: {reason}");
    }
}

fn install_mcp_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_mcp_id(args)?;
    let agent = read_mcp_agent(args)?;
    require_yes(args, "install an MCP integration")?;
    let root = resolve_root_from_args(args);
    let result = install_mcp(env, &root, &id, agent)?;
    println!(
        "{}: {id} [{agent}]",
        match result.action {
            "installed" => "Installed".to_string(),
            "updated" => "Updated".to_string(),
            other => other.to_string(),
        }
    );
    println!("Target: {}", result.target_path);
    Ok(0)
}

fn update_mcp_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_mcp_id(args)?;
    let agent = read_mcp_agent(args)?;
    require_yes(args, "update an MCP integration")?;
    let root = resolve_root_from_args(args);
    let result = update_mcp(env, &root, &id, agent)?;
    println!("Updated: {id} [{agent}]");
    println!("Target: {}", result.target_path);
    Ok(0)
}

fn remove_mcp_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_mcp_id(args)?;
    let agent = read_mcp_agent(args)?;
    require_yes(args, "remove an MCP integration")?;
    let root = resolve_root_from_args(args);
    remove_mcp(env, &root, &id, agent)?;
    println!("Removed Nix-managed MCP server {id} [{agent}]; unrelated servers were preserved.");
    Ok(0)
}

fn print_skill_catalog(env: &Environment, args: &[String]) -> Result<i32> {
    if has_flag(args, "--json") {
        let report = serde_json::json!({ "skills": nix_core::skills::skill_catalog() });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    println!("Skill catalog");
    println!();
    for entry in nix_core::skills::skill_catalog() {
        println!("- {} — {}", entry.id, entry.name);
        println!("  description: {}", entry.description);
        println!("  source: {}", describe_skill_source(&entry.source));
        println!("  license: {}; version: {}", entry.license, entry.version);
        println!(
            "  agents: {}",
            entry
                .compatible_agents
                .iter()
                .map(|agent| agent.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        println!(
            "  install: {}",
            entry
                .compatible_agents
                .iter()
                .map(|agent| format!(
                    "{} {}",
                    agent,
                    global_skill_target_path(env, *agent, &entry.id).display()
                ))
                .collect::<Vec<_>>()
                .join("; ")
        );
        println!(
            "  dependencies: {}",
            if entry.dependencies.is_empty() {
                "none".to_string()
            } else {
                entry
                    .dependencies
                    .iter()
                    .map(|item| {
                        format!(
                            "{}{}",
                            item.description(),
                            if item.required() { "" } else { " (optional)" }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            }
        );
        println!("  update: {}", entry.update_policy);
        println!("  stack: {}", entry.stack_tags.join(", "));
        println!();
    }
    Ok(0)
}

fn print_skill_status(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let statuses = get_skill_status(env, &root, &SkillInstallerOptions::default())?;
    if has_flag(args, "--json") {
        let items: Vec<serde_json::Value> = statuses
            .iter()
            .map(|status| {
                serde_json::json!({
                    "id": status.id,
                    "agent": status.agent,
                    "state": status.state.as_str(),
                    "detail": status.detail,
                })
            })
            .collect();
        let report = serde_json::json!({
            "root": root.to_string_lossy(),
            "nixHome": env.nix_home().to_string_lossy(),
            "scope": "global",
            "skills": items,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    println!("Skill status");
    println!("Project context: {}", root.display());
    println!("Nix home: {}", env.nix_home().display());
    println!("Scope: global");
    println!();
    for status in statuses {
        println!(
            "- {} [{}]: {}{}",
            status.id,
            status.agent,
            status.state.as_str(),
            status
                .detail
                .map(|detail| format!(" — {detail}"))
                .unwrap_or_default()
        );
    }
    Ok(0)
}

fn preview_skill_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_skill_id(args)?;
    let agent = read_skill_agent(args, None)?;
    let root = resolve_root_from_args(args);
    let options = skill_options(args);
    print_skill_plan(
        &id,
        agent,
        &preview_skill(env, &root, &id, agent, &options)?,
    );
    Ok(0)
}

fn adopt_skill_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_skill_id(args)?;
    let agent = read_skill_agent(args, None)?;
    let root = resolve_root_from_args(args);
    let options = skill_options(args);
    let plan = preview_skill_adoption(env, &root, &id, agent, &options)?;
    println!("Adoption: {} — {id} [{agent}]", plan.action.as_str());
    println!("Target: {}", plan.target_path);
    if !plan.additions.is_empty() {
        println!("Adds: {}", plan.additions.join(", "));
    }
    if !plan.differences.is_empty() {
        println!("Differs: {}", plan.differences.join(", "));
    }
    if !plan.unexpected.is_empty() {
        println!("Not from Nix: {}", plan.unexpected.join(", "));
    }
    if let Some(reason) = plan.reason {
        println!("Reason: {reason}");
    }
    if !has_flag(args, "--yes") {
        println!("Re-run with --yes to adopt this directory.");
        return Ok(0);
    }
    let result = adopt_skill(env, &root, &id, agent, &options)?;
    println!("Adopted: {id} [{agent}]");
    println!(
        "Added: {}",
        if result.added_files.is_empty() {
            "nothing (content already matched)".to_string()
        } else {
            result.added_files.join(", ")
        }
    );
    Ok(0)
}

fn install_skill_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_skill_id(args)?;
    let agent = read_skill_agent(args, None)?;
    require_yes(args, "install a skill")?;
    let root = resolve_root_from_args(args);
    let options = skill_options(args);
    let result = install_skill(env, &root, &id, agent, &options)?;
    println!(
        "{}: {id} [{agent}]",
        if result.action == "installed" {
            "Installed".to_string()
        } else if result.action == "updated" {
            "Updated".to_string()
        } else {
            "Already current".to_string()
        }
    );
    println!("Target: {}", result.target_path);
    println!("Files: {}", result.file_count);
    Ok(0)
}

fn update_skill_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_skill_id(args)?;
    let agent = read_skill_agent(args, None)?;
    require_yes(args, "update a skill")?;
    let root = resolve_root_from_args(args);
    let options = skill_options(args);
    let result = update_skill(env, &root, &id, agent, &options)?;
    println!("Updated: {id} [{agent}]");
    println!("Target: {}", result.target_path);
    println!("Files: {}", result.file_count);
    Ok(0)
}

fn remove_skill_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_skill_id(args)?;
    let agent = read_skill_agent(args, None)?;
    require_yes(args, "remove a skill")?;
    let root = resolve_root_from_args(args);
    let options = skill_options(args);
    remove_skill(env, &root, &id, agent, &options)?;
    println!("Removed Nix-managed skill {id} [{agent}]; unrelated files were preserved.");
    Ok(0)
}

fn read_specialist_target(args: &[String]) -> Result<Agent> {
    let agent = read_option(args, "agent").unwrap_or("opencode");
    match agent {
        "opencode" => Ok(Agent::OpenCode),
        "codex" => Ok(Agent::Codex),
        other => Err(NixError::new(format!("Unknown agent target: {other}"))),
    }
}

fn print_agent_catalog(args: &[String]) -> Result<i32> {
    let catalog = specialist_agent_catalog();
    if has_flag(args, "--json") {
        let items: Vec<serde_json::Value> = catalog
            .iter()
            .map(|item| {
                serde_json::json!({
                    "id": item.id,
                    "name": item.name,
                    "description": item.description,
                    "version": item.version,
                    "supportedAgents": item.supported_agents,
                    "source": item.source,
                    "ownership": item.ownership,
                    "mode": item.mode,
                })
            })
            .collect();
        let report = serde_json::json!({ "agents": items });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    if catalog.is_empty() {
        println!("No specialist agents are in the Nix catalog yet.");
        return Ok(0);
    }
    for item in catalog {
        println!(
            "{}  {}  [{}]\n  {}",
            item.id,
            item.name,
            item.supported_agents
                .iter()
                .map(|agent| agent.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            item.description
        );
    }
    Ok(0)
}

fn print_agent_status(args: &[String], env: &Environment) -> Result<i32> {
    let root = resolve_root_from_args(args);
    let options = AgentInstallerOptions::default();
    let status = get_specialist_agent_status(env, &root, &options)?;
    if has_flag(args, "--json") {
        let items: Vec<serde_json::Value> = status
            .iter()
            .map(|item| {
                serde_json::json!({
                    "id": item.id,
                    "agent": item.agent,
                    "state": item.state.as_str(),
                    "detail": item.detail,
                })
            })
            .collect();
        let report = serde_json::json!({
            "root": root.to_string_lossy(),
            "agents": items,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    if status.is_empty() {
        println!("No specialist agents are in the Nix catalog yet.");
        return Ok(0);
    }
    for item in status {
        println!(
            "{} ({}): {}{}",
            item.id,
            item.agent,
            item.state.as_str(),
            item.detail
                .map(|detail| format!(" — {detail}"))
                .unwrap_or_default()
        );
    }
    Ok(0)
}

fn preview_specialist_agent_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id")
        .ok_or_else(|| NixError::new("Provide --id=<specialist-agent-id>."))?;
    let root = resolve_root_from_args(args);
    let agent = read_specialist_target(args)?;
    let options = AgentInstallerOptions::default();
    let plan = preview_specialist_agent(env, &root, id, agent, &options)?;
    println!("Specialist agent: {}", plan.action.as_str());
    println!("Target: {}", plan.target_path);
    if let Some(reason) = plan.reason {
        println!("Reason: {reason}");
    }
    Ok(
        if matches!(
            plan.action,
            SpecialistAgentAction::Conflict | SpecialistAgentAction::Incompatible
        ) {
            1
        } else {
            0
        },
    )
}

fn install_specialist_agent_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id")
        .ok_or_else(|| NixError::new("Provide --id=<specialist-agent-id>."))?;
    let root = resolve_root_from_args(args);
    let agent = read_specialist_target(args)?;
    let options = AgentInstallerOptions::default();
    let plan = preview_specialist_agent(env, &root, id, agent, &options)?;
    println!("Specialist agent: {}", plan.action.as_str());
    println!("Target: {}", plan.target_path);
    if let Some(reason) = &plan.reason {
        println!("Reason: {reason}");
    }
    if matches!(
        plan.action,
        SpecialistAgentAction::Conflict | SpecialistAgentAction::Incompatible
    ) {
        return Err(NixError::new(
            "Resolve the specialist-agent target conflict before installing.",
        ));
    }
    if !has_flag(args, "--yes") {
        return Err(NixError::new(
            "Installing a specialist agent changes global agent files; rerun with --yes.",
        ));
    }
    let result = install_specialist_agent(env, &root, id, agent, &options)?;
    println!(
        "Result: {}",
        match result.action {
            SpecialistAgentAction::Install => "installed",
            SpecialistAgentAction::Update => "updated",
            SpecialistAgentAction::AlreadyCurrent => "already-current",
            SpecialistAgentAction::Conflict => "conflict",
            SpecialistAgentAction::Incompatible => "incompatible",
        }
    );
    Ok(0)
}

fn update_specialist_agent_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id")
        .ok_or_else(|| NixError::new("Provide --id=<specialist-agent-id>."))?;
    if !has_flag(args, "--yes") {
        return Err(NixError::new(
            "Updating a specialist agent changes global agent files; rerun with --yes.",
        ));
    }
    let root = resolve_root_from_args(args);
    let agent = read_specialist_target(args)?;
    let options = AgentInstallerOptions::default();
    let result = update_specialist_agent(env, &root, id, agent, &options)?;
    println!("Result: {}", result.action);
    println!("Target: {}", result.target_path);
    if let Some(backup) = result.backup_path {
        println!("Backup: {backup}");
    }
    Ok(0)
}

fn remove_specialist_agent_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id")
        .ok_or_else(|| NixError::new("Provide --id=<specialist-agent-id>."))?;
    if !has_flag(args, "--yes") {
        return Err(NixError::new(
            "Removing a specialist agent changes global agent files; rerun with --yes.",
        ));
    }
    let root = resolve_root_from_args(args);
    let agent = read_specialist_target(args)?;
    let options = AgentInstallerOptions::default();
    let result = remove_specialist_agent(env, &root, id, agent, &options)?;
    println!("Result: {}", result.action);
    println!("Target: {}", result.target_path);
    Ok(0)
}

fn new_skill_command(args: &[String], env: &Environment) -> Result<i32> {
    let id = read_option(args, "id").ok_or_else(|| NixError::new("Provide --id=<skill-id>."))?;
    let scope = read_option(args, "scope").unwrap_or("global");
    let agent = read_skill_agent(args, Some(Agent::Codex))?;
    if scope == "project" {
        let root = resolve_root_from_args(args);
        let result = nix_core::skills::scaffold_project_agent_skill(&root, id, agent)?;
        println!("Created project skill: {id} [{agent}]");
        println!("Target: {}", result.target_path);
        println!("Files: {}", result.files.join(", "));
        return Ok(0);
    }
    if scope != "global" {
        return Err(NixError::new(format!(
            "Unknown --scope={scope}. Use global or project."
        )));
    }
    let result = nix_core::skills::scaffold_global_skill(env, id, agent)?;
    println!("Created global skill: {id} [{agent}]");
    println!("Target: {}", result.target_path);
    println!("Files: {}", result.files.join(", "));
    Ok(0)
}

fn new_agent_command(args: &[String], env: &Environment) -> Result<i32> {
    let _ = env;
    let id = read_option(args, "id").ok_or_else(|| NixError::new("Provide --id=<agent-id>."))?;
    let target_value = read_option(args, "target").unwrap_or("opencode");
    let target = match target_value {
        "opencode" => Agent::OpenCode,
        "codex" => Agent::Codex,
        other => {
            return Err(NixError::new(format!(
                "Unknown --target={other}. Use opencode or codex."
            )))
        }
    };
    let root = resolve_root_from_args(args);
    let result = scaffold_project_agent(&root, id, target)?;
    println!("Created project agent: {id} [{target}]");
    println!("Target: {}", result.target_path);
    Ok(0)
}

fn print_skill_plan(id: &str, agent: Agent, plan: &nix_core::skills::SkillPlan) {
    println!("Skill preview: {id}");
    println!("Agent: {agent}");
    println!("Scope: global");
    println!("Target: {}", plan.target_path);
    println!("Action: {}", plan.action.as_str());
    println!("Source: {}@{}", plan.repo, plan.git_ref);
    println!("License: {}", plan.license);
    println!("Version: {}", plan.version);
    println!(
        "Network: {}",
        if plan.network {
            "required (pinned source fetch)"
        } else {
            "none"
        }
    );
    println!(
        "Dependencies: {}",
        if plan.dependencies.is_empty() {
            "none".to_string()
        } else {
            plan.dependencies
                .iter()
                .map(|item| {
                    format!(
                        "{}{}: {}",
                        item.description,
                        if item.required { "" } else { " (optional)" },
                        if item.satisfied {
                            "satisfied"
                        } else {
                            "missing"
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        }
    );
    if !plan.missing.is_empty() {
        println!("Missing dependencies: {}", plan.missing.join("; "));
    }
    if let Some(reason) = &plan.reason {
        println!("Reason: {reason}");
    }
}

fn print_skill_profiles(args: &[String]) -> Result<i32> {
    if has_flag(args, "--json") {
        let profiles: Vec<serde_json::Value> = skill_profiles()
            .iter()
            .map(|profile| {
                serde_json::json!({
                    "id": profile.id,
                    "name": profile.name,
                    "description": profile.description,
                    "skillIds": profile.skill_ids,
                })
            })
            .collect();
        let report = serde_json::json!({ "profiles": profiles });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(0);
    }
    println!("Skill profiles");
    println!();
    for profile in skill_profiles() {
        println!("- {} — {}", profile.id, profile.name);
        println!("  {}", profile.description);
        println!("  skills: {}", profile.skill_ids.join(", "));
        println!();
    }
    Ok(0)
}

fn apply_skill_profile(args: &[String], env: &Environment) -> Result<i32> {
    let name =
        read_option(args, "name").ok_or_else(|| NixError::new("Provide --name=<profile>."))?;
    let profile = find_skill_profile(name).ok_or_else(|| {
        NixError::new(format!(
            "Unknown skill profile: {name}. Run nix-ai skill:profiles."
        ))
    })?;
    let agent = read_skill_agent(args, None)?;
    let root = resolve_root_from_args(args);
    let options = skill_options(args);
    if !has_flag(args, "--yes") && !has_flag(args, "--preview") {
        return Err(NixError::new(
            "Action 'skill:profile' changes stored state. Re-run with --yes to confirm (or --preview).",
        ));
    }
    println!("Profile: {} — {}", profile.id, profile.name);
    println!("Agent: {agent}");
    println!("Skills: {}", profile.skill_ids.join(", "));
    println!();
    let mut installed = 0usize;
    let mut current = 0usize;
    for id in profile.skill_ids {
        let plan = preview_skill(env, &root, id, agent, &options)?;
        if has_flag(args, "--preview") || !has_flag(args, "--yes") {
            println!("- {id}: {}", plan.action.as_str());
            continue;
        }
        if plan.action == SkillPlanAction::AlreadyCurrent {
            current += 1;
            println!("- {id}: already-current");
            continue;
        }
        if matches!(
            plan.action,
            SkillPlanAction::Conflict | SkillPlanAction::Incompatible
        ) {
            return Err(NixError::new(format!(
                "Skill {id} cannot be installed: {}",
                plan.reason
                    .unwrap_or_else(|| plan.action.as_str().to_string())
            )));
        }
        let result = install_skill(env, &root, id, agent, &options)?;
        installed += 1;
        println!("- {id}: {} ({} files)", result.action, result.file_count);
    }
    if !has_flag(args, "--preview") {
        println!();
        println!("Installed/updated: {installed}; already-current: {current}");
    }
    Ok(0)
}

fn read_skill_id(args: &[String]) -> Result<String> {
    let id = read_option(args, "id").ok_or_else(|| NixError::new("Provide --id=<skill>."))?;
    if find_skill_entry(id).is_none() {
        return Err(NixError::new(format!("Unknown skill: {id}.")));
    }
    Ok(id.to_string())
}

fn read_skill_agent(args: &[String], default_agent: Option<Agent>) -> Result<Agent> {
    match read_option(args, "agent") {
        Some("opencode") => Ok(Agent::OpenCode),
        Some("codex") => Ok(Agent::Codex),
        Some(other) => Err(NixError::new(format!(
            "Provide --agent=opencode or --agent=codex. (got {other})"
        ))),
        None => match default_agent {
            Some(agent) => Ok(agent),
            None => Err(NixError::new("Provide --agent=opencode or --agent=codex.")),
        },
    }
}

fn skill_options(args: &[String]) -> SkillInstallerOptions {
    match read_option(args, "source") {
        Some(source) => SkillInstallerOptions {
            source_override: Some(absolute_path(Path::new(source))),
            ..SkillInstallerOptions::default()
        },
        None => SkillInstallerOptions::default(),
    }
}

fn print_help(env: &Environment) {
    println!("Nix AI CLI");
    println!();
    println!("Commands:");
    println!(
        "  doctor           Show bootstrap status and read-only Phoenix host detection (--json)"
    );
    println!("  phoenix:status   Report Phoenix workspace and phoenix-* MCP detection (--root=., --json)");
    println!("  version          Print the CLI version (also --version or -v)");
    println!("  upgrade          Update the AI stack through the configured updater command");
    println!(
        "  review:start     Start a deterministic RDD review transaction (--title --root --yes)"
    );
    println!("  review:freeze    Freeze the candidate identity (--id --lineage --revision --target --yes)");
    println!("  review:assess    Record risk tier and lenses (--id --tier=passive|medium|high [--items=1,2] [--lenses=...] --yes)");
    println!("  review:finding   Record a finding (--id --severity --lens --location --claim [--pre-existing] --yes)");
    println!("  review:correct   Start the one bounded correction (--id --summary --yes)");
    println!("  review:validate  Validate corrected findings (--id --finding=F1 --verified=yes|no --evidence=... --yes)");
    println!(
        "  review:ack       Acknowledge a ready review and issue its token (--id --root --yes)"
    );
    println!("  review:status    Show deterministic next step and review records (--id [--json])");
    println!("  review:list      List project reviews (--root [--json])");
    println!("  judgment:start   Start a Judgment Day blind dual-review transaction (--title --root --yes)");
    println!("  judgment:record  Record one blind judge report (--id --judge=a|b --findings-json=...|--clean --yes)");
    println!("  judgment:fix     Start a scoped fix round (--id --summary --yes)");
    println!("  judgment:rejudge Record scoped re-judgment (--id --judge=a|b --resolutions-json=... --yes)");
    println!("  judgment:status  Show Judgment Day status (--id [--json])");
    println!("  judgment:list    List project Judgment Day records (--root [--json])");
    println!("  config:init      Create the global Nix config.json under the Nix home");
    println!("  reviewers:list   List built-in reviewers");
    println!("  reviewers:run    Run applicable reviewers against the current repository");
    println!("  arch:select      Recommend an architecture");
    println!("  component        Preview/manage a global component (default: Nix Core preview)");
    println!(
        "                   --action=preview|install|update|backup|list-backups|restore|uninstall"
    );
    println!(
        "                   --component=skill.nix-core --root=<project> [--backup=<id>] [--yes]"
    );
    println!(
        "                   Mutating actions require --yes and write to global agent targets."
    );
    println!("  security:hooks   Preview/status/install/uninstall global security hooks");
    println!(
        "                   --action=preview|status|install|uninstall --root=<project> [--json] [--yes]"
    );
    println!("                   Supports Codex and OpenCode V1/V2 on PowerShell, cmd.exe, and Git Bash/MSYS.");
    println!("  security:scan    Static diagnostics for prompts, hooks, MCP/permission configs and secret-like values");
    println!("                   --root=<project> [--json]");
    println!("  workflow:configure  Enable or disable SDD/TDD settings independently");
    println!("                   --sdd=on|off --tdd=on|off --yes");
    println!("  workflow:status  Show workflow settings and active project workflows (--root=<project> [--json])");
    println!("  workflow:start   Start an enabled workflow (--kind=sdd|tdd --title=\"...\" --yes)");
    println!("  workflow:advance Record evidence for the current step (--id=<id> --evidence=\"...\" --yes)");
    println!("  workflow:skip    Skip TDD RED with a reason (--id=<id> --reason=\"...\" --yes)");
    println!("  workflow:resume  Show the persisted next action for a workflow (--id=<id>)");
    println!(
        "  workflow:commands  List all shared slash commands with CLI/slash availability (--json)"
    );
    println!("  workflow:command   Run a catalog command (--id=... [--title=\"...\"] --root=<project> --yes)");
    println!(
        "  workflow:install-commands  Install/remove global OpenCode commands or Codex skills"
    );
    println!("                   --agent=opencode|codex --root=<project> [--remove] --yes");
    println!("  mcp:list         List optional global MCP integrations (--json)");
    println!(
        "  mcp:status       Diagnose global MCP entries per agent (--root=<project> [--json])"
    );
    println!("  mcp:preview      Preview one integration (--id=<id> --agent=opencode|codex --root=<project>)");
    println!("  mcp:install      Install/update one integration (same flags, --yes)");
    println!("  mcp:update       Restore the catalog spec for a modified managed entry (same flags, --yes)");
    println!("  mcp:remove       Remove only the Nix-managed entry (same flags, --yes)");
    println!("  skill:list       List requested skills with provenance and dependencies (--json)");
    println!("  skill:profiles   List curated skill profiles (stack, workflow, phoenix) (--json)");
    println!("  skill:profile    Preview/install a curated profile (--name --agent --root [--preview] --yes)");
    println!(
        "  skill:status     Diagnose global skill installs per agent (--root=<project> [--json])"
    );
    println!(
        "  skill:preview    Preview a skill (--id=<id> --agent=opencode|codex --root=<project>)"
    );
    println!("  skill:install    Install/update a skill (same flags, --yes [--source=<dir>])");
    println!("  skill:adopt      Claim an unmanaged skill directory whose content already matches (same flags, --yes)");
    println!(
        "  skill:update     Restore a managed skill from its pinned source (same flags, --yes)"
    );
    println!("  skill:remove     Remove only the Nix-managed skill (same flags, --yes)");
    println!("  skill:new        Scaffold a skill (--id=<id> [--scope=global|project] [--agent=opencode|codex] [--root=<project>])");
    println!("  agent:new        Scaffold a project agent (--id=<id> [--target=opencode|codex] [--root=<project>])");
    println!("  agent:list       List Nix-managed global specialist agents (--json)");
    println!("  agent:status     Show specialist-agent install state per supported target (--root=<project> [--json])");
    println!("  agent:preview    Preview one target (--id=<id> --agent=opencode|codex)");
    println!("  agent:install    Install one managed specialist agent (same flags, --yes)");
    println!("  agent:update     Restore a verified Nix-owned agent with a recovery copy (same flags, --yes)");
    println!("  agent:remove     Remove only a verified Nix-owned agent (same flags, --yes)");
    println!("  release:manifest Build a SHA-256 release manifest for dist/");
    println!("                   --root=<project> [--dist=dist] [--out=dist/release-manifest.json] [--json]");
    println!("  release:verify   Verify dist/ against a release manifest");
    println!("                   --root=<project> [--dist=dist] [--manifest=dist/release-manifest.json] [--json]");
    println!("  help             Show this help");
    println!();
    println!(
        "Global home: NIX_AI_HOME, otherwise %APPDATA%\\Nix AI Stack (default: {})",
        env.nix_home().display()
    );
    println!();
    println!("Example:");
    println!("  nix-ai component --action=install --component=skill.nix-core --root=. --yes");
    println!("  nix-ai component --action=list-backups --component=skill.nix-core --root=.");
    println!("  nix-ai reviewers:list --root=C:\\Proyectos\\Araxys");
}

// Re-export helpers used by the TUI module.
pub fn parse_toggle(args: &[String], name: &str) -> Result<Option<bool>> {
    read_toggle(args, name)
}

pub fn has_yes(args: &[String]) -> bool {
    has_flag(args, "--yes")
}

pub fn check_yes(args: &[String], action: &str) -> Result<()> {
    require_yes(args, action)
}

pub fn unused_import_guards() {
    let _ = detect_agent_targets;
    let _ = get_command_availability;
    let _ = workflow_command_catalog;
    let _ = local_skill_files;
    let _ = parse_codex_config_models as fn(Option<&str>) -> Vec<String>;
    let _ = parse_model_lines as fn(&str) -> Vec<String>;
    let _ = parse_opencode_config_models as fn(Option<&str>) -> Vec<String>;
    let _ = list_models_for as fn(&Environment, Agent) -> nix_core::agents::ModelList;
    let _ = get_component as fn(&str) -> Option<nix_core::components::ComponentManifest>;
    let _ = SkillCatalogEntry::clone;
    let _ = SkillPlanAction::Install;
    let _ = SkillAdoptionAction::Adopt;
    let _ = SpecialistAgentState::Absent;
    let _ = WorkflowSettings::default;
    let _ = WorkflowKind::Sdd;
}
