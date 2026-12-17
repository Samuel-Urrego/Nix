mod support;

use serde_json::json;

use nix_core::commands::{
    get_command_availability, install_agent_commands, is_workflow_command_id,
    remove_agent_commands, render_agent_command, resolve_command_availability,
    run_workflow_command, workflow_command_catalog,
};
use nix_core::config::{StackState, WorkflowSettings};
use nix_core::paths::Agent;
use nix_core::workflows::{
    advance_workflow, create_workflow, describe_next_action, list_workflow_records,
    load_workflow_record, save_workflow_record, skip_workflow_step, validate_workflow_record,
    workflow_step_ids, WorkflowKind, WorkflowStatus, WorkflowStepStatus,
};
use support::{test_context, write_file};

fn state_with_agents(workflows: WorkflowSettings) -> StackState {
    StackState {
        schema_version: 1,
        selected_components: vec![
            "agent.opencode".to_string(),
            "agent.codex".to_string(),
            "workflow.sdd".to_string(),
            "workflow.tdd".to_string(),
        ],
        agent_targets: vec!["opencode".to_string(), "codex".to_string()],
        workflows,
    }
}

#[test]
fn workflow_engine_runs_sdd_and_tdd_with_validation() {
    assert_eq!(
        workflow_step_ids(WorkflowKind::Sdd),
        &[
            "idea",
            "clarification",
            "specification",
            "tasks",
            "handoff",
            "verification"
        ]
    );
    assert_eq!(
        workflow_step_ids(WorkflowKind::Tdd),
        &["test-identification", "red", "green", "refactor", "proof"]
    );
    assert!(create_workflow(WorkflowKind::Sdd, "   ").is_err());

    let mut record = create_workflow(WorkflowKind::Sdd, "Guided onboarding").unwrap();
    assert_eq!(record.status, WorkflowStatus::Active);
    assert_eq!(record.current_step.as_deref(), Some("idea"));
    assert_eq!(record.steps.len(), 6);
    assert!(advance_workflow(&record, " ").is_err());
    for step in workflow_step_ids(WorkflowKind::Sdd) {
        assert_eq!(record.current_step.as_deref(), Some(*step));
        record = advance_workflow(&record, &format!("evidence for {step}")).unwrap();
    }
    assert_eq!(record.status, WorkflowStatus::Completed);
    assert!(record.current_step.is_none());
    assert!(record
        .steps
        .iter()
        .all(|step| step.status == WorkflowStepStatus::Done));
    assert!(advance_workflow(&record, "more").is_err());
    assert_eq!(
        describe_next_action(&record),
        "Workflow complete; no further step is required."
    );

    let tdd = create_workflow(WorkflowKind::Tdd, "Refactor parser").unwrap();
    assert_eq!(tdd.current_step.as_deref(), Some("test-identification"));
    let tdd = advance_workflow(&tdd, "test identified").unwrap();
    assert_eq!(tdd.current_step.as_deref(), Some("red"));
    assert!(skip_workflow_step(&tdd, "").is_err());
    let skipped = skip_workflow_step(&tdd, "docs-only change").unwrap();
    assert_eq!(skipped.current_step.as_deref(), Some("green"));
    assert_eq!(skipped.steps[1].status, WorkflowStepStatus::Skipped);
    assert_eq!(skipped.steps[1].reason.as_deref(), Some("docs-only change"));
    let after_green = advance_workflow(&skipped, "green").unwrap();
    assert!(skip_workflow_step(&after_green, "nope").is_err());
    let after_refactor = advance_workflow(&after_green, "refactor").unwrap();
    let done = advance_workflow(&after_refactor, "proof").unwrap();
    assert_eq!(done.status, WorkflowStatus::Completed);
    assert!(describe_next_action(&done).starts_with("Workflow complete"));
}

