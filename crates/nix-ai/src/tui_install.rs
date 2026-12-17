use std::collections::BTreeMap;
use std::path::Path;

use nix_core::agents::{
    install_specialist_agent, preview_specialist_agent, specialist_agent_catalog,
    AgentInstallerOptions, SpecialistAgentAction, SpecialistAgentPlan,
};
use nix_core::commands::{install_agent_commands, resolve_command_availability};
use nix_core::config::{load_nix_config, load_stack_state, save_stack_state, StackState};
use nix_core::detection::{detect_agent_targets, AgentDetection};
use nix_core::error::Result;
use nix_core::mcp::{install_mcp, mcp_catalog, preview_mcp, McpPlan, McpPlanAction};
use nix_core::paths::{shorten_path, Agent, Environment};
use nix_core::skills::{
    get_skill_status, install_skill, preview_skill, skill_catalog, SkillCatalogEntry,
    SkillInstallerOptions, SkillPlan, SkillPlanAction,
};

use crate::tui::{pause, shorten, TuiDriver, TuiRunOptions};

#[derive(Debug)]
pub(crate) struct InstallPreview {
    pub lines: Vec<String>,
    pub effective_state: StackState,
    pub skill_plans: Vec<(SkillPlan, Agent, String)>,
    pub agent_plans: Vec<(SpecialistAgentPlan, Agent, String)>,
    pub mcp_plans: Vec<(McpPlan, Agent, String)>,
    pub runtime_notes: Vec<String>,
    pub targets: Vec<Agent>,
    pub agent_models: BTreeMap<String, String>,
}

