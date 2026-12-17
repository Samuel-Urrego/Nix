mod support;

use nix_core::components::{
    component_catalog, get_component, nix_core_skill, CodexSkillAdapter, LifecycleOperation,
    LifecyclePlanAction, LifecycleResultAction,
};
use support::test_context;

fn adapter(ctx: &support::TestContext) -> CodexSkillAdapter {
    CodexSkillAdapter::new(ctx.env.clone(), None)
}

#[test]
fn nix_core_catalog_declares_codex_target_and_embedded_source() {
    let catalog = component_catalog();
    assert_eq!(catalog.len(), 1);
    let component = get_component("skill.nix-core").unwrap();
    assert_eq!(component.name, "Nix Core");
    assert_eq!(component.version, "1.0.0");
    assert_eq!(component.kind, "skill");
    assert_eq!(component.agent_targets, vec!["codex"]);
    assert_eq!(component.install_relative_path, ".agents/skills/nix-core");
    assert_eq!(component.source.license, "Apache-2.0");
    assert_eq!(nix_core_skill(), component);
    let source = nix_core::assets::embedded_skill_file("nix-core/SKILL.md").expect("embedded");
    let text = String::from_utf8_lossy(source);
    assert!(text.contains("name: nix-core"));
    assert!(text.contains("## Activation Contract"));
}

#[test]
fn component_preview_is_read_only_and_install_is_idempotent() {
    let ctx = test_context();
    let adapter = adapter(&ctx);
    let target = ctx.env.codex_user_skills_directory().join("nix-core");

    let plan = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Install,
            None,
        )
        .unwrap();
    assert_eq!(plan.action, LifecyclePlanAction::Install);
    assert_eq!(plan.target_path, target.to_string_lossy());
    assert!(!target.exists());

    let result = adapter.install(&ctx.root, "skill.nix-core").unwrap();
    assert_eq!(result.action, LifecycleResultAction::Installed);
    assert!(target.join("SKILL.md").exists());
    assert!(target.join(".nix-ai-managed.json").exists());
    assert!(std::fs::read_to_string(target.join(".nix-ai-managed.json"))
        .unwrap()
        .contains("skill.nix-core"));

    let result = adapter.install(&ctx.root, "skill.nix-core").unwrap();
    assert_eq!(result.action, LifecycleResultAction::AlreadyCurrent);
    let plan = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Update,
            None,
        )
        .unwrap();
    assert_eq!(plan.action, LifecyclePlanAction::AlreadyCurrent);
}

#[test]
fn unowned_component_destination_is_a_conflict_and_never_overwritten() {
    let ctx = test_context();
    let adapter = adapter(&ctx);
    let target = ctx.env.codex_user_skills_directory().join("nix-core");
    support::write_file(&target.join("SKILL.md"), "user-owned");
    let plan = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Install,
            None,
        )
        .unwrap();
    assert_eq!(plan.action, LifecyclePlanAction::Conflict);
    assert!(plan.reason.unwrap().contains("unowned"));
    let error = adapter.install(&ctx.root, "skill.nix-core").unwrap_err();
    assert!(error.to_string().contains("unowned"));
    assert_eq!(
        std::fs::read_to_string(target.join("SKILL.md")).unwrap(),
        "user-owned"
    );
}

#[test]
fn tampered_managed_files_are_detected() {
    let ctx = test_context();
    let adapter = adapter(&ctx);
    adapter.install(&ctx.root, "skill.nix-core").unwrap();
    let target = ctx.env.codex_user_skills_directory().join("nix-core");
    support::write_file(&target.join("SKILL.md"), "tampered");
    let plan = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Install,
            None,
        )
        .unwrap();
    assert_eq!(plan.action, LifecyclePlanAction::Conflict);
    assert!(plan.reason.unwrap().contains("modified"));
    let error = adapter.uninstall(&ctx.root, "skill.nix-core").unwrap_err();
    assert!(error.to_string().contains("modified") || error.to_string().contains("differ"));
}

