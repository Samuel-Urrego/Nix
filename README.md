<p align="center">
  <img src="./docs/assets/logo.png" alt="Nix logo" width="420" />
</p>

<h1 align="center">Nix</h1>

<p align="center">
  <strong>Built in the shadow. Designed to illuminate.</strong>
</p>

<p align="center">
  An open-source AI stack for disciplined software delivery.
</p>

<p align="center">
  <em>Repository setup in progress — public URL coming soon.</em>
</p>

---

## Why Nix

Most AI coding setups optimize for speed first and thinking second.

Nix goes the other way.

Nix is being built as an opinionated AI stack for engineers who want structure, verification, and long-term ownership — not prompt chaos, disposable automation, or black-box habits.

It keeps the strongest ideas from proven workflows and rebuilds them under a system that is modular, explicit, and fully extensible.

## Vision

Nix exists to make AI-assisted development feel less like improvisation and more like engineering.

The goal is to provide a stack where:

- planning is intentional,
- implementation is disciplined,
- verification is mandatory,
- memory survives across sessions,
- and specialization grows through reusable skills and agents.

## Core foundations

Nix starts from five non-negotiable foundations:

- **SDD** — Spec-Driven Development for intentional change design
- **Strict TDD** — tests are part of delivery, not decoration
- **Reviewers** — quality gates for implementation and delivery
- **Judgment Day** — adversarial review for high-confidence validation
- **Engram** — persistent memory for continuity across sessions

These are not side features. They are the spine of the stack.

## What Nix is building

Nix is a Rust workspace: `nix-core` owns the stack logic and `nix-ai` ships the single native CLI/TUI binary. No Node.js or npm runtime is required to run the CLI.

```text
agents/              # Agent, architecture, reviewer, and skill guidance
docs/                # Roadmap, ADRs, installation, release, and compatibility docs
skills/              # Bundled project skills and templates embedded into the binary
crates/
├── nix-core/        # Architecture, config, contracts, reviewers, stack heuristics, security, MCP, skills, agents, workflows
└── nix-ai/          # CLI commands, renderers, TUI, and interactive keyboard driver
```

## Design principles

| Principle | Meaning |
|----------|---------|
| Ownership over dependence | Nix owns the contracts, boundaries, and workflow semantics |
| Adapters over coupling | External systems stay behind explicit interfaces |
| Skills before agents | Repeated workflows become skills before they become specialists |
| Verification over vibes | Delivery must be reviewable, testable, and explainable |
| Evolution by design | The stack should grow without collapsing into prompt spaghetti |

## Current status

Nix `0.3.0` is a Rust CLI and user-scope AI stack that knows when it runs inside Phoenix. It provides a configuration TUI, global installation and lifecycle management for the Apache-2.0 Nix Core Codex skill, opt-in global destructive-operation safeguards plus a sensitive-path deny policy and static `security:scan` diagnostics, deterministic RDD review transactions (`review:*`) and Judgment Day blind dual review (`judgment:*`), independently configurable SDD and TDD workflows with resumable project-keyed records under the Nix home, a workflow command catalog (`/new-feat`, `/refactor`, `/new-idea`, `/new-project`, `/araxys`, `/security-audit`, `/new-startup`) with global OpenCode commands and Codex user skills, 28 globally managed agents (orchestrator, skill runner, domain and product-visualization specialists, stack advisor, explore/worker/verify/review/refuter/validator/judgment roles), 51 catalog skills (21 pinned external skills including the curated ECC stack subset plus 30 bundled Nix skills embedded into the binary), curated `stack`/`workflow`/`phoenix` skill profiles, 6 optional global MCP integrations (Playwright, Agent Browser, CodeGraph, Engram, REA, and Context7), an isolated blind-judge idea-evaluation engine, Phoenix detection (`phoenix:status` and `doctor`) plus reserved ownership of `phoenix-*` MCPs, configuration initialization, a doctor report, reviewer listing and heuristic reviewer reports, architecture recommendations, and a checksum-verified release manifest with an end-to-end lifecycle test suite. The public `stack:scan` command has been removed; repository-scanning heuristics remain an internal dependency of the reviewer command and are not a supported standalone feature.

The original TypeScript/npm prototype was ported with feature parity and retired; the Rust workspace is the only supported implementation.

