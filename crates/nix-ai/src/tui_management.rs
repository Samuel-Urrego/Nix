use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use nix_core::agents::{
    get_specialist_agent_status, install_specialist_agent, list_models_for,
    preview_specialist_agent, remove_specialist_agent, specialist_agent_catalog,
    update_specialist_agent, AgentInstallerOptions, SpecialistAgentAction,
};
use nix_core::commands::{
    install_agent_commands, remove_agent_commands, resolve_command_availability,
    workflow_command_catalog,
};
use nix_core::components::{nix_core_skill, CodexSkillAdapter, LifecyclePlanAction};
use nix_core::config::{
    load_nix_config, load_stack_state, save_stack_state, write_default_nix_config, ConfigOverrides,
    StackState,
};
use nix_core::error::Result;
use nix_core::mcp::{get_mcp_status, install_mcp, mcp_catalog, preview_mcp, remove_mcp};
use nix_core::paths::{Agent, Environment};
use nix_core::security::SecurityHooksInstaller;
use nix_core::skills::{
    describe_skill_source, get_skill_status, install_skill, preview_skill, remove_skill,
    skill_catalog, SkillInstallerOptions, SkillPlanAction,
};
use nix_core::tasks::read_project_tasks;

use crate::tui::{shorten, TuiDriver};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ComponentSpec {
    id: &'static str,
    category: &'static str,
    name: &'static str,
    description: &'static str,
}

const COMPONENTS: &[ComponentSpec] = &[
    ComponentSpec {
        id: "workflow.sdd",
        category: "Workflows",
        name: "Spec-Driven Development",
        description: "Plan work through a specification and task breakdown.",
    },
    ComponentSpec {
        id: "workflow.tdd",
        category: "Workflows",
        name: "Test-Driven Development",
        description: "Use the RED → GREEN → REFACTOR loop.",
    },
    ComponentSpec {
        id: "mcp.playwright",
        category: "MCPs",
        name: "Playwright",
        description: "Browser automation and end-to-end testing integration.",
    },
    ComponentSpec {
        id: "mcp.codegraph",
        category: "MCPs",
        name: "CodeGraph",
        description: "Code relationship and navigation integration.",
    },
    ComponentSpec {
        id: "mcp.engram",
        category: "MCPs",
        name: "Engram",
        description: "Persistent memory integration.",
    },
    ComponentSpec {
        id: "agent.opencode",
        category: "Agent targets",
        name: "OpenCode",
        description: "Global OpenCode configuration and skill installation target.",
    },
    ComponentSpec {
        id: "agent.codex",
        category: "Agent targets",
        name: "Codex",
        description: "Global Codex configuration and skill installation target.",
    },
];