#[test]
fn workflow_store_persists_records_and_rejects_invalid_input() {
    let ctx = test_context();
    assert!(list_workflow_records(&ctx.env, &ctx.root)
        .unwrap()
        .is_empty());
    let record = create_workflow(WorkflowKind::Sdd, "Persisted").unwrap();
    save_workflow_record(&ctx.env, &ctx.root, &record).unwrap();
    let loaded = load_workflow_record(&ctx.env, &ctx.root, &record.id).unwrap();
    assert_eq!(loaded, record);
    let listed = list_workflow_records(&ctx.env, &ctx.root).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, record.id);
    let stored = ctx
        .env
        .project_workflows_directory(&ctx.root)
        .join(format!("{}.json", record.id));
    assert!(stored.exists());
    assert!(save_workflow_record(&ctx.env, &ctx.root, &record).is_ok());
    let bad_id = load_workflow_record(&ctx.env, &ctx.root, "../escape");
    assert!(bad_id.is_err());
    assert!(bad_id
        .unwrap_err()
        .to_string()
        .contains("Invalid workflow id"));

    let mut value = serde_json::to_value(&record).unwrap();
    value["schemaVersion"] = json!(2);
    assert!(validate_workflow_record(&value).is_err());
    let mut value = serde_json::to_value(&record).unwrap();
    value["kind"] = json!("unknown");
    assert!(validate_workflow_record(&value).is_err());
    let mut value = serde_json::to_value(&record).unwrap();
    value["steps"][0]["id"] = json!("wrong");
    assert!(validate_workflow_record(&value).is_err());
    let mut value = serde_json::to_value(&record).unwrap();
    value["status"] = json!("completed");
    assert!(validate_workflow_record(&value).is_err());
    let mut value = serde_json::to_value(&record).unwrap();
    value["status"] = json!("completed");
    value["currentStep"] = json!(null);
    for step in value["steps"].as_array_mut().unwrap() {
        step["status"] = json!("done");
        step["evidence"] = json!("x");
    }
    assert!(validate_workflow_record(&value).is_ok());
    let mut value = serde_json::to_value(&record).unwrap();
    value["currentStep"] = json!("tasks");
    assert!(validate_workflow_record(&value).is_err());
}

#[test]
fn workflow_command_catalog_and_availability_rules() {
    let catalog = workflow_command_catalog();
    assert_eq!(catalog.len(), 7);
    for id in [
        "new-feat",
        "refactor",
        "new-idea",
        "new-project",
        "araxys",
        "security-audit",
        "new-startup",
    ] {
        assert!(is_workflow_command_id(id), "missing {id}");
    }
    assert!(!is_workflow_command_id("unknown"));
    let availability = resolve_command_availability(&StackState::default());
    assert_eq!(availability.len(), 7);
    let new_project = availability
        .iter()
        .find(|item| item.command.id == "new-project")
        .unwrap();
    assert!(!new_project.cli_available);
    assert!(new_project
        .cli_reason
        .as_deref()
        .unwrap()
        .starts_with("Select OpenCode or Codex as an agent target in the TUI or stack state."));
    assert!(new_project.selected_agents.is_empty());

    let targets_only = StackState {
        agent_targets: vec!["opencode".to_string()],
        ..StackState::default()
    };
    let new_project = get_command_availability(&targets_only, "new-project").unwrap();
    assert!(new_project
        .cli_reason
        .unwrap()
        .contains("No installed agent component matches"));

    let enabled = state_with_agents(WorkflowSettings {
        sdd: true,
        tdd: true,
    });
    let new_project = get_command_availability(&enabled, "new-project").unwrap();
    assert!(new_project.cli_available && new_project.slash_available);
    assert!(new_project.workflow_enabled);
    let new_feat = get_command_availability(&enabled, "new-feat").unwrap();
    assert!(new_feat.cli_available && new_feat.slash_available);
    let refactor = get_command_availability(&enabled, "refactor").unwrap();
    assert!(refactor.cli_available);

    let missing_component = StackState {
        selected_components: vec!["agent.opencode".to_string()],
        agent_targets: vec!["opencode".to_string()],
        workflows: WorkflowSettings {
            sdd: true,
            tdd: true,
        },
        ..StackState::default()
    };
    let new_feat = get_command_availability(&missing_component, "new-feat").unwrap();
    assert!(!new_feat.cli_available);
    assert!(new_feat
        .cli_reason
        .unwrap()
        .contains("Missing required component(s): workflow.sdd."));

    let disabled = StackState {
        selected_components: vec!["agent.opencode".to_string(), "workflow.sdd".to_string()],
        agent_targets: vec!["opencode".to_string()],
        workflows: WorkflowSettings {
            sdd: false,
            tdd: false,
        },
        ..StackState::default()
    };
    let new_feat = get_command_availability(&disabled, "new-feat").unwrap();
    assert!(!new_feat.cli_available);
    assert!(new_feat
        .cli_reason
        .as_deref()
        .unwrap()
        .contains("SDD workflows are disabled."));
    let json = serde_json::to_value(&new_feat).unwrap();
    assert_eq!(json["cliAvailable"], json!(false));
    assert_eq!(json["command"]["workflowKind"], json!("sdd"));
}