Nix owns its state under a single global home: `NIX_AI_HOME` when set, otherwise `%APPDATA%\\Nix AI Stack` on Windows or `$XDG_CONFIG_HOME/nix-ai` (falling back to `~/.config/nix-ai`) elsewhere. Stack state, configuration, managed records, backups, project workflow/review/Judgment Day records, and idea records live there. Agent surfaces are also global: OpenCode uses `~/.config/opencode`, and Codex uses `$CODEX_HOME` or `~/.codex`, with user skills at `~/.agents/skills`. Nix preserves existing configuration and refuses to overwrite unmanaged targets. Codex custom slash prompts are deprecated upstream and are not used; Codex receives workflow skills instead. Additional agent adapters beyond OpenCode/Codex are not implemented yet; deterministic RDD/Judgment Day review contracts are implemented in Rust, while heuristic `reviewers:run` stays explicitly heuristic. Phoenix is detected read-only through `phoenix:status`/`doctor`; `phoenix-*` MCPs and project workspace files remain Phoenix-owned. Security hooks are global, opt-in advisory safeguards for Windows shells; sensitive-path policy and static `security:scan` diagnostics are additional guardrails, not a sandbox. External skills are installed from pinned upstream commits and are not vendored in this repository; curated profiles select reviewed sets. The blind-judge engine enforces context isolation but is not a process sandbox; it is available through `/new-idea` and `workflow:command`. Release checksums detect corruption and drift but are not a signature; digital signing is not implemented. See [the installation guide](docs/installation.md), [the release and compatibility guide](docs/release.md), [the support matrix](docs/support-matrix.md), [the component catalog](agents/component-catalog.md), [Phoenix host integration](agents/phoenix-host.md), [RDD/Judgment Day contracts](agents/review-transactions.md), [the security hook model](agents/security-hooks.md), [the workflow model](agents/workflows.md), [the workflow command catalog](agents/command-catalog.md), [the skill catalog](agents/skill-catalog.md), and [the blind-judge protocol](agents/blind-judge.md) for supported behavior and limits.

## Getting started

```powershell
cargo build --release --locked
# Put target\release\nix-ai.exe on PATH, then:
nix-ai
```

Prebuilt release binaries are distributed through GitHub Releases with a SHA-256 manifest; see [the installation guide](docs/installation.md) for both install paths. `nix-ai` without arguments opens the configuration TUI. No Node.js or npm runtime is needed for the CLI; OpenCode and Codex are the supported targets. Some optional skills and MCP servers declare their own Node.js/npm or Git prerequisites.

### Quick path

1. Install or build the native `nix-ai.exe` binary and put it on `PATH`.
2. Run `nix-ai --version` to confirm the binary works.
3. Run `nix-ai` and choose Codex and/or OpenCode in the TUI, then preview and install the specialists, skills, and commands you want.
4. Configure optional MCPs and SDD/TDD from the TUI; security hooks remain separately opt-in.
5. Verify the installation with `nix-ai doctor`.

Command-line lifecycle actions remain available for automation. The TUI is the recommended interactive path and asks before writing global configuration.

### Repository reading path

1. Read [the product vision](agents/product-vision.md).
2. Read [the architecture foundation](agents/architecture.md).
3. Read [the roadmap](docs/roadmap.md).
4. Check [the repository instructions](AGENTS.md) and [the skill style guide](agents/skill-style-guide.md).
5. Browse the [agent system](agents/agent-system.md), [agent roadmap](agents/tech-agent-roadmap.md), [skill/agent matrix](agents/skill-agent-matrix.md), and [reviewer guidance](agents/reviewer-strategy.md).

### Current repository focus