fn root() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub(crate) fn run_advanced_management(
    env: &Environment,
    driver: &mut dyn TuiDriver,
    state_path: &std::path::Path,
) -> Result<()> {
    let saved_state = load_stack_state(state_path)?;
    let mut selected: BTreeSet<String> = saved_state
        .selected_components
        .iter()
        .filter(|id| id.as_str() != "workflow.sdd" && id.as_str() != "workflow.tdd")
        .cloned()
        .collect();
    if saved_state.workflows.sdd {
        selected.insert("workflow.sdd".to_string());
    }
    if saved_state.workflows.tdd {
        selected.insert("workflow.tdd".to_string());
    }

    let mut categories: Vec<&str> = Vec::new();
    for component in COMPONENTS {
        if !categories.contains(&component.category) {
            categories.push(component.category);
        }
    }
    let mut menu: Vec<String> = categories
        .iter()
        .map(|category| category.to_string())
        .collect();
    menu.extend(
        [
            "Preview selections",
            "Save preferences",
            "Install Nix Core skill globally (Codex user skills)",
            "Manage global security hooks",
            "Manage global skills",
            "Workflow commands",
            "Manage specialist agents",
            "Configure agent models",
            "Manage MCP integrations",
            "Tasks",
            "Subagents",
            "Exit",
        ]
        .map(str::to_string),
    );

    loop {
        let choice_index =
            driver.select("Choose a section", &menu, "CONFIGURE AI-STACK", None, None)?;
        if choice_index < 0 || choice_index == (menu.len() as i64 - 1) {
            return Ok(());
        }
        let choice = choice_index + 1;
        let category_count = categories.len() as i64;
        if choice == category_count + 1 {
            let chosen: Vec<&ComponentSpec> = COMPONENTS
                .iter()
                .filter(|item| selected.contains(item.id))
                .collect();
            let mut lines = vec![
                "Read-only preview — no agent configuration will be changed.".to_string(),
                String::new(),
            ];
            if chosen.is_empty() {
                lines.push("No components selected.".to_string());
            } else {
                for item in chosen {
                    lines.push(format!("+ {}", item.name));
                }
            }
            driver.report("SELECTION PREVIEW", &lines)?;
            driver.ask("")?;
            continue;
        }
        if choice == category_count + 2 {
            let agent_targets: Vec<String> = selected
                .iter()
                .filter(|id| id.starts_with("agent."))
                .map(|id| id["agent.".len()..].to_string())
                .collect();
            let state = StackState {
                schema_version: 1,
                selected_components: selected.iter().cloned().collect(),
                agent_targets,
                workflows: nix_core::config::WorkflowSettings {
                    sdd: selected.contains("workflow.sdd"),
                    tdd: selected.contains("workflow.tdd"),
                },
            };
            save_stack_state(state_path, &state)?;
            driver.report(
                "PREFERENCES SAVED",
                &[
                    format!("Preferences saved to {}.", shorten(env, state_path)),
                    "Agent configuration was not changed.".to_string(),
                ],
            )?;
            driver.ask("")?;
            continue;
        }
        if choice == category_count + 3 {
            let project_root = root();
            let adapter = CodexSkillAdapter::new(env.clone(), None);
            let plan = adapter.preview(
                &project_root,
                &nix_core_skill().id,
                nix_core::components::LifecycleOperation::Install,
                None,
            )?;
            let mut lines = vec![
                format!(
                    "Preview: {} {}",
                    plan.action.as_str(),
                    nix_core_skill().name
                ),
                format!(
                    "Target: {}",
                    shorten(env, std::path::Path::new(&plan.target_path))
                ),
            ];
            if let Some(reason) = &plan.reason {
                lines.push(format!("Reason: {reason}"));
            }
            driver.report("NIX CORE SKILL", &lines)?;
            if matches!(
                plan.action,
                LifecyclePlanAction::Install | LifecyclePlanAction::Update
            ) {
                if driver.confirm("Apply this global change?", "Yes, apply", "No, cancel")? {
                    let result = if plan.action == LifecyclePlanAction::Update {
                        adapter.update(&project_root, &nix_core_skill().id)?
                    } else {
                        adapter.install(&project_root, &nix_core_skill().id)?
                    };
                    let mut lines = vec![format!(
                        "{}: {}",
                        result.action.as_str(),
                        nix_core_skill().name
                    )];
                    if let Some(backup) = &result.backup_id {
                        lines.push(format!("Backup: {backup}"));
                    }
                    driver.report("NIX CORE SKILL", &lines)?;
                } else {
                    driver.report("NIX CORE SKILL", &["No files changed.".to_string()])?;
                }
            }
            driver.ask("")?;
            continue;
        }
        if choice == category_count + 4 {
            manage_security_hooks(env, driver)?;
            continue;
        }
        if choice == category_count + 5 {
            manage_project_skills(env, driver)?;
            continue;
        }
        if choice == category_count + 6 {
            show_workflow_commands(env, driver)?;
            continue;
        }
        if choice == category_count + 7 {
            manage_specialist_agents(env, driver)?;
            continue;
        }
        if choice == category_count + 8 {
            manage_agent_models(env, driver)?;
            continue;
        }
        if choice == category_count + 9 {
            manage_mcp_integrations(env, driver)?;
            continue;
        }
        if choice == category_count + 10 {
            show_tasks(driver)?;
            continue;
        }
        if choice == category_count + 11 {
            show_subagents(env, driver)?;
            continue;
        }
        let Some(category) = categories.get((choice - 1) as usize) else {
            continue;
        };
        if *category == "MCPs" {
            manage_mcp_integrations(env, driver)?;
            continue;
        }
        let entries: Vec<&ComponentSpec> = COMPONENTS
            .iter()
            .filter(|component| component.category == *category)
            .collect();
        let mut back = false;
        while !back {
            driver.clear()?;
            let mut choices: Vec<String> = entries
                .iter()
                .map(|component| {
                    let mark = if selected.contains(component.id) {
                        "x"
                    } else {
                        " "
                    };
                    let state_label = if component.id.starts_with("workflow.") {
                        format!(
                            "enabled: {}",
                            if selected.contains(component.id) {
                                "yes"
                            } else {
                                "no"
                            }
                        )
                    } else {
                        format!(
                            "selected preference: {}",
                            if selected.contains(component.id) {
                                "yes"
                            } else {
                                "no"
                            }
                        )
                    };
                    format!(
                        "[{mark}] {} — {} ({state_label})",
                        component.name, component.description
                    )
                })
                .collect();
            choices.push("Done".to_string());
            let item_choice = driver.select(
                "Choose an item to toggle",
                &choices,
                &category.to_uppercase(),
                None,
                None,
            )?;
            if item_choice < 0 || item_choice == entries.len() as i64 {
                back = true;
                continue;
            }
            if let Some(item) = entries.get(item_choice as usize) {
                if selected.contains(item.id) {
                    selected.remove(item.id);
                } else {
                    selected.insert(item.id.to_string());
                }
            }
        }
    }
}