#[test]
fn update_backup_restore_and_uninstall_lifecycle() {
    let ctx = test_context();
    let adapter = adapter(&ctx);
    let target = ctx.env.codex_user_skills_directory().join("nix-core");
    adapter.install(&ctx.root, "skill.nix-core").unwrap();

    let backup = adapter.backup(&ctx.root, "skill.nix-core").unwrap();
    assert_eq!(backup.action, LifecycleResultAction::BackedUp);
    assert!(backup.backup_id.is_some());
    let backups = adapter.list_backups("skill.nix-core").unwrap();
    assert_eq!(backups.len(), 1);

    let restore = adapter
        .restore(&ctx.root, "skill.nix-core", &backups[0].backup_id)
        .unwrap_err();
    assert!(restore.to_string().contains("refuses to overwrite"));

    let uninstall = adapter.uninstall(&ctx.root, "skill.nix-core").unwrap();
    assert_eq!(uninstall.action, LifecycleResultAction::Uninstalled);
    assert!(uninstall.backup_id.is_some());
    assert!(!target.exists());
    assert_eq!(adapter.list_backups("skill.nix-core").unwrap().len(), 2);

    let restored = adapter
        .restore(&ctx.root, "skill.nix-core", &backups[0].backup_id)
        .unwrap();
    assert_eq!(restored.action, LifecycleResultAction::Restored);
    assert!(target.join("SKILL.md").exists());

    let bad = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Restore,
            Some("not-a-backup-id"),
        )
        .unwrap();
    assert_eq!(bad.action, LifecyclePlanAction::Conflict);
    assert!(bad.reason.unwrap().contains("Invalid backup ID"));
}

#[test]
fn upgrade_flow_from_older_catalog_version_creates_backup() {
    let ctx = test_context();
    let adapter = adapter(&ctx);
    adapter.install(&ctx.root, "skill.nix-core").unwrap();
    let target = ctx.env.codex_user_skills_directory().join("nix-core");

    let mut older = nix_core::components::component_catalog();
    older[0].version = "1.0.0".to_string();
    // Simulate an installed older version by rewriting the owner record version.
    let owner_path = target.join(".nix-ai-managed.json");
    let mut owner: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&owner_path).unwrap()).unwrap();
    owner["version"] = serde_json::json!("0.9.0");
    support::write_file(&owner_path, &serde_json::to_string_pretty(&owner).unwrap());

    let plan = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Update,
            None,
        )
        .unwrap();
    assert_eq!(plan.action, LifecyclePlanAction::Update);
    let updated = adapter.update(&ctx.root, "skill.nix-core").unwrap();
    assert_eq!(updated.action, LifecycleResultAction::Updated);
    assert!(updated.backup_id.is_some());
    let owner: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&owner_path).unwrap()).unwrap();
    assert_eq!(owner["version"], "1.0.0");
    assert_eq!(adapter.list_backups("skill.nix-core").unwrap().len(), 1);
}

#[test]
fn restore_rejects_invalid_backup_and_downgrade_or_same_version_conflicts() {
    let ctx = test_context();
    let adapter = adapter(&ctx);
    let plan = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Restore,
            None,
        )
        .unwrap();
    assert_eq!(plan.action, LifecyclePlanAction::Conflict);
    assert!(plan.reason.unwrap().contains("backup ID is required"));

    let not_installed = adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Uninstall,
            None,
        )
        .unwrap();
    assert_eq!(not_installed.action, LifecyclePlanAction::NotInstalled);

    adapter.install(&ctx.root, "skill.nix-core").unwrap();
    let mut older_catalog = nix_core::components::component_catalog();
    older_catalog[0].version = "0.5.0".to_string();
    let older_adapter = CodexSkillAdapter::with_catalog(ctx.env.clone(), None, older_catalog);
    let conflict = older_adapter
        .preview(
            &ctx.root,
            "skill.nix-core",
            LifecycleOperation::Update,
            None,
        )
        .unwrap();
    assert_eq!(conflict.action, LifecyclePlanAction::Conflict);
    assert!(conflict
        .reason
        .unwrap()
        .contains("refusing a same-version replacement or downgrade"));
}