| Area | Status |
|------|--------|
| Brand and vision | Ready |
| Architecture foundation | Ready |
| Agent and skill conventions | Ready |
| Rust CLI (`nix-core` + `nix-ai`) | Available; single native binary, no Node/npm runtime |
| Legacy TypeScript/npm prototype | Retired after Rust parity port |
| Public `stack:scan` command | Removed; internal heuristics remain for `reviewers:run` |
| Codex Nix Core skill lifecycle | Available; installed under `~/.agents/skills/nix-core` |
| Global destructive-operation safeguards | Available for Codex and OpenCode; opt-in, Windows shells only |
| Optional SDD/TDD workflows | Available as independent settings with resumable project-keyed records under the Nix home; execution is exposed through the workflow command catalog |
| Workflow command catalog | `/new-feat` (SDD), `/refactor` (TDD), `/new-idea` (blind-judge), `/new-project` (project skill/agent generator), `/araxys` (consumer-only integration), `/security-audit` (coverage-first audit), and `/new-startup` (investor-panel evaluation); CLI executor, global OpenCode commands, and Codex user skills |
| Specialist agent catalog | 28 globally managed agents (orchestrator, skill runner, stack advisor, language/domain specialists, eight product-visualization roles, plus explore, worker, verify, review-lens, review-refuter, review-validator and judgment-judge roles) for OpenCode and Codex |
| Phoenix host awareness | `phoenix:status` and `doctor` detect `.phoenix/`, notes/tasks/settings and `phoenix-*` MCPs read-only; Nix reserves `phoenix-*` names and never removes Phoenix entries; bundled `phoenix` skill maps every current Phoenix surface |
| Optional MCP integrations | Playwright, Agent Browser, CodeGraph, Engram, REA, and Context7 available globally for OpenCode and Codex via CLI; `phoenix-tasks`/`phoenix-debug` remain Phoenix-owned |
| Skill catalog and profiles | 51 catalog skills: 21 pinned external Git skills (original 7 plus 14 curated ECC stack entries) and 30 bundled Nix skills, including `phoenix`, `agent-browser`, `rdd`, `judgment-day`, delivery workflow skills and the eight Product Visualization Studio skills; `skill:profiles` exposes `stack`, `workflow` and `phoenix` |
| Deterministic RDD review | `review:start|freeze|assess|finding|correct|validate|ack|status|list` persist candidate, risk, lenses, findings, one bounded correction, validation and acknowledgement under the Nix home |
| Judgment Day | `judgment:start|record|fix|rejudge|status|list` run two blind judges with at most two scoped fix/re-judgment rounds and deterministic escalation |
| Unified security diagnostics | Destructive-command guard, sensitive-path policy, `security:scan` for prompts/hooks/MCP/permission configs and secret-like values; existing opt-in hooks preserved |
| Blind-judge idea evaluation | Isolated pro/con groups, five neutral evaluators, bounded synthesis, audit hashes, and a project skill; available through `/new-idea` and `workflow:command` |
| Release packaging and checksums | SHA-256 manifest for a staged `dist/`, verify command, compatibility contract, and the Cargo release gate (`cargo fmt`, `cargo clippy`, `cargo test`, release build); signing not implemented |
| Additional agent adapters | Not implemented |

## Documentation

- [Product vision](agents/product-vision.md)
- [Architecture foundation](agents/architecture.md)
- [Roadmap](docs/roadmap.md)
- [Installation and first run](docs/installation.md)
- [Release and compatibility](docs/release.md)
- [Support matrix](docs/support-matrix.md)
- [Component catalog](agents/component-catalog.md)
- [Skill style guide](agents/skill-style-guide.md)
- [Agent system guidance](agents/agent-system.md)
- [Tech agent roadmap](agents/tech-agent-roadmap.md)
- [Skill and agent matrix](agents/skill-agent-matrix.md)
- [Reviewer specification](agents/reviewer-spec.md)
- [Reviewer strategy](agents/reviewer-strategy.md)
- [Security hooks and destructive-operation safeguards](agents/security-hooks.md)
- [Optional SDD and TDD workflows](agents/workflows.md)
- [Workflow command catalog](agents/command-catalog.md)
- [Phoenix host integration](agents/phoenix-host.md)
- [RDD review and Judgment Day contracts](agents/review-transactions.md)
- [Optional MCP integrations](agents/mcp-integrations.md)
- [Skill catalog and installation](agents/skill-catalog.md)
- [Skill compatibility matrix](agents/skill-compatibility.md)
- [Project skill authoring](agents/skill-authoring.md)
- [Blind-judge idea evaluation](agents/blind-judge.md)
- [Architecture selector guidance](agents/architecture-selector.md)
- [Pattern review rules](agents/pattern-review-rules.md)
- [Technology stack inventory](agents/stack-inventory.md)

## Contributing

Nix is intended to be open source, but not directionless.

If you want to contribute, the expectation is simple:

1. understand the architecture before adding abstractions,
2. preserve clear module boundaries,
3. prefer reusable skills over vague agent sprawl,
4. treat tests, reviews, and documentation as part of the change.

If a contribution makes the stack faster but less understandable, it is probably the wrong contribution.

Before opening a PR, read:

- `C:\Proyectos\Nix\CONTRIBUTING.md`
- `C:\Proyectos\Nix\CODE_OF_CONDUCT.md`
- `C:\Proyectos\Nix\SECURITY.md`

## Long-term direction

Over time, Nix will grow into a system with:

- specialist agents for recurring technology domains,
- project skills for repetitive engineering workflows,
- strong orchestration rules,
- portable provider contracts for memory and review systems.

The point is not to have “more AI”.

The point is to have a better-engineered AI stack.

## Philosophy

Nix is inspired by a simple belief:

> AI should accelerate disciplined engineering, not replace it.

## License

This project is licensed under the MIT License. See `C:\Proyectos\Nix\LICENSE`.
