use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::load_nix_config;
use crate::error::Result;
use crate::paths::{is_missing_error, Environment};
use crate::stack::RepoScanResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewerCategory {
    Technology,
    Architecture,
    Pattern,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewerSignal {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewerCheck {
    pub id: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewerSpec {
    pub id: String,
    pub name: String,
    pub category: ReviewerCategory,
    pub applies_to: Vec<String>,
    pub goal: String,
    pub signals: Vec<ReviewerSignal>,
    pub checks: Vec<ReviewerCheck>,
}

fn signal(name: &str, description: &str) -> ReviewerSignal {
    ReviewerSignal {
        name: name.to_string(),
        description: description.to_string(),
    }
}

fn check(id: &str, title: &str, description: &str) -> ReviewerCheck {
    ReviewerCheck {
        id: id.to_string(),
        title: title.to_string(),
        description: description.to_string(),
    }
}

pub fn builtin_reviewers() -> Vec<ReviewerSpec> {
    vec![
        ReviewerSpec {
            id: "architecture-selector".to_string(),
            name: "Architecture Selector Reviewer".to_string(),
            category: ReviewerCategory::Architecture,
            applies_to: vec![
                "general".to_string(),
                "startup".to_string(),
                "enterprise".to_string(),
                "internal-tools".to_string(),
            ],
            goal: "Check whether the chosen architecture fits the real project context.".to_string(),
            signals: vec![
                signal(
                    "Context fit",
                    "The architecture should match scale, constraints, and delivery pressure.",
                ),
                signal(
                    "Complexity pressure",
                    "Avoid architecture that adds layers without solving a real problem.",
                ),
            ],
            checks: vec![
                check(
                    "fit-problem-shape",
                    "Fit the problem shape",
                    "Verify the architecture is appropriate for the domain, team size, and system complexity.",
                ),
                check(
                    "reject-ceremony",
                    "Reject empty ceremony",
                    "Flag unnecessary layers, abstractions, or patterns that do not improve maintainability.",
                ),
            ],
        },
        ReviewerSpec {
            id: "clean-architecture".to_string(),
            name: "Clean Architecture Reviewer".to_string(),
            category: ReviewerCategory::Architecture,
            applies_to: vec![".net".to_string(), "python".to_string(), "backend".to_string()],
            goal: "Validate dependency direction, boundaries, and use-case discipline.".to_string(),
            signals: vec![
                signal(
                    "Boundary clarity",
                    "Core rules should remain independent from infrastructure details.",
                ),
                signal(
                    "Dependency direction",
                    "Dependencies should point inward toward application and domain rules.",
                ),
            ],
            checks: vec![
                check(
                    "boundary-consistency",
                    "Boundary consistency",
                    "Check whether domain, application, and infrastructure boundaries are explicit and respected.",
                ),
                check(
                    "inward-dependencies",
                    "Inward dependencies",
                    "Verify domain and use-case code do not depend on frameworks, transport, or storage details.",
                ),
            ],
        },
        ReviewerSpec {
            id: "fastapi-backend".to_string(),
            name: "FastAPI Backend Reviewer".to_string(),
            category: ReviewerCategory::Technology,
            applies_to: vec!["python".to_string(), "fastapi".to_string()],
            goal: "Validate API design, module shape, validation boundaries, and operational conventions."
                .to_string(),
            signals: vec![
                signal(
                    "Explicit contracts",
                    "Request/response models and settings should be explicit and typed.",
                ),
                signal(
                    "Operational clarity",
                    "Security, validation, and observability should not be accidental.",
                ),
            ],
            checks: vec![
                check(
                    "api-contracts",
                    "API contracts",
                    "Ensure routes, schemas, dependencies, and validation boundaries are coherent.",
                ),
                check(
                    "module-shape",
                    "Module shape",
                    "Check whether backend modules are organized around clear domain or feature boundaries.",
                ),
            ],
        },
        ReviewerSpec {
            id: "sql-dapper-sp".to_string(),
            name: "SQL Server / Dapper / Stored Procedure Reviewer".to_string(),
            category: ReviewerCategory::Pattern,
            applies_to: vec!["csharp".to_string(), "sqlserver".to_string(), "dapper".to_string()],
            goal: "Validate mapping discipline, query safety, and stored procedure usage.".to_string(),
            signals: vec![
                signal(
                    "Safe data access",
                    "Data access should avoid unsafe SQL composition and unclear mapping rules.",
                ),
                signal(
                    "Stored procedure discipline",
                    "Procedure usage should remain explicit, maintainable, and testable.",
                ),
            ],
            checks: vec![
                check(
                    "parameter-safety",
                    "Parameter safety",
                    "Verify SQL parameters and stored procedure calls are explicit and safe.",
                ),
                check(
                    "mapping-clarity",
                    "Mapping clarity",
                    "Check that Dapper mapping stays intentional and does not hide data shape problems.",
                ),
            ],
        },
        ReviewerSpec {
            id: "mcp-safety".to_string(),
            name: "MCP Safety Reviewer".to_string(),
            category: ReviewerCategory::Technology,
            applies_to: vec!["mcp".to_string(), "ai-agents".to_string(), "tools".to_string()],
            goal: "Validate tool exposure, safety boundaries, and protocol discipline.".to_string(),
            signals: vec![
                signal(
                    "Tool boundaries",
                    "Capabilities should be deliberately exposed and constrained.",
                ),
                signal(
                    "Execution safety",
                    "Read/write rules and validation should be explicit.",
                ),
            ],
            checks: vec![
                check(
                    "tool-scope",
                    "Tool scope",
                    "Ensure each tool has a narrow, justified responsibility.",
                ),
                check(
                    "safety-guards",
                    "Safety guards",
                    "Verify read/write constraints, validation, and risk controls exist where needed.",
                ),
            ],
        },
    ]
}

#[derive(Debug, Clone)]
pub struct LoadedReviewers {
    pub reviewers: Vec<ReviewerSpec>,
    pub sources: Vec<String>,
}

pub fn load_reviewers(env: &Environment, base_directory: &Path) -> Result<LoadedReviewers> {
    let loaded_config = load_nix_config(base_directory, env)?;
    let configured_paths: Vec<PathBuf> = loaded_config
        .config
        .reviewer_sources
        .iter()
        .filter(|source| source.as_str() != "builtin")
        .map(|source| {
            let path = Path::new(source);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                base_directory.join(path)
            }
        })
        .collect();
    let mut candidate_paths = vec![
        base_directory.join("reviewers.json"),
        base_directory.join(".nix").join("reviewers.json"),
    ];
    candidate_paths.extend(configured_paths);

    let mut reviewers = builtin_reviewers();
    let mut sources = vec!["builtin".to_string()];
    for file_path in candidate_paths {
        match std::fs::metadata(&file_path) {
            Ok(_) => {}
            Err(error) if is_missing_error(&error) => continue,
            Err(_) => continue,
        }
        let raw = std::fs::read_to_string(&file_path)?;
        let parsed: Vec<ReviewerSpec> = serde_json::from_str(&raw)?;
        reviewers.extend(parsed);
        sources.push(file_path.to_string_lossy().to_string());
    }
    Ok(LoadedReviewers { reviewers, sources })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewSeverity {
    Critical,
    Warning,
    Suggestion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewVerdict {
    Pass,
    PassWithWarnings,
    Fail,
}

impl ReviewVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            ReviewVerdict::Pass => "pass",
            ReviewVerdict::PassWithWarnings => "pass-with-warnings",
            ReviewVerdict::Fail => "fail",
        }
    }
}

impl ReviewSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            ReviewSeverity::Critical => "critical",
            ReviewSeverity::Warning => "warning",
            ReviewSeverity::Suggestion => "suggestion",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ReviewFinding {
    pub severity: ReviewSeverity,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ReviewReport {
    pub reviewer: ReviewerSpec,
    pub verdict: ReviewVerdict,
    pub findings: Vec<ReviewFinding>,
}

pub fn run_reviewers(reviewers: &[ReviewerSpec], scan: &RepoScanResult) -> Vec<ReviewReport> {
    reviewers
        .iter()
        .filter(|reviewer| is_reviewer_applicable(reviewer, &scan.tags))
        .map(|reviewer| {
            let findings = findings_for_reviewer(reviewer, scan);
            let verdict = infer_verdict(&findings);
            ReviewReport {
                reviewer: reviewer.clone(),
                verdict,
                findings,
            }
        })
        .collect()
}

fn is_reviewer_applicable(reviewer: &ReviewerSpec, tags: &[String]) -> bool {
    if reviewer.id == "architecture-selector" {
        return true;
    }
    reviewer
        .applies_to
        .iter()
        .any(|tag| tags.iter().any(|current| current == tag))
}

fn finding(severity: ReviewSeverity, message: &str) -> ReviewFinding {
    ReviewFinding {
        severity,
        message: message.to_string(),
    }
}

fn findings_for_reviewer(reviewer: &ReviewerSpec, scan: &RepoScanResult) -> Vec<ReviewFinding> {
    match reviewer.id.as_str() {
        "architecture-selector" => architecture_selector_findings(scan),
        "clean-architecture" => clean_architecture_findings(scan),
        "fastapi-backend" => fastapi_findings(scan),
        "sql-dapper-sp" => sql_dapper_findings(),
        "mcp-safety" => mcp_safety_findings(),
        _ => vec![finding(
            ReviewSeverity::Suggestion,
            "No executable review rule exists yet for this reviewer.",
        )],
    }
}

fn has_tag(scan: &RepoScanResult, tag: &str) -> bool {
    scan.tags.iter().any(|current| current == tag)
}

fn architecture_selector_findings(scan: &RepoScanResult) -> Vec<ReviewFinding> {
    let mut findings = Vec::new();
    if !has_tag(scan, "nix") {
        findings.push(finding(
            ReviewSeverity::Suggestion,
            "Add a nix.config.json file so Nix can tune reviewer and architecture behavior per repository.",
        ));
    }
    if has_tag(scan, "python") && has_tag(scan, ".net") {
        findings.push(finding(
            ReviewSeverity::Warning,
            "This repository spans multiple backend ecosystems. Be explicit about architectural boundaries so the project does not drift into accidental complexity.",
        ));
    }
    if findings.is_empty() {
        findings.push(finding(
            ReviewSeverity::Suggestion,
            "Architecture signals look coherent so far. Keep the simplest structure that matches the real problem.",
        ));
    }
    findings
}

fn clean_architecture_findings(scan: &RepoScanResult) -> Vec<ReviewFinding> {
    let mut findings = Vec::new();
    if !has_tag(scan, "backend") {
        findings.push(finding(
            ReviewSeverity::Suggestion,
            "Clean Architecture is usually unnecessary unless this repository has meaningful backend or enterprise domain pressure.",
        ));
    }
    if has_tag(scan, "backend") && !has_tag(scan, "tests") {
        findings.push(finding(
            ReviewSeverity::Warning,
            "If you choose Clean Architecture, add clear tests around use cases and boundaries. Heavy structure without verification is expensive theater.",
        ));
    }
    if findings.is_empty() {
        findings.push(finding(
            ReviewSeverity::Suggestion,
            "Only keep Clean Architecture if the domain truly benefits from stronger boundary discipline.",
        ));
    }
    findings
}

fn fastapi_findings(scan: &RepoScanResult) -> Vec<ReviewFinding> {
    let mut findings = Vec::new();
    if !has_tag(scan, "tests") {
        findings.push(finding(
            ReviewSeverity::Warning,
            "FastAPI projects should expose route and dependency behavior through tests. No root tests directory was detected.",
        ));
    }
    findings.push(finding(
        ReviewSeverity::Suggestion,
        "Keep request/response contracts, settings, and security dependencies explicit. Avoid letting route files become business-logic dumping grounds.",
    ));
    findings
}

fn sql_dapper_findings() -> Vec<ReviewFinding> {
    vec![finding(
        ReviewSeverity::Suggestion,
        "Validate parameterized access, stored procedure naming discipline, and mapping clarity so Dapper does not hide data shape problems.",
    )]
}

fn mcp_safety_findings() -> Vec<ReviewFinding> {
    vec![finding(
        ReviewSeverity::Suggestion,
        "Keep MCP tools narrow, validated, and explicit about read/write boundaries. Tool sprawl is a fast path to unsafe agent behavior.",
    )]
}

fn infer_verdict(findings: &[ReviewFinding]) -> ReviewVerdict {
    if findings
        .iter()
        .any(|finding| finding.severity == ReviewSeverity::Critical)
    {
        ReviewVerdict::Fail
    } else if findings
        .iter()
        .any(|finding| finding.severity == ReviewSeverity::Warning)
    {
        ReviewVerdict::PassWithWarnings
    } else {
        ReviewVerdict::Pass
    }
}