fn manage_security_hooks(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let project_root = root();
    let installer = SecurityHooksInstaller::new(env.clone());
    let mut back = false;
    while !back {
        driver.clear()?;
        let status = installer.status(&project_root);
        driver.report(
            "GLOBAL SECURITY HOOKS",
            &[
                "Global destructive-operation safeguards".to_string(),
                format!(
                    "Codex: {}",
                    if status.codex_enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                ),
                format!(
                    "OpenCode V1/V2: {}",
                    if status.opencode_enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                ),
                "Shells: PowerShell, cmd.exe, Git Bash/MSYS".to_string(),
            ],
        )?;
        let action = driver.select(
            "Choose an action",
            &[
                "Preview and enable".to_string(),
                "Disable".to_string(),
                "Back".to_string(),
            ],
            "GLOBAL SECURITY HOOKS",
            None,
            None,
        )?;
        if action == 2 || action < 0 {
            back = true;
            continue;
        }
        if action == 0 {
            let plan = installer.preview(&project_root);
            let mut lines = vec![
                format!("Preview: {}", plan.action.as_str()),
                format!(
                    "Codex: {}",
                    shorten(env, std::path::Path::new(&plan.targets.codex))
                ),
                format!(
                    "OpenCode: {}",
                    shorten(env, std::path::Path::new(&plan.targets.opencode))
                ),
            ];
            if let Some(reason) = &plan.reason {
                lines.push(format!("Reason: {reason}"));
            }
            driver.report("SECURITY HOOKS", &lines)?;
            if plan.action == nix_core::security::SecurityHooksPlanAction::Conflict {
                driver.ask("")?;
                continue;
            }
            if plan.action == nix_core::security::SecurityHooksPlanAction::AlreadyCurrent {
                driver.report(
                    "SECURITY HOOKS",
                    &["Security hooks are already installed.".to_string()],
                )?;
                driver.ask("")?;
                continue;
            }
            if driver.confirm("Install these global hooks?", "Yes, apply", "No, cancel")? {
                let result = installer.install(&project_root)?;
                driver.report("SECURITY HOOKS", &[format!("Security hooks {result}.")])?;
            } else {
                driver.report("SECURITY HOOKS", &["No files changed.".to_string()])?;
            }
            driver.ask("")?;
            continue;
        }
        if action == 1 {
            if driver.confirm(
                "Remove only Nix-owned global hooks and preserve user-owned entries?",
                "Yes, apply",
                "No, cancel",
            )? {
                installer.uninstall(&project_root)?;
                driver.report(
                    "SECURITY HOOKS",
                    &["Nix-owned security hooks removed.".to_string()],
                )?;
            } else {
                driver.report("SECURITY HOOKS", &["No files changed.".to_string()])?;
            }
            driver.ask("")?;
        }
    }
    Ok(())
}

