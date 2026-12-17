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
    ]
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