#[test]
fn workflow_command_service_starts_workflows_and_renders_skill_prompts() {
    let ctx = test_context();
    let enabled = state_with_agents(WorkflowSettings {
        sdd: true,
        tdd: true,
    });
    let run = run_workflow_command(
        &ctx.env,
        &ctx.root,
        &enabled,
        "new-feat",
        "Guided onboarding",
    )
    .unwrap();
    let workflow = run.workflow.unwrap();
    assert_eq!(workflow.kind, WorkflowKind::Sdd);
    assert_eq!(workflow.title, "Guided onboarding");
    assert_eq!(
        run.prompt,
        "Follow the /new-feat workflow for: Guided onboarding"
    );
    assert_eq!(
        load_workflow_record(&ctx.env, &ctx.root, &workflow.id)
            .unwrap()
            .id,
        workflow.id
    );

    let disabled = state_with_agents(WorkflowSettings {
        sdd: false,
        tdd: false,
    });
    let before = list_workflow_records(&ctx.env, &ctx.root).unwrap().len();
    let error =
        run_workflow_command(&ctx.env, &ctx.root, &disabled, "new-feat", "Blocked").unwrap_err();
    assert!(error.to_string().contains("SDD workflows are disabled"));
    assert_eq!(
        list_workflow_records(&ctx.env, &ctx.root).unwrap().len(),
        before
    );

    let error = run_workflow_command(&ctx.env, &ctx.root, &enabled, "new-idea", "  ").unwrap_err();
    assert!(error
        .to_string()
        .contains("A title is required for /new-idea."));
    let idea =
        run_workflow_command(&ctx.env, &ctx.root, &enabled, "new-idea", "A new idea").unwrap();
    assert!(idea.workflow.is_none());
    assert!(idea.prompt.contains("# /new-idea"));
    assert!(idea.prompt.contains("Idea: A new idea"));
    assert!(idea.prompt.contains("blind-judge"));
    assert!(idea.prompt.contains("<slug>.json"));
    assert_eq!(
        list_workflow_records(&ctx.env, &ctx.root).unwrap().len(),
        before
    );

    let project = run_workflow_command(&ctx.env, &ctx.root, &enabled, "new-project", "").unwrap();
    assert!(project.prompt.contains("# /new-project"));
    assert!(project
        .prompt
        .contains(".agents/skills/<skill-id>/SKILL.md"));
    assert!(project
        .prompt
        .contains("No additional project constraints were provided."));
    let araxys =
        run_workflow_command(&ctx.env, &ctx.root, &enabled, "araxys", "protect routes").unwrap();
    assert!(araxys.prompt.contains("# /araxys"));
    assert!(araxys.prompt.contains("protect routes"));
    let security =
        run_workflow_command(&ctx.env, &ctx.root, &enabled, "security-audit", "").unwrap();
    assert!(security.prompt.contains("# /security-audit"));
    assert!(security
        .prompt
        .contains("all reachable application surfaces"));
    let startup = run_workflow_command(
        &ctx.env,
        &ctx.root,
        &enabled,
        "new-startup",
        "AI for plumbers",
    )
    .unwrap();
    assert!(startup.prompt.contains("# /new-startup"));
    assert!(startup.prompt.contains("AI for plumbers"));
}

