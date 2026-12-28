<p align="center">
  <img src="./docs/assets/logo.png" alt="Nix logo" width="380" />
</p>

<h1 align="center">Nix</h1>

<p align="center">
  <strong>An open-source AI stack for disciplined software delivery.</strong><br />
  <em>Built in the shadow. Designed to illuminate.</em>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-38bdf8?style=flat-square" /></a>
  <img alt="Version 0.3.0" src="https://img.shields.io/badge/version-0.3.0-a78bfa?style=flat-square" />
  <img alt="Rust workspace" src="https://img.shields.io/badge/Rust-stable-000000?style=flat-square&logo=rust&logoColor=white" />
  <img alt="Skills: 51" src="https://img.shields.io/badge/skills-51-1e3a5f?style=flat-square" />
  <img alt="Agents: 28" src="https://img.shields.io/badge/agents-28-1e3a5f?style=flat-square" />
  <img alt="Tests: 112 passing" src="https://img.shields.io/badge/tests-112%20passing-34d399?style=flat-square" />
</p>

<p align="center">
  <a href="docs/media/nix-overview.mp4"><img src="docs/media/nix-overview-poster.png" alt="Nix overview video — click to play the 14-second MP4" width="840" /></a>
</p>

![Nix overview video — 14-second silent motion graphic](https://github.com/user-attachments/assets/3e0a3414-5d9b-4e96-b980-833c50dad385)

<p align="center">
  <sub>▶ 14 s overview (720p, silent, 1.5 MB) · <a href="docs/media/nix-overview.mp4">backup MP4 in the repo</a> · <a href="docs/media/nix-overview-poster.png">poster</a> · <a href="docs/media/nix-overview/">HyperFrames recipe</a> · <a href="docs/architecture.svg">architecture diagram</a></sub>
</p>

---

## What is Nix

Nix is a **Rust workspace** that installs, configures and runs a disciplined AI-delivery workflow on top of **OpenCode** and **Codex**. One native binary, `nix-ai`, manages a curated catalog of skills, specialist agents and optional MCP integrations, and ships deterministic engines for the parts of AI-assisted work that usually get skipped: review, verification and memory.

- **`nix-core`** — library: catalogs, contracts, workflow records, review and Judgment Day engines, security diagnostics, release manifest.
- **`nix-ai`** — the single native CLI + TUI binary. No Node.js or npm runtime is required to run it.
- **State** — everything Nix owns lives under one global home (`NIX_AI_HOME`, otherwise `%APPDATA%\Nix AI Stack` on Windows or `$XDG_CONFIG_HOME/nix-ai` / `~/.config/nix-ai` elsewhere).

Nix is not a model, an editor, or an autonomous agent framework. It is the stack around your coding agent: what gets installed, which rules apply, what gets recorded, and what must be verified before delivery.

## Why Nix

Most AI coding setups optimize for speed first and thinking second. Nix goes the other way: it keeps the strongest ideas from proven workflows and rebuilds them as explicit, testable contracts.

| Foundation | What it means in Nix today |
|---|---|
| **SDD** — Spec-Driven Development | `/new-feat` starts a resumable spec-first workflow with recorded evidence per step. |
| **Strict TDD** | `/refactor` starts a TDD workflow; skipping RED requires a recorded reason. |
| **Reviewers** | Deterministic **RDD review transactions** (`review:*`) freeze a candidate, assess risk, record findings, allow one bounded correction, validate and issue an acknowledgement token. |
| **Judgment Day** | `judgment:*` runs a blind dual review with two judges, at most two scoped fix/re-judgment rounds, and deterministic escalation. |
| **Memory** | Optional Engram MCP integration for persistent project memory, plus durable workflow, review, judgment and idea records under the Nix home. |

## What you can do today

- **Install from a catalog, not from scattered snippets** — 51 skills (30 bundled + 21 pinned upstream), 28 managed agents, 6 optional MCP integrations, and curated `stack` / `workflow` / `phoenix` profiles, with preview → install → update → remove lifecycle and backups. Nix never overwrites unmanaged targets.
- **Run review as a transaction** — `review:start|freeze|assess|finding|correct|validate|ack|status|list` persist the candidate identity, risk tier, lenses, findings, the single bounded correction, validation evidence and acknowledgement per project under the Nix home.
- **Run blind dual review** — `judgment:start|record|fix|rejudge|status|list` keep two judges independent, cap the loop at two rounds, and escalate deterministically when the review cannot converge.
- **Drive workflows from slash commands** — 7 catalog commands (`/new-feat`, `/refactor`, `/new-idea`, `/new-project`, `/araxys`, `/security-audit`, `/new-startup`) executable from the CLI, installed as global OpenCode commands and Codex user skills.
- **Add guardrails, honestly scoped** — opt-in global destructive-command hooks for PowerShell, cmd.exe and Git Bash, a sensitive-path policy, and static `security:scan` diagnostics for prompt, hook, MCP and permission configs plus secret-like values. These are guardrails, **not a sandbox**.
- **Evaluate ideas in isolation** — the blind-judge engine runs isolated pro/con groups, five neutral evaluators and a bounded synthesis with audit hashes. Context isolation only; it is **not a process sandbox**.
- **Know when you are inside Phoenix** — `phoenix:status` and `doctor` detect `.phoenix/`, notes/tasks/settings and `phoenix-*` MCPs read-only. `phoenix-*` names are reserved and preserved; they remain Phoenix-owned.
- **Ship verifiable artifacts** — `release:manifest` / `release:verify` produce and check a SHA-256 manifest for `dist/`. Integrity only; digital signing is not implemented.

## Quick start

**Requirements**

- Windows 10/11 — the only platform verified for the 0.3.0 release. macOS and Linux are currently **unverified** (see the [support matrix](docs/support-matrix.md)).
- Rust stable toolchain to build from source (validated with Rust 1.100.1).
- Node.js, Git or other tools only when a selected optional skill or MCP server declares them.

**Build and run from source (PowerShell)**

```powershell
git clone https://github.com/Samuel-Urrego/Nix.git
cd Nix
cargo build --release --locked

# Confirm the binary, then open the TUI
.\target\release\nix-ai.exe version
.\target\release\nix-ai.exe
```

Put `target\release\nix-ai.exe` on `PATH` to call `nix-ai` from anywhere. Prebuilt release binaries are distributed through GitHub Releases with a SHA-256 manifest; see the [installation guide](docs/installation.md) for both install paths.

**First run**

1. `nix-ai --version` confirms the binary works (`0.3.0`).
2. `nix-ai` with no arguments opens the configuration TUI. Choose Codex and/or OpenCode, then preview and install the specialists, skills and commands you want.
3. Configure optional MCPs and SDD/TDD from the TUI. Security hooks stay separately opt-in.
4. `nix-ai doctor` prints the bootstrap status and read-only Phoenix host detection (`--json` for automation).

Command-line lifecycle actions remain available for scripts; mutating actions require `--yes`.

## Command map

Run `nix-ai help` for the full list. Commands are grouped by what they manage:

| Area | Commands | Purpose |
|---|---|---|
| Setup & lifecycle | `doctor`, `phoenix:status`, `config:init`, `component`, `upgrade`, `version` | Diagnostics, Phoenix detection, global config, Nix Core skill lifecycle, self-update |
| Skills | `skill:list`, `skill:status`, `skill:preview`, `skill:install`, `skill:update`, `skill:adopt`, `skill:remove`, `skill:new`, `skill:profiles`, `skill:profile` | Catalog installs from pinned git refs or bundled assets, scaffolding, curated profiles |
| Agents | `agent:list`, `agent:status`, `agent:preview`, `agent:install`, `agent:update`, `agent:remove`, `agent:new` | 28 managed global specialist agents for OpenCode and Codex |
| MCP integrations | `mcp:list`, `mcp:status`, `mcp:preview`, `mcp:install`, `mcp:update`, `mcp:remove` | Optional global MCP entries; removes only Nix-managed entries |
| Workflows | `workflow:configure`, `workflow:status`, `workflow:start`, `workflow:advance`, `workflow:skip`, `workflow:resume`, `workflow:commands`, `workflow:command`, `workflow:install-commands` | SDD/TDD records, catalog commands, OpenCode/Codex command install |
| RDD review | `review:start`, `review:freeze`, `review:assess`, `review:finding`, `review:correct`, `review:validate`, `review:ack`, `review:status`, `review:list` | Deterministic review transaction with one bounded correction |
| Judgment Day | `judgment:start`, `judgment:record`, `judgment:fix`, `judgment:rejudge`, `judgment:status`, `judgment:list` | Blind dual review, scoped fix rounds, deterministic escalation |
| Security | `security:hooks` (`preview`, `status`, `install`, `uninstall`), `security:scan` | Opt-in Windows shell hooks, sensitive-path policy, static diagnostics |
| Reviewers & architecture | `reviewers:list`, `reviewers:run`, `arch:select` | Built-in reviewer reports (explicitly heuristic) and architecture recommendations |
| Release | `release:manifest`, `release:verify` | SHA-256 manifest for `dist/` and verification |

Dashboard-style `--json` output is available for `doctor`, `skill:status`, `skill:list`, `skill:profiles`, `agent:status`, `agent:list`, `mcp:status`, `mcp:list`, `workflow:status`, `workflow:commands`, `security:hooks --action=status`, `review:status|list` and `judgment:status|list`.

## Architecture

![Nix architecture overview: surfaces, nix-ai CLI/TUI, nix-core library, state and external inputs](docs/architecture.svg)

```text
agents/              # Agent, architecture, reviewer and skill guidance
docs/                 # Installation, release, support matrix, roadmap, ADRs, architecture.svg, media
skills/               # Bundled project skills (embedded into the binary) and templates
crates/
├── nix-core/         # Catalogs, config, contracts, review + judgment engines, security, MCP, skills, agents, workflows, release
└── nix-ai/           # CLI commands, renderers, TUI and interactive keyboard driver
```

**Layers**

- **Surfaces** — OpenCode (`~/.config/opencode`), Codex (`$CODEX_HOME` / `~/.codex`) and shared user skills (`~/.agents/skills`). Phoenix is detected read-only; its files and `phoenix-*` MCP entries are never modified.
- **Interface** — the `nix-ai` binary parses commands, drives the TUI and delegates every decision to `nix-core`.
- **Core library** — pure Rust modules with explicit contracts and no global state outside the Nix home.
- **State** — one Nix home plus project-keyed records; adapters (MCP entries, skill directories, agent files) are written only where Nix manages them.

### RDD review transaction

```mermaid
flowchart LR
  A["review:start"] --> B["review:freeze<br/>candidate identity"]
  B --> C["review:assess<br/>risk tier + lenses"]
  C --> D["review:finding<br/>severity · lens · claim"]
  D --> E["review:correct<br/>one bounded correction"]
  E --> F["review:validate<br/>verified yes/no + evidence"]
  F --> G["review:ack<br/>acknowledgement token"]
  G --> H["review:status / list"]
```

### Judgment Day

```mermaid
sequenceDiagram
  participant O as Orchestrator
  participant A as Judge A (blind)
  participant B as Judge B (blind)
  participant T as judgment:* store
  O->>T: judgment:start
  T-->>O: transaction id
  O->>A: independent review
  O->>B: independent review
  A->>T: judgment:record --judge=a
  B->>T: judgment:record --judge=b
  loop at most 2 scoped fix / re-judgment rounds
    O->>T: judgment:fix --summary
    O->>A: scoped re-judgment
    O->>B: scoped re-judgment
    A->>T: judgment:rejudge --judge=a
    B->>T: judgment:rejudge --judge=b
  end
  T-->>O: judgment:status (deterministic escalation if unresolved)
```

## Catalog

Counts verified against `nix-ai skill:list --json`, `agent:list --json`, `mcp:list --json` and `workflow:commands` on the 0.3.0 workspace.

### Skills — 51 in the catalog

**30 bundled skills** (embedded into the binary): `agent-browser`, `phoenix`, `python-fastapi`, `araxys-integration`, `craft-assets`, the stack guides (`rust-stack`, `go-stack`, `csharp-stack`, `cpp-stack`, `python-stack`, `css-stack`, `javascript-stack`, `typescript-stack`), workflow skills (`startup-tank`, `blind-judge`, `rdd`, `judgment-day`, `work-unit-commits`, `branch-pr`, `chained-pr`, `comment-writer`, `cognitive-doc-design`) and the eight Product Visualization Studio skills (`visualization-pm`, `forge-modeler`, `render-engineer`, `lookdev-artist`, `asset-producer`, `web-experience-pm`, `web-experience-designer`, `configurator-engineer`).

**21 pinned external skills** (installed from upstream git commits, not vendored):

| Source | Skills |
|---|---|
| [`affaan-m/ECC`](https://github.com/affaan-m/ECC) `2.2.3` | `rust-patterns`, `rust-testing`, `typescript-patterns`, `react-patterns`, `react-testing`, `frontend-patterns`, `fastapi-patterns`, `python-testing`, `security-review`, `verification-loop`, `e2e-testing`, `api-design`, `database-migrations`, `postgres-patterns` |
| [`latent-spaces/brag`](https://github.com/latent-spaces/brag) `0.4.0` | `brag` |
| [`grafana/skills`](https://github.com/grafana/skills) `main@cc33318` | `grafana-k6` |
| [`cloudflare/security-audit-skill`](https://github.com/cloudflare/security-audit-skill) `main@c1c8a8c` | `security-audit` |
| [`emilkowalski/skills`](https://github.com/emilkowalski/skills) `main@2d22863` | `emil-design-eng` |
| [`Leonxlnx/taste-skill`](https://github.com/Leonxlnx/taste-skill) `2.0.0-experimental` | `design-taste-frontend` |
| [`morluto/rea`](https://github.com/morluto/rea) `6.8.0` | `rea` |
| [`addyosmani/web-quality-skills`](https://github.com/addyosmani/web-quality-skills) `2.0` | `accessibility` |

The repository also keeps `skills/nix-core` (the Nix Core skill, installed through `component --component=skill.nix-core`) and `skills/mcp-authoring`, which are not part of the 51-skill catalog. See the [skill catalog](agents/skill-catalog.md) and [skill compatibility matrix](agents/skill-compatibility.md).

**Curated profiles** — `skill:profiles` exposes `stack` (language, framework, API, database, security and verification skills), `workflow` (planning, review, documentation and delivery skills) and `phoenix` (Phoenix host integration).

### Agents — 28 managed specialists

| Group | Agents |
|---|---|
| Orchestration | `nix` (primary orchestrator), `skill-runner`, `stack-advisor` |
| Domain specialists | `rust-specialist`, `typescript-specialist`, `javascript-specialist`, `python-specialist`, `go-specialist`, `csharp-specialist`, `cpp-specialist`, `css-specialist`, `python-fastapi-specialist`, `araxys-specialist` |
| Review & verification roles | `explore`, `worker`, `verify`, `review-lens`, `review-refuter`, `review-validator`, `judgment-judge` |
| Product visualization studio | `visualization-pm`, `forge-modeler`, `render-engineer`, `lookdev-artist`, `asset-producer`, `web-experience-pm`, `web-experience-designer`, `configurator-engineer` |

All agents are installed globally for OpenCode and Codex, then previewed/installed/updated/removed through `agent:*`. Their specs live in [`agents/specs/`](agents/specs/) and [`agents/skill-agent-matrix.md`](agents/skill-agent-matrix.md).

### Optional MCP integrations — 6

| Id | Name | Purpose | Prerequisites |
|---|---|---|---|
| `playwright` | Playwright MCP | Browser automation, page inspection, end-to-end testing | Node.js (`npx`) |
| `agent-browser` | Agent Browser MCP | Accessibility-tree snapshots, refs, HTTP reads, isolated sessions | Node.js 22+ (`agent-browser@0.45.1`) |
| `codegraph` | CodeGraph MCP | Call graphs and impact analysis from a project-local install | Local package in `node_modules` |
| `engram` | Engram MCP | Persistent project memory and session continuity | `engram` on `PATH` |
| `rea` | REA MCP | Evidence-backed reverse engineering | Node.js 22.23.4+ / 24.22.1+ / 26.12.1+ |
| `context7` | Context7 MCP | Up-to-date library documentation on demand | `npx` |

Nix writes no MCP credentials and removes only entries it manages. `phoenix-tasks` and `phoenix-debug` are Phoenix-owned and rejected by Nix MCP commands. See [MCP integrations](agents/mcp-integrations.md).

### Workflow commands — 7

| Command | Kind | What it starts | Artifacts |
|---|---|---|---|
| `/new-feat` | workflow · SDD | Spec-first feature workflow | `<nix-home>/projects/<key>/workflows/<id>.json` |
| `/refactor` | workflow · TDD | TDD refactor workflow (RED skip needs a reason) | `<nix-home>/projects/<key>/workflows/<id>.json` |
| `/new-idea` | skill · blind-judge | Isolated idea evaluation | `<nix-home>/projects/<key>/ideas/<slug>.json` |
| `/new-project` | generator | Project skill and specialist agents for this repository | `.agents/skills/…`, `.codex/agents/…`, `.opencode/agents/…` |
| `/araxys` | skill | Consumer-only Araxys integration | installed skill |
| `/security-audit` | skill | Coverage-first security audit with verified findings | installed skill |
| `/new-startup` | skill | Isolated investor-panel evaluation | installed skill |

## Documentation

**Start here**
- [Product vision](agents/product-vision.md) · [Architecture foundation](agents/architecture.md) · [Roadmap](docs/roadmap.md) · [Changelog](CHANGELOG.md)
- [Installation and first run](docs/installation.md) · [Release and compatibility](docs/release.md) · [Support matrix](docs/support-matrix.md)

**Reference**
- [Component catalog](agents/component-catalog.md) · [Skill catalog](agents/skill-catalog.md) · [Skill compatibility](agents/skill-compatibility.md) · [Skill and agent matrix](agents/skill-agent-matrix.md)
- [Agent system guidance](agents/agent-system.md) · [Tech agent roadmap](agents/tech-agent-roadmap.md) · [Skill style guide](agents/skill-style-guide.md) · [Project skill authoring](agents/skill-authoring.md)
- [RDD review and Judgment Day contracts](agents/review-transactions.md) · [Blind-judge idea evaluation](agents/blind-judge.md)
- [Workflow model](agents/workflows.md) · [Workflow command catalog](agents/command-catalog.md) · [Optional MCP integrations](agents/mcp-integrations.md)
- [Phoenix host integration](agents/phoenix-host.md) · [Security hooks and safeguards](agents/security-hooks.md)
- [Reviewer specification](agents/reviewer-spec.md) · [Reviewer strategy](agents/reviewer-strategy.md) · [Pattern review rules](agents/pattern-review-rules.md) · [Architecture selector](agents/architecture-selector.md) · [Stack inventory](agents/stack-inventory.md)

**Visuals**
- [Architecture diagram (SVG)](docs/architecture.svg) · [Overview video (inline player above, backup MP4)](docs/media/nix-overview.mp4) · [Poster](docs/media/nix-overview-poster.png) · [Video recipe and verification](docs/media/nix-overview/)

## Development

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

These are the same gates the release workflow runs before uploading artifacts (see [docs/release.md](docs/release.md)).

**Test suite** — `cargo test --locked --workspace` passed 112 tests, 0 failures on 2026-12-27:

- `nix-core` integration suites (79 tests): agents, components, config, judgment, MCP, Phoenix, release, review, security, security scan, skills, workflows.
- `nix-ai` integration suites (33 tests): CLI journeys (`cli.rs`, 18) and TUI journeys (`tui.rs`, 15).

**Overview video** — `docs/media/nix-overview.mp4` is rendered from the HyperFrames recipe in [`docs/media/nix-overview/`](docs/media/nix-overview/) (14 s, 1280×720, 30 fps, H.264 yuv420p, silent, 1.5 MB, dark ink + gold `#e3b55e`). The inline player above is a GitHub user-attachment copy; the MP4 and poster also live in `docs/media/` as backups. Re-render instructions and the recorded HyperFrames check / `ffprobe` evidence are in the recipe folder.

## Current status and limits

Nix `0.3.0` is a working native CLI and TUI with a tested catalog and engines. What is deliberately **not** claimed:

- **Platforms** — Windows 10/11 is the only supported platform; macOS and Linux are unverified.
- **Agent adapters** — OpenCode and Codex only. No other adapter is implemented, and project-local installation is unsupported: skills, agents, MCPs, commands and hooks are global.
- **Reviewers** — `reviewers:run` is explicitly heuristic. The deterministic guarantees live in the `review:*` and `judgment:*` transaction engines.
- **Security** — hooks, sensitive-path policy and `security:scan` are advisory guardrails for Windows shells, not a sandbox.
- **Blind judge** — enforces context isolation, not process isolation.
- **Release checksums** — SHA-256 manifests detect corruption and drift; they are not signatures. Digital signing is not implemented.
- **`stack:scan`** — removed as a public command; repository heuristics remain internal to `reviewers:run`.

The original TypeScript/npm prototype was retired after the Rust port; the Rust workspace is the only supported implementation. Near-term direction is tracked in the [roadmap](docs/roadmap.md): more domain specialists, stronger orchestration rules, and portable provider contracts for memory and review.

## Contributing

Nix is intended to be open source, but not directionless. Contributions should:

1. understand the architecture before adding abstractions,
2. preserve clear module boundaries,
3. prefer reusable skills over vague agent sprawl,
4. treat tests, reviews and documentation as part of the change.

If a contribution makes the stack faster but less understandable, it is probably the wrong contribution. Read [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [SECURITY.md](SECURITY.md) before opening a PR.

## License

MIT — see [LICENSE](LICENSE).