pub(crate) fn run_guided_install(
    env: &Environment,
    driver: &mut dyn TuiDriver,
    state_path: &Path,
    options: &TuiRunOptions,
) -> Result<()> {
    let root = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let skill_options = options.skill_options.clone();
    let catalog: Vec<SkillCatalogEntry> =
        skill_options.catalog.clone().unwrap_or_else(skill_catalog);
    let detections = detect_agent_targets(env);

    let mut detection_lines = Vec::new();
    for detection in &detections {
        detection_lines.push(format!(
            "{}: {}",
            detection.label,
            if detection.detected {
                "detected"
            } else {
                "not detected"
            }
        ));
        for evidence in &detection.evidence {
            detection_lines.push(format!(
                "  {}",
                shorten_path(evidence, Some(env.home_directory().as_path()))
            ));
        }
        if !detection.detected {
            detection_lines.push(
                "  No application configuration or CLI was found on this machine.".to_string(),
            );
        }
    }
    driver.report("TARGET DETECTION", &detection_lines)?;

    let available: Vec<&AgentDetection> = detections
        .iter()
        .filter(|detection| detection.detected)
        .collect();
    if available.is_empty() {
        pause(
            driver,
            "NOTHING TO INSTALL",
            vec![
                "Nix will not install into an application it cannot detect.".to_string(),
                "Nothing was changed.".to_string(),
            ],
            None,
        )?;
        return Ok(());
    }

    let mode_choices = vec![
        "Install everything (recommended)".to_string(),
        "Choose targets and skills".to_string(),
    ];
    let target_choices: Vec<String> = available
        .iter()
        .map(|detection| {
            format!(
                "{} — signalled by {}",
                detection.label,
                detection.evidence.first().map(String::as_str).unwrap_or("")
            )
        })
        .collect();
    let available_agents: Vec<Agent> = available.iter().map(|detection| detection.agent).collect();

    let cancel_note_base = "Nothing was changed.".to_string();
    let mut cancel_note = cancel_note_base;
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Step {
        Mode,
        Targets,
        Skills,
        Mcp,
        Preview,
    }
    let mut step = Step::Mode;
    let mut mode_index = 0i64;
    let mut targets: Vec<Agent> = Vec::new();
    let mut skills: Vec<SkillCatalogEntry> = Vec::new();
    let mut target_agents: Vec<Agent> = available_agents.clone();
    let mut skill_ids: Option<Vec<String>> = None;
    let mut mcp_ids: Vec<String> = mcp_catalog().iter().map(|entry| entry.id.clone()).collect();
    let selection: Option<InstallPreview> = loop {
        match step {
            Step::Mode => {
                driver.clear()?;
                let mode = driver.select(
                    "How do you want to install?",
                    &mode_choices,
                    "INSTALL MODE",
                    None,
                    Some(mode_index),
                )?;
                if mode < 0 {
                    break None;
                }
                mode_index = mode;
                if mode == 0 {
                    targets = available_agents.clone();
                    skills = catalog
                        .iter()
                        .filter(|entry| {
                            targets
                                .iter()
                                .any(|agent| entry.compatible_agents.contains(agent))
                        })
                        .cloned()
                        .collect();
                    mcp_ids = mcp_catalog().iter().map(|entry| entry.id.clone()).collect();
                    step = Step::Preview;
                } else {
                    step = Step::Targets;
                }
            }
            Step::Targets => {
                driver.clear()?;
                let initial: Vec<usize> = target_agents
                    .iter()
                    .filter_map(|agent| available_agents.iter().position(|item| item == agent))
                    .collect();
                let picks = driver.multi_select(
                    "Where should Nix install? (all targets are global)",
                    &target_choices,
                    "INSTALL TARGETS",
                    &initial,
                )?;
                let Some(picks) = picks else {
                    step = Step::Mode;
                    continue;
                };
                let next: Vec<Agent> = picks
                    .iter()
                    .filter_map(|index| available_agents.get(*index).copied())
                    .collect();
                if next.is_empty() {
                    pause(
                        driver,
                        "NO TARGET SELECTED",
                        vec![
                            "Pick at least one target: Nix installs only where it can detect an application."
                                .to_string(),
                            "Nothing was changed.".to_string(),
                        ],
                        Some("Press Enter to choose targets again."),
                    )?;
                    step = Step::Targets;
                    continue;
                }
                target_agents = next.clone();
                targets = next;
                step = Step::Skills;
            }
            Step::Skills => {
                let statuses = get_skill_status(env, &root, &skill_options)?;
                let entries: Vec<SkillCatalogEntry> = catalog
                    .iter()
                    .filter(|entry| {
                        targets
                            .iter()
                            .any(|agent| entry.compatible_agents.contains(agent))
                    })
                    .cloned()
                    .collect();
                let skill_choices: Vec<String> = entries
                    .iter()
                    .map(|entry| {
                        let state = statuses
                            .iter()
                            .filter(|status| {
                                status.id == entry.id && targets.contains(&status.agent)
                            })
                            .map(|status| format!("{}: {}", status.agent, status.state.as_str()))
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!(
                            "{} — {} (compatible: {}; {})",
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
                driver.clear()?;
                let initial: Vec<usize> = entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| {
                        skill_ids.as_ref().is_none_or(|ids| ids.contains(&entry.id))
                    })
                    .map(|(index, _)| index)
                    .collect();
                let picks = driver.multi_select(
                    "Which skills should Nix install? (space to toggle, search to filter, Next to continue)",
                    &skill_choices,
                    "GLOBAL SKILLS",
                    &initial,
                )?;
                let Some(picks) = picks else {
                    step = Step::Targets;
                    continue;
                };
                skills = picks
                    .iter()
                    .filter_map(|index| entries.get(*index).cloned())
                    .collect();
                skill_ids = Some(skills.iter().map(|entry| entry.id.clone()).collect());
                step = Step::Mcp;
            }
            Step::Mcp => {
                let entries: Vec<_> = mcp_catalog()
                    .into_iter()
                    .filter(|entry| {
                        targets
                            .iter()
                            .any(|agent| entry.supported_agents.contains(agent))
                    })
                    .collect();
                if entries.is_empty() {
                    mcp_ids = Vec::new();
                    step = Step::Preview;
                    continue;
                }
                driver.clear()?;
                let choices: Vec<String> = entries
                    .iter()
                    .map(|entry| format!("{} — {}", entry.name, entry.purpose))
                    .collect();
                let initial: Vec<usize> = entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| mcp_ids.contains(&entry.id))
                    .map(|(index, _)| index)
                    .collect();
                let picks = driver.multi_select(
                    "Which MCP integrations should Nix install? (space to toggle, Enter continue)",
                    &choices,
                    "MCP INTEGRATIONS",
                    &initial,
                )?;
                let Some(picks) = picks else {
                    step = Step::Skills;
                    continue;
                };
                mcp_ids = picks
                    .iter()
                    .filter_map(|index| entries.get(*index).map(|entry| entry.id.clone()))
                    .collect();
                step = Step::Preview;
            }
            Step::Preview => {
                let preview = build_install_preview(
                    env,
                    &root,
                    state_path,
                    &targets,
                    &skills,
                    &mcp_ids,
                    &skill_options,
                )?;
                driver.clear()?;
                driver.report("INSTALL PREVIEW", &preview.lines)?;
                let confirmed = driver.select(
                    "Apply these global changes?",
                    &["Yes, install".to_string(), "No, cancel".to_string()],
                    "CONFIRM",
                    None,
                    Some(1),
                )?;
                if confirmed < 0 {
                    step = if mode_index == 0 {
                        Step::Mode
                    } else {
                        Step::Mcp
                    };
                    continue;
                }
                if confirmed != 0 {
                    cancel_note = "No files changed.".to_string();
                    break None;
                }
                break Some(preview);
            }
        }
    };

    let Some(selection) = selection else {
        pause(driver, "INSTALL CANCELLED", vec![cancel_note], None)?;
        return Ok(());
    };

    driver.clear()?;
    let total = selection.targets.len()
        + selection.skill_plans.len()
        + selection.agent_plans.len()
        + selection.mcp_plans.len();
    let mut completed = 0usize;
    let mut installed_count = 0usize;
    let mut skipped_count = 0usize;
    let mut failures: Vec<String> = Vec::new();
    {
        let mut progress = driver.progress("INSTALLING", total);
        for agent in &selection.targets {
            progress.update(completed, &format!("Workflow commands for {agent}"));
            match install_agent_commands(env, &root, &selection.effective_state, *agent) {
                Ok(result) => {
                    installed_count += result.installed.len();
                    skipped_count += result.skipped.len();
                }
                Err(error) => failures.push(format!("commands [{agent}]: {error}")),
            }
            completed += 1;
            progress.update(completed, &format!("Workflow commands for {agent}"));
        }
        for (plan, agent, _name) in &selection.skill_plans {
            let label = format!("Skill {} [{}]", plan.id, agent);
            progress.update(completed, &label);
            if plan.action == SkillPlanAction::AlreadyCurrent {
                skipped_count += 1;
            } else if matches!(
                plan.action,
                SkillPlanAction::Conflict | SkillPlanAction::Incompatible
            ) {
                skipped_count += 1;
                failures.push(format!(
                    "{label}: {}{}",
                    plan.action.as_str(),
                    plan.reason
                        .as_ref()
                        .map(|reason| format!(" — {reason}"))
                        .unwrap_or_default()
                ));
            } else if !plan.missing.is_empty() {
                skipped_count += 1;
                failures.push(format!("{label}: skipped — missing dependencies"));
            } else {
                match install_skill(env, &root, &plan.id, *agent, &skill_options) {
                    Ok(result) => installed_count += result.file_count,
                    Err(error) => failures.push(format!("{label}: {error}")),
                }
            }
            completed += 1;
            progress.update(completed, &label);
        }
        for (plan, agent, name) in &selection.mcp_plans {
            let label = format!("MCP {name} [{agent}]");
            progress.update(completed, &label);
            if plan.action == McpPlanAction::AlreadyCurrent || !plan.prerequisites.satisfied {
                skipped_count += 1;
            } else if matches!(plan.action, McpPlanAction::Install | McpPlanAction::Update) {
                match install_mcp(env, &root, &plan.id, *agent) {
                    Ok(_) => installed_count += 1,
                    Err(error) => failures.push(format!("{label}: {error}")),
                }
            } else {
                skipped_count += 1;
                failures.push(format!(
                    "{label}: {}{}",
                    plan.action.as_str(),
                    plan.reason
                        .as_ref()
                        .map(|reason| format!(" — {reason}"))
                        .unwrap_or_default()
                ));
            }
            completed += 1;
            progress.update(completed, &label);
        }
        for (plan, agent, _name) in &selection.agent_plans {
            let label = format!("Agent {} [{}]", plan.id, agent);
            progress.update(completed, &label);
            if plan.action == SpecialistAgentAction::AlreadyCurrent {
                skipped_count += 1;
            } else if matches!(
                plan.action,
                SpecialistAgentAction::Install | SpecialistAgentAction::Update
            ) {
                let agent_options = AgentInstallerOptions {
                    catalog: Some(specialist_agent_catalog().to_vec()),
                    models: Some(selection.agent_models.clone()),
                };
                match install_specialist_agent(env, &root, &plan.id, *agent, &agent_options) {
                    Ok(_) => installed_count += 1,
                    Err(error) => failures.push(format!("{label}: {error}")),
                }
            } else {
                skipped_count += 1;
                failures.push(format!(
                    "{label}: {}{}",
                    plan.action.as_str(),
                    plan.reason
                        .as_ref()
                        .map(|reason| format!(" — {reason}"))
                        .unwrap_or_default()
                ));
            }
            completed += 1;
            progress.update(completed, &label);
        }

        save_stack_state(
            state_path,
            &StackState {
                schema_version: 1,
                selected_components: selection.effective_state.selected_components.clone(),
                agent_targets: selection
                    .targets
                    .iter()
                    .map(|agent| agent.to_string())
                    .collect(),
                workflows: selection.effective_state.workflows.clone(),
            },
        )?;

        let mut report = vec![format!(
            "Installed: {} files · Preserved: {} · Failed: {}",
            installed_count,
            skipped_count,
            failures.len()
        )];
        if !failures.is_empty() {
            report.push(String::new());
            for failure in &failures {
                report.push(format!("Failure: {failure}"));
            }
        }
        if !selection.runtime_notes.is_empty() {
            report.push(String::new());
            report.push(
                "Runtime tools these skills use (install them only when you need the skill):"
                    .to_string(),
            );
            for note in &selection.runtime_notes {
                report.push(format!("  · {note}"));
            }
        }
        report.push(String::new());
        report.push(
            "These changes are global; re-run the installer anytime to update them.".to_string(),
        );
        report.push(String::new());
        report.push("Press Enter to return to the home screen.".to_string());
        progress.finish(&report, Some("INSTALL COMPLETE"));
    }
    driver.wait()?;
    Ok(())
}

pub(crate) fn build_install_preview(
    env: &Environment,
    root: &Path,
    state_path: &Path,
    targets: &[Agent],
    skills: &[SkillCatalogEntry],
    mcp_ids: &[String],
    skill_options: &SkillInstallerOptions,
) -> Result<InstallPreview> {
    let state = load_stack_state(state_path)?;
    let workflows = if state.workflows.sdd || state.workflows.tdd {
        state.workflows.clone()
    } else {
        nix_core::config::WorkflowSettings {
            sdd: true,
            tdd: true,
        }
    };
    let mut selected_components: Vec<String> = Vec::new();
    let mut push_unique = |value: String| {
        if !selected_components.contains(&value) {
            selected_components.push(value);
        }
    };
    for id in &state.selected_components {
        if !id.starts_with("agent.") && id != "workflow.sdd" && id != "workflow.tdd" {
            push_unique(id.clone());
        }
    }
    for agent in targets {
        push_unique(format!("agent.{agent}"));
    }
    if workflows.sdd {
        push_unique("workflow.sdd".to_string());
    }
    if workflows.tdd {
        push_unique("workflow.tdd".to_string());
    }
    let effective_state = StackState {
        schema_version: 1,
        selected_components,
        agent_targets: targets.iter().map(|agent| agent.to_string()).collect(),
        workflows: workflows.clone(),
    };
    let availabilities = resolve_command_availability(&effective_state);
    let mut preview_lines = vec![
        format!(
            "Targets: {}",
            targets
                .iter()
                .map(|agent| agent.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        format!(
            "Workflows: SDD {} · TDD {} (core Nix workflows)",
            if workflows.sdd { "enabled" } else { "disabled" },
            if workflows.tdd { "enabled" } else { "disabled" }
        ),
        String::new(),
    ];
    for agent in targets {
        let mut installed = Vec::new();
        let mut skipped = Vec::new();
        for availability in &availabilities {
            let command = &availability.command;
            let target = match agent {
                Agent::OpenCode => env
                    .opencode_commands_directory()
                    .join(format!("{}.md", command.id)),
                Agent::Codex => env
                    .codex_user_skills_directory()
                    .join(
                        command
                            .codex_skill_id
                            .clone()
                            .unwrap_or_else(|| command.id.clone()),
                    )
                    .join("SKILL.md"),
            };
            if availability.slash_available {
                let name = if *agent == Agent::OpenCode {
                    target
                        .file_name()
                        .map(|value| value.to_string_lossy().to_string())
                        .unwrap_or_default()
                } else {
                    target
                        .parent()
                        .and_then(|parent| parent.file_name())
                        .map(|value| value.to_string_lossy().to_string())
                        .unwrap_or_default()
                };
                installed.push(name);
            } else {
                skipped.push(format!(
                    "{}: {}",
                    command.id,
                    availability
                        .slash_reason
                        .clone()
                        .unwrap_or_else(|| "unavailable".to_string())
                ));
            }
        }
        let directory = match agent {
            Agent::OpenCode => env.opencode_commands_directory(),
            Agent::Codex => env
                .global_skill_target_path(Agent::Codex, "example")
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default(),
        };
        preview_lines.push(format!(
            "Commands [{}] → {}",
            agent,
            shorten(env, &directory)
        ));
        if !installed.is_empty() {
            preview_lines.push(format!("  + {}", installed.join(", ")));
        }
        for entry in skipped {
            preview_lines.push(format!("  - {entry}"));
        }
        preview_lines.push(String::new());
    }

    let mut skill_plans = Vec::new();
    let mut runtime_notes = std::collections::BTreeSet::new();
    for entry in skills {
        for agent in targets {
            if !entry.compatible_agents.contains(agent) {
                continue;
            }
            let plan = preview_skill(env, root, &entry.id, *agent, skill_options)?;
            for dependency in &plan.dependencies {
                if !dependency.required && !dependency.satisfied {
                    runtime_notes.insert(dependency.description.clone());
                }
            }
            skill_plans.push((plan, *agent, entry.name.clone()));
        }
    }
    for agent in targets {
        let group: Vec<&(SkillPlan, Agent, String)> = skill_plans
            .iter()
            .filter(|(_, plan_agent, _)| plan_agent == agent)
            .collect();
        if group.is_empty() {
            continue;
        }
        let directory = Path::new(&group[0].0.target_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        preview_lines.push(format!("Skills [{}] → {}", agent, shorten(env, &directory)));
        let mut by_action: Vec<(String, Vec<String>)> = Vec::new();
        for (plan, _, name) in &group {
            let action = plan.action.as_str().to_string();
            match by_action
                .iter_mut()
                .find(|(existing, _)| existing == &action)
            {
                Some((_, names)) => names.push(name.clone()),
                None => by_action.push((action, vec![name.clone()])),
            }
        }
        for (action, names) in by_action {
            preview_lines.push(format!("  {action}: {}", names.join(", ")));
        }
        for (plan, _, name) in &group {
            if let Some(reason) = &plan.reason {
                preview_lines.push(format!("  {name}: {reason}"));
            }
            if !plan.missing.is_empty() {
                preview_lines.push(format!(
                    "  {name}: blocking dependencies — {}",
                    plan.missing.join("; ")
                ));
            }
        }
        preview_lines.push(String::new());
    }

    let mut mcp_plans = Vec::new();
    for entry in mcp_catalog() {
        if !mcp_ids.contains(&entry.id) {
            continue;
        }
        for agent in targets {
            if !entry.supported_agents.contains(agent) {
                continue;
            }
            let plan = preview_mcp(env, root, &entry.id, *agent)?;
            mcp_plans.push((plan, *agent, entry.name.clone()));
        }
    }
    for agent in targets {
        let group: Vec<&(McpPlan, Agent, String)> = mcp_plans
            .iter()
            .filter(|(_, plan_agent, _)| plan_agent == agent)
            .collect();
        if group.is_empty() {
            continue;
        }
        let directory = Path::new(&group[0].0.target_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        preview_lines.push(format!("MCP [{}] → {}", agent, shorten(env, &directory)));
        for (plan, _, name) in &group {
            let missing = if plan.prerequisites.satisfied {
                String::new()
            } else {
                format!(" (needs: {})", plan.prerequisites.missing.join("; "))
            };
            let reason = plan
                .reason
                .as_ref()
                .map(|reason| format!(" — {reason}"))
                .unwrap_or_default();
            preview_lines.push(format!(
                "  {}: {name}{missing}{reason}",
                plan.action.as_str()
            ));
        }
        preview_lines.push(String::new());
    }

    let nix_config = load_nix_config(root, env)?.config;
    let agent_models = nix_config.flat_agent_models();
    let agent_options = AgentInstallerOptions {
        catalog: Some(specialist_agent_catalog().to_vec()),
        models: Some(agent_models.clone()),
    };
    let mut agent_plans = Vec::new();
    for agent in targets {
        for entry in specialist_agent_catalog() {
            if !entry.supported_agents.contains(agent) {
                continue;
            }
            let plan = preview_specialist_agent(env, root, &entry.id, *agent, &agent_options)?;
            agent_plans.push((plan, *agent, entry.name.clone()));
        }
    }
    for agent in targets {
        let group: Vec<&(SpecialistAgentPlan, Agent, String)> = agent_plans
            .iter()
            .filter(|(_, plan_agent, _)| plan_agent == agent)
            .collect();
        if group.is_empty() {
            continue;
        }
        let directory = Path::new(&group[0].0.target_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        preview_lines.push(format!("Agents [{}] → {}", agent, shorten(env, &directory)));
        for (plan, _, name) in &group {
            let reason = plan
                .reason
                .as_ref()
                .map(|reason| format!(" — {reason}"))
                .unwrap_or_default();
            preview_lines.push(format!("  {}: {name}{reason}", plan.action.as_str()));
        }
        preview_lines.push(String::new());
    }
    let runtime_notes: Vec<String> = runtime_notes.into_iter().collect();
    if !runtime_notes.is_empty() {
        preview_lines.push(
            "Runtime tools these skills use (install them only when you need the skill):"
                .to_string(),
        );
        for note in &runtime_notes {
            preview_lines.push(format!("  · {note}"));
        }
        preview_lines.push(String::new());
    }
    preview_lines.push("Unmanaged files are always preserved.".to_string());
    Ok(InstallPreview {
        lines: preview_lines,
        effective_state,
        skill_plans,
        agent_plans,
        mcp_plans,
        runtime_notes,
        targets: targets.to_vec(),
        agent_models,
    })
}
