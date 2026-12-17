pub mod authoring;
pub mod catalog;
pub mod contracts;
pub mod installer;

pub use authoring::{
    scaffold_global_skill, scaffold_project_agent_skill, scaffold_project_skill, ScaffoldResult,
};
pub use catalog::{
    find_skill_entry, find_skill_profile, skill_catalog, skill_profiles, SkillProfile,
};
pub use contracts::{
    describe_skill_source, SkillCatalogEntry, SkillDependency, SkillFileMap, SkillInstallPaths,
    SkillSource,
};
pub use installer::{
    adopt_skill, get_skill_status, global_skill_target_path, install_skill, local_skill_files,
    managed_skill_key, managed_skill_state_path, preview_skill, preview_skill_adoption,
    remove_skill, update_skill, SkillAdoptionAction, SkillAdoptionPlan, SkillAdoptionResult,
    SkillDependencyStatus, SkillInstallResult, SkillInstallState, SkillInstallerOptions, SkillPlan,
    SkillPlanAction, SkillStatusEntry,
};
