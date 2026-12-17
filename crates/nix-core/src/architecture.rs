use serde::{Deserialize, Serialize};

use crate::system::{ArchitectureSelectionInput, TeamSize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchitectureOption {
    pub id: String,
    pub name: String,
    pub fit_for: Vec<String>,
    pub avoid_when: Vec<String>,
}

fn option(id: &str, name: &str, fit_for: &[&str], avoid_when: &[&str]) -> ArchitectureOption {
    ArchitectureOption {
        id: id.to_string(),
        name: name.to_string(),
        fit_for: fit_for.iter().map(|value| value.to_string()).collect(),
        avoid_when: avoid_when.iter().map(|value| value.to_string()).collect(),
    }
}

pub fn architecture_options() -> Vec<ArchitectureOption> {
    vec![
        option(
            "simple-modular",
            "Simple Modular Application",
            &[
                "internal tools",
                "small products",
                "solo projects",
                "mcp utilities",
            ],
            &[
                "high rule density",
                "large teams",
                "many integration boundaries",
            ],
        ),
        option(
            "layered",
            "Layered Architecture",
            &[
                "standard backends",
                "conventional business apps",
                "moderate complexity",
            ],
            &[
                "fake layers",
                "domain-heavy systems that need stronger isolation",
            ],
        ),
        option(
            "clean-architecture",
            "Clean Architecture",
            &[
                "enterprise systems",
                "complex business rules",
                "high change pressure",
            ],
            &[
                "small CRUD apps",
                "low complexity tools",
                "ceremony without pressure",
            ],
        ),
        option(
            "modular-monolith",
            "Modular Monolith",
            &[
                "growing products",
                "multiple domains",
                "feature-rich platforms",
            ],
            &["tiny systems", "teams without module discipline"],
        ),
    ]
}

pub trait ArchitectureSelector {
    fn recommend(&self, input: &ArchitectureSelectionInput) -> Vec<ArchitectureOption>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultArchitectureSelector;

impl ArchitectureSelector for DefaultArchitectureSelector {
    fn recommend(&self, input: &ArchitectureSelectionInput) -> Vec<ArchitectureOption> {
        let options = architecture_options();
        let filter_ids = |ids: &[&str]| -> Vec<ArchitectureOption> {
            options
                .iter()
                .filter(|option| ids.contains(&option.id.as_str()))
                .cloned()
                .collect()
        };
        if input.complexity == crate::system::Complexity::High || input.team_size == TeamSize::Large
        {
            return filter_ids(&["clean-architecture", "modular-monolith"]);
        }
        if input.project_type == "mcp" || input.project_type == "tooling" {
            return filter_ids(&["simple-modular", "layered"]);
        }
        if input.complexity == crate::system::Complexity::Medium {
            return filter_ids(&["layered", "modular-monolith"]);
        }
        filter_ids(&["simple-modular", "layered"])
    }
}

pub fn recommend_architecture(input: &ArchitectureSelectionInput) -> Vec<ArchitectureOption> {
    DefaultArchitectureSelector.recommend(input)
}
