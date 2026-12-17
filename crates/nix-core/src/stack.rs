use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackDomain {
    pub name: String,
    pub technologies: Vec<String>,
    pub priority: String,
}

fn domain(name: &str, technologies: &[&str], priority: &str) -> StackDomain {
    StackDomain {
        name: name.to_string(),
        technologies: technologies.iter().map(|value| value.to_string()).collect(),
        priority: priority.to_string(),
    }
}

pub fn stack_inventory() -> Vec<StackDomain> {
    vec![
        domain(
            "Python Backend",
            &[
                "Python 3.13",
                "uv",
                "FastAPI",
                "Pydantic v2",
                "Pytest",
                "Ruff",
                "Mypy",
            ],
            "core",
        ),
        domain(
            "Frontend Content and UI",
            &["Astro", "React", "Vite", "Tailwind CSS"],
            "core",
        ),
        domain(
            ".NET Enterprise",
            &[
                ".NET 8",
                ".NET 10",
                "C#",
                "Blazor",
                "Dapper",
                "SQL Server",
                "Stored Procedures",
            ],
            "core",
        ),
        domain(
            "AI and Retrieval Apps",
            &["Pinecone", "OpenAI", "LangChain"],
            "important",
        ),
        domain(
            "Protocol and Tools",
            &["MCP Servers", "Custom Libraries", "CLI Tooling"],
            "core",
        ),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackSignal {
    pub name: String,
    pub evidence: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoScanResult {
    pub root: String,
    pub signals: Vec<StackSignal>,
    pub tags: Vec<String>,
    pub detected_dependencies: Vec<String>,
    pub probable_architecture: String,
}

const SIGNAL_CANDIDATES: &[(&str, &str, &[&str])] = &[
    ("pyproject.toml", "Python project", &["python", "backend"]),
    ("uv.lock", "uv lockfile", &["python", "uv"]),
    ("requirements.txt", "Python requirements", &["python"]),
    ("package.json", "Node package", &["node", "tooling"]),
    ("astro.config.mjs", "Astro config", &["astro", "frontend"]),
    ("astro.config.ts", "Astro config", &["astro", "frontend"]),
    (
        "tailwind.config.ts",
        "Tailwind config",
        &["tailwind", "frontend"],
    ),
    (
        "tailwind.config.js",
        "Tailwind config",
        &["tailwind", "frontend"],
    ),
    ("vite.config.ts", "Vite config", &["vite", "frontend"]),
    ("global.json", ".NET global config", &[".net", "csharp"]),
    ("nix.config.json", "Nix config", &["nix"]),
];

pub fn scan_repository(root_directory: &Path) -> Result<RepoScanResult> {
    let root = crate::paths::absolute_path(root_directory);
    let mut signals: Vec<StackSignal> = Vec::new();
    let mut tags: BTreeSet<String> = BTreeSet::new();
    let mut detected_dependencies: BTreeSet<String> = BTreeSet::new();
    let files = collect_files(&root, 3)?;

    for file_path in &files {
        let relative_path = relative_display(&root, file_path);
        let file_name = file_path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        for (candidate_file, signal_name, candidate_tags) in SIGNAL_CANDIDATES {
            if *candidate_file != file_name {
                continue;
            }
            signals.push(StackSignal {
                name: (*signal_name).to_string(),
                evidence: relative_path.clone(),
            });
            for tag in *candidate_tags {
                tags.insert((*tag).to_string());
            }
        }
        if file_name.ends_with(".sln") || file_name.ends_with(".csproj") {
            signals.push(StackSignal {
                name: if file_name.ends_with(".sln") {
                    ".NET solution".to_string()
                } else {
                    ".NET project".to_string()
                },
                evidence: relative_path.clone(),
            });
            tags.insert(".net".to_string());
            tags.insert("csharp".to_string());
        }
    }

    enrich_tags_from_content(
        &root,
        &files,
        &mut tags,
        &mut signals,
        &mut detected_dependencies,
    )?;
    let probable_architecture = infer_probable_architecture(&tags, &signals, &files);

    Ok(RepoScanResult {
        root: root_directory.to_string_lossy().to_string(),
        signals: dedupe_signals(signals),
        tags: tags.into_iter().collect(),
        detected_dependencies: detected_dependencies.into_iter().collect(),
        probable_architecture,
    })
}

fn relative_display(root: &Path, file_path: &Path) -> String {
    match file_path.strip_prefix(root) {
        Ok(relative) if !relative.as_os_str().is_empty() => relative.to_string_lossy().to_string(),
        _ => file_path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| file_path.to_string_lossy().to_string()),
    }
}

fn collect_files(root_directory: &Path, max_depth: usize) -> Result<Vec<PathBuf>> {
    let skip_directories: BTreeSet<&str> = [
        ".git",
        "node_modules",
        "dist",
        ".venv",
        "bin",
        "obj",
        ".next",
        ".astro",
    ]
    .into_iter()
    .collect();
    let mut results = Vec::new();
    walk_files(
        root_directory,
        0,
        max_depth,
        &skip_directories,
        &mut results,
    )?;
    Ok(results)
}

fn walk_files(
    current_directory: &Path,
    depth: usize,
    max_depth: usize,
    skip_directories: &BTreeSet<&str>,
    results: &mut Vec<PathBuf>,
) -> Result<()> {
    for entry in std::fs::read_dir(current_directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let full_path = current_directory.join(&name);
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if depth >= max_depth || skip_directories.contains(name.as_str()) {
                continue;
            }
            walk_files(&full_path, depth + 1, max_depth, skip_directories, results)?;
            continue;
        }
        if file_type.is_file() {
            results.push(full_path);
        }
    }
    Ok(())
}

fn enrich_tags_from_content(
    root_directory: &Path,
    files: &[PathBuf],
    tags: &mut BTreeSet<String>,
    signals: &mut Vec<StackSignal>,
    detected_dependencies: &mut BTreeSet<String>,
) -> Result<()> {
    for file_path in files {
        let file_name = file_path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        if file_name == "package.json" {
            let Some(raw) = safe_read_text(file_path) else {
                continue;
            };
            if raw.contains("\"react\"") {
                tags.insert("react".to_string());
                tags.insert("frontend".to_string());
                detected_dependencies.insert("react".to_string());
                signals.push(StackSignal {
                    name: "React dependency".to_string(),
                    evidence: relative_display(root_directory, file_path),
                });
            }
            if raw.contains("\"astro\"") {
                tags.insert("astro".to_string());
                tags.insert("frontend".to_string());
                detected_dependencies.insert("astro".to_string());
            }
            if raw.contains("tailwind") {
                tags.insert("tailwind".to_string());
                detected_dependencies.insert("tailwindcss".to_string());
            }
            if raw.contains("\"vite\"") {
                tags.insert("vite".to_string());
                detected_dependencies.insert("vite".to_string());
            }
        }
        if file_name == "pyproject.toml" || file_name == "requirements.txt" {
            let Some(raw) = safe_read_text(file_path) else {
                continue;
            };
            let lowered = raw.to_lowercase();
            if lowered.contains("fastapi") {
                tags.insert("fastapi".to_string());
                tags.insert("backend".to_string());
                detected_dependencies.insert("fastapi".to_string());
                signals.push(StackSignal {
                    name: "FastAPI dependency".to_string(),
                    evidence: relative_display(root_directory, file_path),
                });
            }
            for (needle, dependency) in [
                ("pydantic", "pydantic"),
                ("pytest", "pytest"),
                ("ruff", "ruff"),
                ("mypy", "mypy"),
                ("typer", "typer"),
                ("pinecone", "pinecone"),
                ("sqlparse", "sqlparse"),
                ("structlog", "structlog"),
            ] {
                if lowered.contains(needle) {
                    if needle == "pinecone" {
                        tags.insert("pinecone".to_string());
                    }
                    detected_dependencies.insert(dependency.to_string());
                }
            }
        }
        if file_name.ends_with(".csproj") {
            let Some(raw) = safe_read_text(file_path) else {
                continue;
            };
            if raw.contains("ModelContextProtocol") {
                tags.insert("mcp".to_string());
                tags.insert("tools".to_string());
                detected_dependencies.insert("ModelContextProtocol".to_string());
                signals.push(StackSignal {
                    name: "Model Context Protocol package".to_string(),
                    evidence: relative_display(root_directory, file_path),
                });
            }
            if raw.contains("SqlClient") {
                tags.insert("sqlserver".to_string());
                detected_dependencies.insert("Microsoft.Data.SqlClient".to_string());
            }
            if raw.contains("Dapper") {
                tags.insert("dapper".to_string());
                detected_dependencies.insert("Dapper".to_string());
            }
        }
    }
    if root_directory.join("tests").exists() {
        tags.insert("tests".to_string());
        signals.push(StackSignal {
            name: "Tests directory".to_string(),
            evidence: "tests".to_string(),
        });
    }
    Ok(())
}

fn infer_probable_architecture(
    tags: &BTreeSet<String>,
    signals: &[StackSignal],
    files: &[PathBuf],
) -> String {
    let lower_paths: Vec<String> = files
        .iter()
        .map(|file| file.to_string_lossy().to_lowercase())
        .collect();
    let has_domain = lower_paths
        .iter()
        .any(|file| file.contains("\\domain\\") || file.contains("/domain/"));
    let has_application = lower_paths
        .iter()
        .any(|file| file.contains("\\application\\") || file.contains("/application/"));
    let has_infrastructure = lower_paths
        .iter()
        .any(|file| file.contains("\\infrastructure\\") || file.contains("/infrastructure/"));
    let has_api_or_presentation = lower_paths.iter().any(|file| {
        file.contains("\\api\\")
            || file.contains("/api/")
            || file.contains("\\presentation\\")
            || file.contains("/presentation/")
    });
    if has_domain && has_application && has_infrastructure {
        return "clean-architecture".to_string();
    }
    if has_api_or_presentation && tags.contains("backend") {
        return "layered".to_string();
    }
    if tags.contains("mcp") || tags.contains("tooling") {
        return "simple-modular".to_string();
    }
    if signals.len() >= 6 && tags.contains("backend") {
        return "modular-monolith".to_string();
    }
    "simple-modular".to_string()
}

fn safe_read_text(file_path: &Path) -> Option<String> {
    std::fs::read_to_string(file_path).ok()
}

fn dedupe_signals(signals: Vec<StackSignal>) -> Vec<StackSignal> {
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for signal in signals {
        let key = format!("{}::{}", signal.name, signal.evidence);
        if seen.insert(key) {
            result.push(signal);
        }
    }
    result
}