fn manage_project_skills(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let project_root = root();
    let mut back = false;
    while !back {
        driver.clear()?;
        let statuses = get_skill_status(env, &project_root, &SkillInstallerOptions::default())?;
        let catalog = skill_catalog();
        let mut choices: Vec<String> = catalog
            .iter()
            .map(|entry| {
                let state = statuses
                    .iter()
                    .filter(|status| status.id == entry.id)
                    .map(|status| format!("{}: {}", status.agent, status.state.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ");
                let dependencies = if entry.dependencies.is_empty() {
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
                };
                format!(
                    "{} — {} (compatible: {}; dependencies: {dependencies}; {})",
                    entry.name,
                    entry.description,
                    entry
                        .compatible_agents
                        .iter()
                        .map(|agent| agent.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    if state.is_empty() {
                        "not installed"
                    } else {
                        state.as_str()
                    }
                )
            })
            .collect();
        choices.push("Back".to_string());
        let skill_index = driver.select("Choose a skill", &choices, "GLOBAL SKILLS", None, None)?;
        if skill_index < 0 || skill_index == catalog.len() as i64 {
            back = true;
            continue;
        }
        let entry = &catalog[skill_index as usize];
        let current = statuses
            .iter()
            .filter(|status| status.id == entry.id)
            .map(|status| format!("{}: {}", status.agent, status.state.as_str()))
            .collect::<Vec<_>>()
            .join(", ");
        let panel_title = entry.name.to_uppercase();
        driver.report(
            &panel_title,
            &[
                format!("Source: {}", describe_skill_source(&entry.source)),
                format!("License: {}; version: {}", entry.license, entry.version),
                format!(
                    "Compatible agents: {}",
                    entry
                        .compatible_agents
                        .iter()
                        .map(|agent| agent.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                format!(
                    "Dependencies: {}",
                    if entry.dependencies.is_empty() {
                        "none".to_string()
                    } else {
                        entry
                            .dependencies
                            .iter()
                            .map(|item| item.description().to_string())
                            .collect::<Vec<_>>()
                            .join("; ")
                    }
                ),
                format!("Status: {current}"),
            ],
        )?;
        let action = driver.select(
            "Choose a skill action",
            &[
                "Preview/install for OpenCode".to_string(),
                "Preview/install for Codex".to_string(),
                "Remove OpenCode".to_string(),
                "Remove Codex".to_string(),
                "Back".to_string(),
            ],
            &panel_title,
            None,
            None,
        )?;
        if action == 4 || action < 0 {
            continue;
        }
        let agent = match action {
            0 | 2 => Agent::OpenCode,
            1 | 3 => Agent::Codex,
            _ => continue,
        };
        if action == 0 || action == 1 {
            let plan = preview_skill(
                env,
                &project_root,
                &entry.id,
                agent,
                &SkillInstallerOptions::default(),
            )?;
            let mut lines = vec![
                format!("Preview: {}", plan.action.as_str()),
                format!(
                    "Target: {}",
                    shorten(env, std::path::Path::new(&plan.target_path))
                ),
            ];
            if !plan.missing.is_empty() {
                lines.push(format!(
                    "Blocking dependencies: {}",
                    plan.missing.join("; ")
                ));
            }
            if let Some(reason) = &plan.reason {
                lines.push(format!("Reason: {reason}"));
            }
            driver.report(&panel_title, &lines)?;
            if matches!(
                plan.action,
                SkillPlanAction::Install | SkillPlanAction::Update
            ) && !plan.missing.is_empty()
            {
                driver.report(
                    &panel_title,
                    &[
                        "Installation is unavailable until the required dependencies are present."
                            .to_string(),
                    ],
                )?;
            } else if matches!(
                plan.action,
                SkillPlanAction::Install | SkillPlanAction::Update
            ) {
                if driver.confirm("Apply this global change?", "Yes, apply", "No, cancel")? {
                    match install_skill(
                        env,
                        &project_root,
                        &entry.id,
                        agent,
                        &SkillInstallerOptions::default(),
                    ) {
                        Ok(result) => driver.report(
                            &panel_title,
                            &[
                                format!("{}: {} [{agent}]", result.action, entry.name),
                                format!("Files: {}", result.file_count),
                            ],
                        )?,
                        Err(error) => driver.report(&panel_title, &[error.to_string()])?,
                    }
                } else {
                    driver.report(&panel_title, &["No files changed.".to_string()])?;
                }
            }
        } else if driver.confirm("Remove this Nix-managed skill?", "Yes, apply", "No, cancel")? {
            match remove_skill(
                env,
                &project_root,
                &entry.id,
                agent,
                &SkillInstallerOptions::default(),
            ) {
                Ok(_) => driver.report(
                    &panel_title,
                    &[format!("removed: {} [{agent}]", entry.name)],
                )?,
                Err(error) => driver.report(&panel_title, &[error.to_string()])?,
            }
        } else {
            driver.report(&panel_title, &["No files changed.".to_string()])?;
        }
        driver.ask("")?;
    }
    Ok(())
}

fn show_workflow_commands(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let state = load_stack_state(&env.stack_state_path())?;
    let availabilities = resolve_command_availability(&state);
    let mut lines = Vec::new();
    for availability in &availabilities {
        let command = &availability.command;
        lines.push(format!("{} — {}", command.slash, command.description));
        lines.push(format!(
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
        ));
        lines.push(format!(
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
        ));
        lines.push(format!("  Artifacts: {}", command.artifacts.join(", ")));
        lines.push(String::new());
    }
    driver.report("NIX COMMANDS", &lines)?;
    let action = driver.select(
        "Choose an action",
        &[
            "Install/update commands for OpenCode".to_string(),
            "Install/update commands for Codex".to_string(),
            "Remove Nix-managed commands from OpenCode".to_string(),
            "Remove Nix-managed commands from Codex".to_string(),
            "Back".to_string(),
        ],
        "WORKFLOW COMMANDS",
        None,
        None,
    )?;
    if action == 4 || action < 0 {
        return Ok(());
    }
    let agent = match action {
        0 | 2 => Agent::OpenCode,
        1 | 3 => Agent::Codex,
        _ => return Ok(()),
    };
    let removing = action == 2 || action == 3;
    let command_paths: Vec<PathBuf> = workflow_command_catalog()
        .iter()
        .map(|command| match agent {
            Agent::OpenCode => env
                .opencode_commands_directory()
                .join(format!("{}.md", command.id)),
            Agent::Codex => env
                .global_skill_target_path(
                    Agent::Codex,
                    command.codex_skill_id.as_deref().unwrap_or(&command.id),
                )
                .join("SKILL.md"),
        })
        .collect();
    let preview_title = if removing {
        "COMMAND REMOVAL"
    } else {
        "COMMAND INSTALL"
    };
    let mut lines = vec![
        format!(
            "[{agent}] {}",
            if removing {
                "Removal preview"
            } else {
                "Installation preview"
            }
        ),
        String::new(),
    ];
    for target in &command_paths {
        lines.push(format!(
            "{} {}",
            if removing { "-" } else { "+" },
            shorten(env, target)
        ));
    }
    lines.push(String::new());
    lines.push("Unmanaged files are preserved.".to_string());
    driver.report(preview_title, &lines)?;
    if driver.confirm(
        &format!(
            "{}?",
            if removing {
                "Remove only Nix-managed commands"
            } else {
                "Install available commands"
            }
        ),
        "Yes, apply",
        "No, cancel",
    )? {
        let project_root = root();
        let result = if removing {
            remove_agent_commands(env, &project_root, agent)?
        } else {
            install_agent_commands(env, &project_root, &state, agent)?
        };
        let mut lines = vec![format!(
            "{}: {} command files.",
            if removing { "Removed" } else { "Installed" },
            if removing {
                result.removed.len()
            } else {
                result.installed.len()
            }
        )];
        for item in &result.skipped {
            lines.push(format!(
                "Preserved: {} — {}",
                shorten_path_str(env, &item.path),
                item.reason
            ));
        }
        driver.report(preview_title, &lines)?;
    } else {
        driver.report(preview_title, &["No files changed.".to_string()])?;
    }
    driver.ask("")?;
    Ok(())
}

fn shorten_path_str(env: &Environment, value: &str) -> String {
    let home = env.home_directory();
    let home_text = home.to_string_lossy().to_string();
    if home_text.is_empty() {
        value.to_string()
    } else {
        value.replace(&home_text, "~")
    }
}

fn choose_agent_target(driver: &mut dyn TuiDriver, label: &str) -> Result<Option<Agent>> {
    let choice = driver.select(
        &format!("Select the {label} target"),
        &[
            "OpenCode".to_string(),
            "Codex".to_string(),
            "Back".to_string(),
        ],
        &format!("{} TARGET", label.to_uppercase()),
        None,
        None,
    )?;
    Ok(match choice {
        0 => Some(Agent::OpenCode),
        1 => Some(Agent::Codex),
        _ => None,
    })
}

fn manage_specialist_agents(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let project_root = root();
    let catalog = specialist_agent_catalog().to_vec();
    let mut back = false;
    while !back {
        driver.clear()?;
        let statuses =
            get_specialist_agent_status(env, &project_root, &AgentInstallerOptions::default())?;
        let mut choices: Vec<String> = catalog
            .iter()
            .map(|entry| {
                let state = statuses
                    .iter()
                    .filter(|item| item.id == entry.id)
                    .map(|item| format!("{}: {}", item.agent, item.state.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{} — {} ({state})", entry.name, entry.description)
            })
            .collect();
        choices.push("Back".to_string());
        let specialist_index = driver.select(
            "Choose a specialist",
            &choices,
            "SPECIALIST AGENTS",
            None,
            None,
        )?;
        if specialist_index < 0 || specialist_index == catalog.len() as i64 {
            back = true;
            continue;
        }
        let entry = &catalog[specialist_index as usize];
        let Some(agent) = choose_agent_target(driver, "installation")? else {
            continue;
        };
        let action = driver.select(
            "Choose an action",
            &[
                "Preview and install/update".to_string(),
                "Remove Nix-managed specialist".to_string(),
                "Back".to_string(),
            ],
            &entry.name.to_uppercase(),
            None,
            None,
        )?;
        if action == 2 || action < 0 {
            continue;
        }
        if action == 0 {
            let config = load_nix_config(&project_root, env)?.config;
            let models = config.flat_agent_models();
            let options = AgentInstallerOptions {
                catalog: Some(catalog.clone()),
                models: Some(models.clone()),
            };
            let plan = preview_specialist_agent(env, &project_root, &entry.id, agent, &options)?;
            let mut lines = vec![
                format!("Preview: {}", plan.action.as_str()),
                format!(
                    "Target: {}",
                    shorten(env, std::path::Path::new(&plan.target_path))
                ),
                format!(
                    "Model: {}",
                    models
                        .get(&format!("{agent}:{}", entry.id))
                        .map(String::as_str)
                        .unwrap_or("(none assigned)")
                ),
            ];
            if let Some(reason) = &plan.reason {
                lines.push(format!("Reason: {reason}"));
            }
            driver.report(&entry.name.to_uppercase(), &lines)?;
            if matches!(
                plan.action,
                SpecialistAgentAction::Install | SpecialistAgentAction::Update
            ) {
                if driver.confirm("Apply this global change?", "Yes, apply", "No, cancel")? {
                    let result =
                        install_specialist_agent(env, &project_root, &entry.id, agent, &options)?;
                    let action_label = match result.action {
                        SpecialistAgentAction::Install => "installed",
                        SpecialistAgentAction::Update => "updated",
                        SpecialistAgentAction::AlreadyCurrent => "already-current",
                        SpecialistAgentAction::Conflict => "conflict",
                        SpecialistAgentAction::Incompatible => "incompatible",
                    };
                    driver.report(
                        &entry.name.to_uppercase(),
                        &[
                            format!("{action_label}: {} [{agent}]", entry.name),
                            format!(
                                "Target: {}",
                                shorten(env, std::path::Path::new(&result.target_path))
                            ),
                        ],
                    )?;
                } else {
                    driver.report(
                        &entry.name.to_uppercase(),
                        &["No files changed.".to_string()],
                    )?;
                }
            }
        } else if action == 1 {
            let current = statuses
                .iter()
                .find(|item| item.id == entry.id && item.agent == agent);
            let mut lines = vec![format!(
                "Removal preview: {} [{agent}] — {}",
                entry.name,
                current.map(|item| item.state.as_str()).unwrap_or("unknown")
            )];
            if let Some(item) = current {
                if item.state == nix_core::agents::SpecialistAgentState::Absent {
                    lines.push("Nothing to remove.".to_string());
                } else if !matches!(
                    item.state,
                    nix_core::agents::SpecialistAgentState::Current
                        | nix_core::agents::SpecialistAgentState::UpdateAvailable
                ) {
                    lines.push(
                        "Refusing removal because Nix cannot verify ownership and installed content."
                            .to_string(),
                    );
                }
            }
            driver.report(&entry.name.to_uppercase(), &lines)?;
            if let Some(item) = current {
                if matches!(
                    item.state,
                    nix_core::agents::SpecialistAgentState::Current
                        | nix_core::agents::SpecialistAgentState::UpdateAvailable
                ) {
                    if driver.confirm(
                        "Remove only the verified Nix-managed agent?",
                        "Yes, apply",
                        "No, cancel",
                    )? {
                        let options = AgentInstallerOptions {
                            catalog: Some(catalog.clone()),
                            ..AgentInstallerOptions::default()
                        };
                        let result = remove_specialist_agent(
                            env,
                            &project_root,
                            &entry.id,
                            agent,
                            &options,
                        )?;
                        driver.report(
                            &entry.name.to_uppercase(),
                            &[format!("{}: {} [{agent}]", result.action, entry.name)],
                        )?;
                    } else {
                        driver.report(
                            &entry.name.to_uppercase(),
                            &["No files changed.".to_string()],
                        )?;
                    }
                }
            }
        }
        driver.ask("")?;
    }
    Ok(())
}

fn manage_agent_models(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let project_root = root();
    let targets: [(&str, Agent); 2] = [("OpenCode", Agent::OpenCode), ("Codex", Agent::Codex)];
    loop {
        let choice = driver.select(
            "Configure models for which runtime?",
            &[
                targets[0].0.to_string(),
                targets[1].0.to_string(),
                "Back".to_string(),
            ],
            "AGENT MODELS",
            None,
            None,
        )?;
        if choice < 0 || choice >= targets.len() as i64 {
            return Ok(());
        }
        let target = targets[choice as usize].1;
        configure_target_models(env, driver, &project_root, target)?;
    }
}

fn configure_target_models(
    env: &Environment,
    driver: &mut dyn TuiDriver,
    project_root: &std::path::Path,
    target: Agent,
) -> Result<()> {
    let catalog = specialist_agent_catalog().to_vec();
    let agents: Vec<_> = catalog
        .iter()
        .filter(|entry| entry.supported_agents.contains(&target))
        .cloned()
        .collect();
    loop {
        let config = load_nix_config(project_root, env)?.config;
        let models = config.flat_agent_models();
        let options = AgentInstallerOptions {
            catalog: Some(catalog.clone()),
            models: Some(models.clone()),
        };
        let statuses = get_specialist_agent_status(env, project_root, &options)?;
        let list = list_models_for(env, target);
        let mut lines = vec![
            format!("Runtime: {target}"),
            format!(
                "Models available: {}",
                if list.models.is_empty() {
                    format!("none listed (source: {})", list.source)
                } else {
                    format!("{} from {}", list.models.len(), list.source)
                }
            ),
            String::new(),
        ];
        for entry in &agents {
            let state = statuses
                .iter()
                .find(|item| item.id == entry.id)
                .map(|item| item.state.as_str())
                .unwrap_or("absent");
            lines.push(format!(
                "{}: {} — {state}",
                entry.name,
                models
                    .get(&format!("{target}:{}", entry.id))
                    .map(String::as_str)
                    .unwrap_or("no model assigned")
            ));
        }
        if list.models.is_empty() {
            lines.push(String::new());
            lines.push(format!(
                "Nix will not invent a {target} model id. Type one, or configure the runtime first."
            ));
        }
        driver.report("AGENT MODELS", &lines)?;
        let mut choices: Vec<String> = agents
            .iter()
            .map(|entry| {
                format!(
                    "{} — {}",
                    entry.name,
                    models
                        .get(&format!("{target}:{}", entry.id))
                        .map(String::as_str)
                        .unwrap_or("no model")
                )
            })
            .collect();
        choices.push("Back".to_string());
        let index = driver.select(
            "Choose an agent",
            &choices,
            &format!("{} MODELS", target.as_str().to_uppercase()),
            None,
            None,
        )?;
        if index < 0 || index >= agents.len() as i64 {
            return Ok(());
        }
        let entry = &agents[index as usize];
        let current = models.get(&format!("{target}:{}", entry.id)).cloned();
        let mut options = list
            .models
            .iter()
            .map(|model| {
                if Some(model) == current.as_ref() {
                    format!("{model}  (current)")
                } else {
                    model.clone()
                }
            })
            .collect::<Vec<_>>();
        let typed_index = list.models.len();
        let clear_index = typed_index + 1;
        options.push("Type a model id".to_string());
        options.push("Clear the model".to_string());
        options.push("Back".to_string());
        let chosen = driver.select(
            &format!("Model for {}", entry.name),
            &options,
            &format!("{} MODELS", target.as_str().to_uppercase()),
            None,
            None,
        )?;
        if chosen < 0 || chosen == (typed_index + 2) as i64 {
            continue;
        }
        let model: Option<String> = if chosen as usize == typed_index {
            let typed = driver.ask("Model id: ")?.trim().to_string();
            if typed.is_empty() {
                continue;
            }
            Some(typed)
        } else if chosen as usize == clear_index {
            None
        } else {
            list.models.get(chosen as usize).cloned()
        };
        let mut next: BTreeMap<String, String> = models.clone();
        let key = format!("{target}:{}", entry.id);
        match model {
            Some(value) => {
                next.insert(key, value);
            }
            None => {
                next.remove(&key);
            }
        }
        write_default_nix_config(
            project_root,
            &ConfigOverrides {
                agent_models: Some(next.clone()),
                ..ConfigOverrides::default()
            },
            env,
        )?;
        let plan_options = AgentInstallerOptions {
            catalog: Some(catalog.clone()),
            models: Some(next.clone()),
        };
        let plan = preview_specialist_agent(env, project_root, &entry.id, target, &plan_options)?;
        if plan.action == SpecialistAgentAction::Install {
            install_specialist_agent(env, project_root, &entry.id, target, &plan_options)?;
        } else if plan.action == SpecialistAgentAction::Update {
            update_specialist_agent(env, project_root, &entry.id, target, &plan_options)?;
        }
    }
}

fn show_tasks(driver: &mut dyn TuiDriver) -> Result<()> {
    let documents = read_project_tasks(&root())?;
    let mut lines: Vec<String> = Vec::new();
    if documents.is_empty() {
        lines.push("No task document found under odd/tasks/.".to_string());
        lines.push(String::new());
        lines.push("Nix writes one for large authorized work.".to_string());
    }
    for document in &documents {
        let open = document.tasks.iter().filter(|task| !task.done).count();
        lines.push(format!(
            "{} ({}) — {} task(s), {open} open",
            document.title,
            document.file,
            document.tasks.len()
        ));
        for task in &document.tasks {
            lines.push(format!(
                "  {} {} {} — {}",
                if task.done { "[x]" } else { "[ ]" },
                task.id,
                task.specs,
                task.status
            ));
        }
        lines.push(String::new());
    }
    driver.report("TASKS", &lines)?;
    driver.wait()
}

fn show_subagents(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let project_root = root();
    let config = load_nix_config(&project_root, env)?.config;
    let models = config.flat_agent_models();
    let catalog = specialist_agent_catalog().to_vec();
    let options = AgentInstallerOptions {
        catalog: Some(catalog.clone()),
        models: Some(models.clone()),
    };
    let statuses = get_specialist_agent_status(env, &project_root, &options)?;
    let mut lines = Vec::new();
    for target in [Agent::OpenCode, Agent::Codex] {
        let entries: Vec<_> = catalog
            .iter()
            .filter(|entry| entry.supported_agents.contains(&target))
            .collect();
        let current = entries
            .iter()
            .filter(|entry| {
                statuses.iter().any(|status| {
                    status.id == entry.id
                        && status.agent == target
                        && status.state == nix_core::agents::SpecialistAgentState::Current
                })
            })
            .count();
        lines.push(format!("{target}: {current}/{} current", entries.len()));
        for entry in &entries {
            let state = statuses
                .iter()
                .find(|status| status.id == entry.id && status.agent == target)
                .map(|status| status.state.as_str())
                .unwrap_or("absent");
            let assigned = models.get(&format!("{target}:{}", entry.id));
            lines.push(format!(
                "  {} — {state}{}",
                entry.id,
                assigned
                    .map(|value| format!(" · {value}"))
                    .unwrap_or_default()
            ));
        }
        lines.push(String::new());
    }
    driver.report("SUBAGENTS", &lines)?;
    driver.wait()
}

fn manage_mcp_integrations(env: &Environment, driver: &mut dyn TuiDriver) -> Result<()> {
    let project_root = root();
    let mut back = false;
    while !back {
        driver.clear()?;
        let statuses = get_mcp_status(env, &project_root)?;
        let catalog = mcp_catalog();
        let mut choices: Vec<String> = catalog
            .iter()
            .map(|entry| {
                let state = statuses
                    .iter()
                    .filter(|item| item.id == entry.id)
                    .map(|item| format!("{}: {}", item.agent, item.state.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{} — {} ({state})", entry.name, entry.purpose)
            })
            .collect();
        choices.push("Back".to_string());
        let integration_index = driver.select(
            "Choose an integration",
            &choices,
            "Global MCP integrations",
            None,
            None,
        )?;
        if integration_index < 0 || integration_index == catalog.len() as i64 {
            back = true;
            continue;
        }
        let entry = &catalog[integration_index as usize];
        let Some(agent) = choose_agent_target(driver, "MCP")? else {
            continue;
        };
        if !entry.supported_agents.contains(&agent) {
            continue;
        }
        let status = statuses
            .iter()
            .find(|item| item.id == entry.id && item.agent == agent);
        let action = driver.select(
            "Choose an action",
            &[
                "Preview and install/update".to_string(),
                "Remove Nix-managed integration".to_string(),
                "Back".to_string(),
            ],
            &entry.name.to_uppercase(),
            None,
            None,
        )?;
        if action == 2 || action < 0 {
            continue;
        }
        if action == 0 {
            let plan = preview_mcp(env, &project_root, &entry.id, agent)?;
            let panel_title = entry.name.to_uppercase();
            let mut lines = vec![
                format!("Preview: {}", plan.action.as_str()),
                format!(
                    "Target: {}",
                    shorten(env, std::path::Path::new(&plan.target_path))
                ),
                format!("Network: {}", plan.network_access),
                format!(
                    "Credentials: {}",
                    if plan.credentials.required {
                        plan.credentials.env_vars.join(", ")
                    } else {
                        "none required".to_string()
                    }
                ),
                format!("Note: {}", plan.credentials.note),
            ];
            if !plan.prerequisites.missing.is_empty() {
                lines.push(format!(
                    "Missing prerequisites: {}",
                    plan.prerequisites.missing.join("; ")
                ));
            }
            if let Some(reason) = &plan.reason {
                lines.push(format!("Reason: {reason}"));
            }
            if !plan.prerequisites.satisfied {
                lines.push(
                    "Installation is unavailable until the listed prerequisites are present."
                        .to_string(),
                );
            }
            driver.report(&panel_title, &lines)?;
            if plan.prerequisites.satisfied
                && matches!(
                    plan.action,
                    nix_core::mcp::McpPlanAction::Install | nix_core::mcp::McpPlanAction::Update
                )
            {
                if driver.confirm("Apply this global change?", "Yes, apply", "No, cancel")? {
                    let result = install_mcp(env, &project_root, &entry.id, agent)?;
                    driver.report(
                        &panel_title,
                        &[format!("{}: {} [{agent}]", result.action, entry.name)],
                    )?;
                } else {
                    driver.report(&panel_title, &["No files changed.".to_string()])?;
                }
            }
        } else if action == 1 {
            let panel_title = entry.name.to_uppercase();
            let mut lines = vec![
                format!(
                    "Removal preview: {} [{agent}] — {}",
                    entry.name,
                    status.map(|item| item.state.as_str()).unwrap_or("unknown")
                ),
                entry.removal.clone(),
            ];
            if status.is_none()
                || status.is_some_and(|item| item.state == nix_core::mcp::McpInstallState::Absent)
            {
                lines.push("Nothing to remove.".to_string());
            } else if status.is_some_and(|item| {
                !matches!(
                    item.state,
                    nix_core::mcp::McpInstallState::Current
                        | nix_core::mcp::McpInstallState::UpdateAvailable
                )
            }) {
                lines.push(
                    "Refusing removal because Nix cannot verify ownership and installed content."
                        .to_string(),
                );
            }
            driver.report(&panel_title, &lines)?;
            if status.is_some_and(|item| {
                matches!(
                    item.state,
                    nix_core::mcp::McpInstallState::Current
                        | nix_core::mcp::McpInstallState::UpdateAvailable
                )
            }) {
                if driver.confirm(
                    "Remove only the verified Nix-managed integration?",
                    "Yes, apply",
                    "No, cancel",
                )? {
                    let result = remove_mcp(env, &project_root, &entry.id, agent)?;
                    driver.report(
                        &panel_title,
                        &[format!("{}: {} [{agent}]", result.action, entry.name)],
                    )?;
                } else {
                    driver.report(&panel_title, &["No files changed.".to_string()])?;
                }
            }
        }
        driver.ask("")?;
    }
    Ok(())
}