#[test]
fn agent_command_rendering_install_remove_and_legacy_cleanup() {
    let ctx = test_context();
    let catalog = workflow_command_catalog();
    let new_feat = catalog
        .iter()
        .find(|command| command.id == "new-feat")
        .unwrap();
    let opencode = render_agent_command(new_feat, Agent::OpenCode, &ctx.env);
    assert!(opencode.contains("<!-- nix-ai:workflow-command id=new-feat -->"));
    assert!(opencode.contains("# /new-feat"));
    assert!(opencode.contains("workflow:command --id=new-feat"));
    let codex = render_agent_command(new_feat, Agent::Codex, &ctx.env);
    assert!(codex.contains("name: new-feat"));
    assert!(codex.contains("<!-- nix-ai:workflow-command id=new-feat -->"));
    let araxys = catalog
        .iter()
        .find(|command| command.id == "araxys")
        .unwrap();
    let araxys_codex = render_agent_command(araxys, Agent::Codex, &ctx.env);
    assert!(araxys_codex.contains("name: araxys"));
    assert!(araxys_codex.contains("# /araxys"));

    let enabled = state_with_agents(WorkflowSettings {
        sdd: true,
        tdd: true,
    });
    // Legacy wrapper directory owned by Nix gets cleaned up on install.
    let legacy = ctx
        .env
        .codex_user_skills_directory()
        .join("araxys-integration");
    write_file(
        &legacy.join("SKILL.md"),
        "<!-- nix-ai:workflow-command id=araxys -->\nold",
    );
    let result = install_agent_commands(&ctx.env, &ctx.root, &enabled, Agent::Codex).unwrap();
    assert!(!legacy.exists());
    assert!(result
        .removed
        .iter()
        .any(|path| path.contains("araxys-integration")));
    assert!(result
        .installed
        .iter()
        .any(|path| path.contains("nix-command-araxys")));
    assert!(ctx
        .env
        .codex_user_skills_directory()
        .join("nix-command-araxys")
        .join("SKILL.md")
        .exists());
    let removed = remove_agent_commands(&ctx.env, &ctx.root, Agent::Codex).unwrap();
    assert!(removed.installed.is_empty());
    assert!(removed.removed.len() >= 7);
    assert!(!ctx
        .env
        .codex_user_skills_directory()
        .join("nix-command-araxys")
        .exists());

    // OpenCode install, preserve unmanaged files, refuse overwrite, remove managed only.
    let unmanaged = ctx.env.opencode_commands_directory().join("new-idea.md");
    write_file(&unmanaged, "user-owned");
    let error = install_agent_commands(&ctx.env, &ctx.root, &enabled, Agent::OpenCode).unwrap_err();
    assert!(error
        .to_string()
        .contains("Refusing to overwrite unmanaged workflow command file"));

    // When a command is unavailable the managed file is removed and unmanaged files preserved.
    let empty = StackState::default();
    let managed = ctx.env.opencode_commands_directory().join("new-feat.md");
    write_file(
        &managed,
        "<!-- nix-ai:workflow-command id=new-feat -->\nold",
    );
    let result = install_agent_commands(&ctx.env, &ctx.root, &empty, Agent::OpenCode).unwrap();
    assert!(!managed.exists());
    // unmanaged new-idea exists while unavailable -> skipped preserved
    assert!(
        result
            .skipped
            .iter()
            .any(|skip| skip.path.contains("new-idea.md")
                && skip.reason == "unmanaged file preserved")
    );
    assert_eq!(std::fs::read_to_string(&unmanaged).unwrap(), "user-owned");
}
