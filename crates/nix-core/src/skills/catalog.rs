use crate::paths::Agent;
use crate::skills::contracts::{
    SkillCatalogEntry, SkillDependency, SkillInstallPaths, SkillSource,
};

fn git(repo: &str, git_ref: &str, path: &str, license_path: &str) -> SkillSource {
    SkillSource::Git {
        repo: repo.to_string(),
        git_ref: git_ref.to_string(),
        path: path.to_string(),
        license_path: license_path.to_string(),
        notice_path: None,
    }
}

fn bundled(path: &str) -> SkillSource {
    SkillSource::Bundled {
        path: path.to_string(),
    }
}

const ECC_REPO: &str = "https://github.com/affaan-m/ECC";
const ECC_REF: &str = "bf100d562a6643406a67a0ec3c63a6b68058112f";

fn ecc(path: &str) -> SkillSource {
    git(ECC_REPO, ECC_REF, path, "LICENSE")
}

fn optional(kind: &str, name_or_path: &str, description: &str) -> SkillDependency {
    match kind {
        "command" => SkillDependency::Command {
            name: name_or_path.to_string(),
            description: description.to_string(),
            required: false,
        },
        "file" => SkillDependency::File {
            path: name_or_path.to_string(),
            description: description.to_string(),
            required: false,
        },
        "runtime" => SkillDependency::Runtime {
            name: name_or_path.to_string(),
            description: description.to_string(),
            required: false,
        },
        _ => SkillDependency::Network {
            name: name_or_path.to_string(),
            description: description.to_string(),
            required: false,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn entry(
    id: &str,
    name: &str,
    description: &str,
    source: SkillSource,
    license: &str,
    version: &str,
    dependencies: Vec<SkillDependency>,
    stack_tags: &[&str],
) -> SkillCatalogEntry {
    SkillCatalogEntry {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        source,
        license: license.to_string(),
        version: version.to_string(),
        dependencies,
        compatible_agents: vec![Agent::OpenCode, Agent::Codex],
        install_paths: SkillInstallPaths::for_id(id),
        update_policy: "pinned".to_string(),
        stack_tags: stack_tags.iter().map(|tag| tag.to_string()).collect(),
    }
}

/// Requested skills with truthful upstream or bundled-package provenance.
/// Git refs are pinned commit SHAs; advance them only through a reviewed
/// catalog change. Dependencies describe runtime tools, never install gates.
pub fn skill_catalog() -> Vec<SkillCatalogEntry> {
    vec![
        entry(
            "brag",
            "Brag",
            "Turn the current project into a short, polished, shareable launch video using Hyperframes.",
            git(
                "https://github.com/latent-spaces/brag",
                "069432cac935ed1895859df201c31436c07fb74e",
                "skills/brag",
                "LICENSE",
            ),
            "MIT",
            "0.4.0",
            vec![
                optional("runtime", "node", "Node.js 22 or newer"),
                optional("command", "ffmpeg", "FFmpeg on PATH for video rendering"),
                optional("command", "npx", "npx for the Hyperframes CLI"),
                optional("command", "uv", "uv for custom music cue analysis"),
            ],
            &["frontend", "marketing", "video"],
        ),
        entry(
            "grafana-k6",
            "Grafana k6",
            "Generate, validate, and review k6 load, stress, spike, soak, and browser test scripts.",
            git(
                "https://github.com/grafana/skills",
                "cc33318b60a7fbc2c69a25122164baf00e805f79",
                "skills/grafana-k6/k6",
                "LICENSE",
            ),
            "Apache-2.0",
            "main@cc33318",
            vec![optional(
                "command",
                "k6",
                "k6 v2.0 or newer on PATH",
            )],
            &["testing", "performance", "backend"],
        ),
        entry(
            "security-audit",
            "Cloudflare Security Audit",
            "Run a coverage-led security audit with isolated hunters, adversarial validation, and verified findings.",
            git(
                "https://github.com/cloudflare/security-audit-skill",
                "c1c8a8c1471069fb0e188eeaff69b8e8db6564a8",
                "skills/security-audit",
                "LICENSE",
            ),
            "MIT",
            "main@c1c8a8c",
            vec![optional(
                "runtime",
                "node",
                "Node.js for the findings and coverage validators",
            )],
            &["security", "review", "backend", "mcp"],
        ),
        entry(
            "emil-design-eng",
            "Emil Kowalski Design Engineering",
            "Apply Emil Kowalski's design engineering rules for UI polish, animation decisions, and component feel.",
            git(
                "https://github.com/emilkowalski/skills",
                "2d228630ba1446365f614a108cb8252f1feda202",
                "skills/emil-design-eng",
                "LICENSE",
            ),
            "MIT",
            "main@2d22863",
            vec![],
            &["frontend", "design", "react", "astro"],
        ),
        entry(
            "design-taste-frontend",
            "Taste",
            "Give coding agents art direction, reference imagery, and a browser check to avoid generic AI frontend design.",
            git(
                "https://github.com/Leonxlnx/taste-skill",
                "6010f91a9935f1c167dfc500fb1a475681892e6b",
                "skills/taste-skill",
                "LICENSE",
            ),
            "MIT",
            "2.0.0-experimental",
            vec![
                optional("runtime", "node", "Node.js 22 or newer"),
                optional(
                    "runtime",
                    "chrome",
                    "Chrome, Edge, or Chromium for the browser check",
                ),
                optional(
                    "network",
                    "image-search",
                    "Network access to find reference images",
                ),
            ],
            &["frontend", "design", "react", "astro"],
        ),
        entry(
            "rea",
            "Reverse Engineer Anything",
            "Investigate shipped applications, binaries, and runtime behavior with evidence-backed reverse-engineering workflows.",
            git(
                "https://github.com/morluto/rea",
                "160d821ac9a0310afcb8d1fc427862dd6508add5",
                ".agents/skills/reverse-engineer-anything",
                "LICENSE",
            ),
            "MIT",
            "6.8.0",
            vec![
                optional(
                    "runtime",
                    "node",
                    "Node.js 22.23.4+, 24.22.1+, or 26.12.1+",
                ),
                optional(
                    "command",
                    "npm",
                    "npm to install or run the REA MCP package",
                ),
            ],
            &["reverse-engineering", "security", "binary-analysis", "mcp"],
        ),
        entry(
            "accessibility",
            "Accessibility",
            "Audit and improve web accessibility following WCAG 2.2 guidelines.",
            git(
                "https://github.com/addyosmani/web-quality-skills",
                "afa8da942115f2961fdbfa80807ea0b232ff6c00",
                "skills/accessibility",
                "LICENSE",
            ),
            "MIT",
            "2.0",
            vec![
                optional(
                    "command",
                    "lighthouse",
                    "Lighthouse CLI for automated audits",
                ),
                optional(
                    "command",
                    "npx",
                    "npx for Lighthouse or axe",
                ),
            ],
            &["frontend", "accessibility", "review"],
        ),
        entry(
            "agent-browser",
            "Agent Browser",
            "Browse, read and operate web pages with accessibility snapshots and refs through the pinned agent-browser CLI or core MCP tools.",
            bundled("skills/agent-browser"),
            "MIT",
            "1.0.0",
            vec![
                optional(
                    "runtime",
                    "node",
                    "Node.js 22 or newer for the pinned agent-browser package",
                ),
                optional("command", "npx", "npx to download and run agent-browser@0.45.1"),
                optional(
                    "network",
                    "chrome",
                    "Chrome for Testing or a system Chrome for open/snapshot/click (read works without a browser)",
                ),
            ],
            &["frontend", "browser", "automation", "mcp", "testing"],
        ),
        entry(
            "phoenix",
            "Phoenix Host",
            "Operate inside Phoenix: use phoenix-tasks and phoenix-debug MCPs, respect host ownership, route UI panels and understand the current Phoenix surface and limits.",
            bundled("skills/phoenix"),
            "MIT",
            "1.0.0",
            vec![],
            &["phoenix", "host", "workflow", "orchestration", "debug", "tasks"],
        ),
        entry(
            "python-fastapi",
            "Python and FastAPI",
            "Build async FastAPI APIs with explicit Pydantic validation, uv, and pytest conventions.",
            bundled("skills/python-fastapi"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["backend", "python", "fastapi", "testing"],
        ),
        entry(
            "araxys-integration",
            "Araxys Integration",
            "Integrate the installed Araxys security library into consuming FastAPI applications without modifying Araxys.",
            bundled("skills/araxys-integration"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["backend", "python", "fastapi", "security"],
        ),
        entry(
            "craft-assets",
            "Craft Assets",
            "Turn a coded recipe into exported web assets: Hyperframes motion bundles and PhotoCraft image edits.",
            bundled("skills/craft-assets"),
            "Apache-2.0",
            "1.0.0",
            vec![
                optional("command", "npx", "npx for the Hyperframes CLI"),
                optional(
                    "command",
                    "ffmpeg",
                    "FFmpeg and FFprobe on PATH for video renders and measurement",
                ),
                optional(
                    "command",
                    "photocraft-cli",
                    "PhotoCraft headless CLI for image recipes",
                ),
            ],
            &["frontend", "assets", "motion", "image"],
        ),
        entry(
            "rust-stack",
            "Rust Stack",
            "Pick the Rust framework from the installed crates: Axum, Actix, Rocket, SQLx, Diesel, SeaORM, Tauri, Leptos.",
            bundled("skills/rust-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "rust", "frameworks", "testing"],
        ),
        entry(
            "go-stack",
            "Go Stack",
            "Pick the Go framework from the module and lockfile: net/http, chi, gin, echo, fiber, gRPC, sqlc, GORM.",
            bundled("skills/go-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "go", "frameworks", "testing"],
        ),
        entry(
            "csharp-stack",
            "C# Stack",
            "Pick the .NET approach from the project file: minimal APIs, MVC, EF Core, Dapper, Blazor, MAUI.",
            bundled("skills/csharp-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "csharp", "dotnet", "frameworks", "testing"],
        ),
        entry(
            "cpp-stack",
            "C++ Stack",
            "Pick the C++ toolchain from the build files: CMake, vcpkg or Conan, GoogleTest, Asio, Qt, Boost.",
            bundled("skills/cpp-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "cpp", "cmake", "testing"],
        ),
        entry(
            "python-stack",
            "Python Stack",
            "Pick the Python framework from the lockfile: FastAPI, Django, Flask, Litestar, SQLAlchemy, Celery.",
            bundled("skills/python-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "python", "frameworks", "testing"],
        ),
        entry(
            "css-stack",
            "CSS Stack",
            "Pick the styling strategy from the build pipeline: Tailwind, Bootstrap, Bulma, Sass, CSS Modules, tokens.",
            bundled("skills/css-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "css", "design-system", "accessibility"],
        ),
        entry(
            "javascript-stack",
            "JavaScript Stack",
            "Pick the JavaScript stack from package.json: React, Vue, Svelte, Angular, Fastify, Express, Vite.",
            bundled("skills/javascript-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "javascript", "frameworks", "testing"],
        ),
        entry(
            "typescript-stack",
            "TypeScript Stack",
            "Pick the TypeScript stack from tsconfig and the lockfile: Next.js, NestJS, tRPC, Zod, Prisma, Drizzle.",
            bundled("skills/typescript-stack"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["language", "typescript", "frameworks", "testing"],
        ),
        entry(
            "startup-tank",
            "Startup Tank",
            "Run an isolated investor panel on a startup idea and synthesize a verdict with the disagreements and evidence gaps named.",
            bundled("skills/startup-tank"),
            "Apache-2.0",
            "1.0.0",
            vec![],
            &["product", "startup", "evaluation", "decision"],
        ),
        entry(
            "blind-judge",
            "Blind Judge",
            "Evaluate an idea with isolated pro/con groups and five neutral evaluators, with deterministic synthesis and audit hashes.",
            bundled("skills/blind-judge"),
            "MIT",
            "1.0.0",
            vec![],
            &["judgment", "idea", "decision", "evaluation"],
        ),
        entry(
            "rdd",
            "Receipt-Driven Development",
            "Run a deterministic review transaction: frozen candidate, risk assessment, scoped lenses, one bounded correction, validation and exact acknowledgement.",
            bundled("skills/rdd"),
            "MIT",
            "1.0.0",
            vec![],
            &["workflow", "review", "rdd", "discipline"],
        ),
        entry(
            "judgment-day",
            "Judgment Day",
            "Run blind dual adversarial review with two judges, scoped fixes and at most two re-judgment rounds.",
            bundled("skills/judgment-day"),
            "MIT",
            "1.0.0",
            vec![],
            &["workflow", "review", "adversarial", "judgment-day"],
        ),
        entry(
            "work-unit-commits",
            "Work-Unit Commits",
            "Plan commits as reviewable work units with behavior, tests and docs together.",
            bundled("skills/work-unit-commits"),
            "MIT",
            "1.0.0",
            vec![],
            &["workflow", "git", "commits", "delivery"],
        ),
        entry(
            "branch-pr",
            "Branch and Pull Request",
            "Prepare a branch or pull request following destination repository policy without force-pushing protected branches.",
            bundled("skills/branch-pr"),
            "MIT",
            "1.0.0",
            vec![],
            &["workflow", "git", "pull-request", "delivery"],
        ),
        entry(
            "chained-pr",
            "Chained Pull Requests",
            "Split oversized changes into stacked or feature-branch chained PR slices with explicit dependencies.",
            bundled("skills/chained-pr"),
            "MIT",
            "1.0.0",
            vec![],
            &["workflow", "git", "pull-request", "review-size"],
        ),
        entry(
            "comment-writer",
            "Comment Writer",
            "Write warm, direct, concise PR comments, issue replies and review feedback.",
            bundled("skills/comment-writer"),
            "MIT",
            "1.0.0",
            vec![],
            &["workflow", "communication", "review", "comments"],
        ),
        entry(
            "cognitive-doc-design",
            "Cognitive Doc Design",
            "Design guides, READMEs, RFCs and onboarding docs that reduce cognitive load.",
            bundled("skills/cognitive-doc-design"),
            "MIT",
            "1.0.0",
            vec![],
            &["workflow", "docs", "review", "onboarding"],
        ),
        entry(
            "rust-patterns",
            "ECC Rust Patterns",
            "Idiomatic Rust patterns: ownership, error handling, traits, concurrency and crate organization.",
            ecc("skills/rust-patterns"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "language", "rust", "patterns"],
        ),
        entry(
            "rust-testing",
            "ECC Rust Testing",
            "Rust testing patterns for unit, integration and async behavior with focused assertions.",
            ecc("skills/rust-testing"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "language", "rust", "testing"],
        ),
        entry(
            "typescript-patterns",
            "ECC TypeScript Patterns",
            "TypeScript strictness, type-level design and maintainable application patterns.",
            ecc("skills/typescript-patterns"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "language", "typescript", "patterns"],
        ),
        entry(
            "react-patterns",
            "ECC React Patterns",
            "React component composition, state boundaries and hook patterns.",
            ecc("skills/react-patterns"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "frontend", "react", "patterns"],
        ),
        entry(
            "react-testing",
            "ECC React Testing",
            "Behavior-first React testing with user-visible queries and deterministic async handling.",
            ecc("skills/react-testing"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "frontend", "react", "testing"],
        ),
        entry(
            "frontend-patterns",
            "ECC Frontend Patterns",
            "Frontend architecture, rendering, state and web performance patterns.",
            ecc("skills/frontend-patterns"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "frontend", "web", "patterns"],
        ),
        entry(
            "fastapi-patterns",
            "ECC FastAPI Patterns",
            "FastAPI project layout, dependency injection, async endpoints and validation patterns.",
            ecc("skills/fastapi-patterns"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "backend", "python", "fastapi"],
        ),
        entry(
            "python-testing",
            "ECC Python Testing",
            "Python unit and integration testing patterns with pytest and deterministic fixtures.",
            ecc("skills/python-testing"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "language", "python", "testing"],
        ),
        entry(
            "security-review",
            "ECC Security Review",
            "Security review checklist for authentication, input handling, secrets, APIs and sensitive data.",
            ecc("skills/security-review"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "security", "review", "patterns"],
        ),
        entry(
            "verification-loop",
            "ECC Verification Loop",
            "Verification discipline: build, lint, typecheck, tests and review evidence before claiming completion.",
            ecc("skills/verification-loop"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "workflow", "verification", "testing"],
        ),
        entry(
            "e2e-testing",
            "ECC E2E Testing",
            "End-to-end testing patterns for user-visible behavior and stable browser automation.",
            ecc("skills/e2e-testing"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "testing", "e2e", "browser"],
        ),
        entry(
            "api-design",
            "ECC API Design",
            "API design patterns: contracts, validation, status codes, versioning and pagination.",
            ecc("skills/api-design"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "backend", "api", "patterns"],
        ),
        entry(
            "database-migrations",
            "ECC Database Migrations",
            "Safe database migration planning, rollback and verification patterns.",
            ecc("skills/database-migrations"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "database", "migrations", "sql"],
        ),
        entry(
            "postgres-patterns",
            "ECC Postgres Patterns",
            "PostgreSQL schema, query, indexing and transaction patterns.",
            ecc("skills/postgres-patterns"),
            "MIT",
            "2.2.3",
            vec![],
            &["stack", "database", "postgres", "sql"],
        ),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillProfile {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub skill_ids: &'static [&'static str],
}

/// Curated profiles select catalog sets; installation still previews and owns
/// every skill independently. Broad ECC coverage stays opt-in.
pub fn skill_profiles() -> &'static [SkillProfile] {
    &[
        SkillProfile {
            id: "stack",
            name: "Recommended stack",
            description: "Curated skills aligned with Rust/Tauri, TypeScript/React/Vite/Tailwind, Python/FastAPI, security, verification and databases.",
            skill_ids: &[
                "rust-stack",
                "rust-patterns",
                "rust-testing",
                "typescript-stack",
                "typescript-patterns",
                "javascript-stack",
                "css-stack",
                "react-patterns",
                "react-testing",
                "frontend-patterns",
                "python-stack",
                "python-fastapi",
                "fastapi-patterns",
                "python-testing",
                "api-design",
                "database-migrations",
                "postgres-patterns",
                "security-review",
                "verification-loop",
                "e2e-testing",
                "araxys-integration",
            ],
        },
        SkillProfile {
            id: "workflow",
            name: "Delivery workflow",
            description: "ODD/RDD/Judgment Day and reviewable delivery skills curated from Gentle-AI contracts.",
            skill_ids: &[
                "rdd",
                "judgment-day",
                "work-unit-commits",
                "branch-pr",
                "chained-pr",
                "comment-writer",
                "cognitive-doc-design",
                "blind-judge",
            ],
        },
        SkillProfile {
            id: "phoenix",
            name: "Phoenix host",
            description: "Phoenix host capability skill for sessions in the desktop IDE.",
            skill_ids: &["phoenix"],
        },
    ]
}

pub fn find_skill_profile(id: &str) -> Option<&'static SkillProfile> {
    skill_profiles().iter().find(|profile| profile.id == id)
}

pub fn find_skill_entry(id: &str) -> Option<SkillCatalogEntry> {
    skill_catalog().into_iter().find(|entry| entry.id == id)
}

pub fn find_skill_entry_in<'a>(
    catalog: &'a [SkillCatalogEntry],
    id: &str,
) -> Option<&'a SkillCatalogEntry> {
    catalog.iter().find(|entry| entry.id == id)
}
