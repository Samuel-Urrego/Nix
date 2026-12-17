# Nix 2.0 — ECC and Gentle-AI convergence inventory

Status: spike output (task `2c6e9b70`). Read-only inventory of the three repositories
before designing Nix 2.0. Recommendations here are inputs for the Nix 2.0 ADR
(`edd2a130`); they do not change Nix behavior by themselves.

> **Update 2026-12-16:** after this spike the owner chose **Rust** for Nix 2.0
> (`docs/adr/0001-nix-2-architecture.md`, D1). The `0.2.1` TypeScript/npm prototype
> was ported with feature parity into the Rust workspace (`crates/nix-core`,
> `crates/nix-ai`) and retired. The TypeScript notes below remain as the historical
> inventory taken before the port, not as the current implementation.

Date: 2026-12-16

## 1. Sources and sync state

| Repo | Path | Remote | Version / commit | Local state |
|------|------|--------|------------------|-------------|
| Nix | `P:\Proyectos\Nix` | `github.com/Samuel-Urrego/Nix` | `0.2.1`, `82b1a2d` | 2 modified files in `odd/tasks/` (`npm-security-hardening.md`, `web-asset-flow.md`) and untracked `.playwright-mcp/`; left untouched |
| ECC | `P:\Proyectos\ECC` | `github.com/affaan-m/ECC` | `2.2.3`, `bf100d56` | clean; pulled `--ff-only` |
| Gentle-AI | `P:\Proyectos\gentle-ai` | `github.com/Gentleman-Programming/gentle-ai` | `v5.3.1-1-g7a6af06ad`, Go 1.25.10 | clean; pulled `--ff-only` |

All three declare MIT in their package metadata. External skills and assets keep
their own licenses (Nix's catalog already records per-skill license and pinned ref);
any material adapted from ECC/Gentle-AI must carry provenance and its license notice.
`skill.nix-core` is documented as Apache-2.0 inside Nix's component catalog.

## 2. What each repository is today

### 2.1 Nix (owned prototype, TypeScript CLI + TUI)

- CLI `nix-ai` (`package.json` bin) plus interactive TUI; 64 TypeScript source files,
  41 test files. Node >= 20.11. Windows-only support contract v1; OpenCode and Codex
  are the only verified agents.
- Global home: `%APPDATA%\Nix AI Stack` (or `NIX_AI_HOME`); project-keyed workflow
  records; managed ownership records and backups; SHA-256 release manifest and
  verification (`release:check`).
- Implemented pillars: component lifecycle (`skill.nix-core`, ownership hashes,
  backups/restore/conflict refusal), pinned skill catalog (git skills `brag`,
  `grafana-k6`, `security-audit`, `rea`, `emil-design-eng`, `design-taste-frontend`,
  `accessibility`; bundled `python-fastapi`, `araxys-integration`, `craft-assets`),
  optional global MCP catalog (`playwright`, `codegraph`, `engram`, `rea`), independent
  SDD and TDD workflow engines with resumable records, workflow command catalog
  (`/new-feat`, `/refactor`, `/new-idea`, `/new-project`), blind-judge idea evaluation
  (isolated providers/judges, deterministic synthesis), advisory security hooks for
  Windows shells, stack/architecture heuristics and advisor, project skill authoring,
  doctor, task-document helpers.
- Recent work already reaches media: `craft-assets` bundled skill and commits for
  Hyperframes composition gating/render plus PhotoCraft image recipes
  (`2fb44cb`, `5e9f3c3`, `42aba25`, `82b1a2d`); an uncommitted `odd/tasks/web-asset-flow.md`
  continues that line.
- Gaps relative to the other two: only 2 agent adapters; SDD/TDD records but no
  deterministic review transaction engine; no adversarial dual-review (Judgment Day)
  or 4R review lenses/refuters; heuristic-only `reviewers:run`; no cross-tool permission
  deny-list overlays; one skill-maintainer catalog rather than a broad curated library;
  no Hermes/17-agent surface; state schema migration unsupported.

### 2.2 Gentle-AI (reference for deterministic workflow engineering)

- Go 5.x CLI (`gentle-ai`, Go 1.25.10) with TUI and broad agent installer: 17 agent
  integrations (Pi, OpenCode, Claude Code, Codex, Cursor, Copilot, Gemini, Kilo, Kimi,
  Kiro, Qwen, Hermes, Antigravity, Windsurf, OpenClaw, Trae, Conductor), capability
  manifests per adapter, managed ownership, backups before writes, doctor, sync,
  permissions overlays, personas/themes, MCP components (Engram, Context7,
  CodeGraph), GGA provider switcher, release provenance checks.
- Core product value is deterministic engineering discipline:
  - **ODD** (Organic Driven Development): proportional routing and delegation triggers,
    test-first default, risk items, feature documents, work-unit delivery.
  - **RDD**: frozen review candidate (lineage/revision/target), read-only risk
    assessment, up to 4R lenses (`risk`, `resilience`, `readability`, `reliability`),
    refuter batch, one bounded correction, targeted validation, exact acknowledgement,
    human-owned delivery; opt-out switch, informational authority.
  - **Judgment Day**: blind adversarial dual review with at most two scoped
    fix/re-judgment rounds.
  - Published skills: `branch-pr`, `chained-pr`, `cognitive-doc-design`,
    `comment-writer`, `work-unit-commits`, `issue-root-resolution`,
    `systemic-issue-triage`, `rdd-advisory-transport`, `rdd-defect-workflow`,
    `gentle-ai-bench`, `gentle-ai-collab-perfect`.
  - Shipped agent set (installed into OpenCode/Codex/Claude): orchestrator plus
    explore/worker/verify, review lenses, refuter, validator, Judgment Day judges and
    fix agent; extensive contracts/tests/benchmarks.
- Limits for Nix purposes: it is its own product with its own global ownership model
  and telemetry/self-update; embedding its binary would create two stacks fighting
  over the same agent config. Nix should absorb contracts and behaviors, not depend
  on the Go binary.

### 2.3 ECC (reference for breadth of skills/agents/harness automation)

- `ecc-universal` 2.2.3 (Node >= 18) — "agent harness operating system": 328 skills,
  72 agents, 99 legacy command shims, 23 rules directories, hooks runtime
  (memory-persistence, hermes), manifests/install profiles (`minimal`, `opencode`,
  `core`, `developer`, `security`, `research`, `full`), Node CLI/installers, plugin
  manifests for Claude Code/Codex/Qoder, and capability-limited adapters for Cursor,
  OpenCode (beta plugin), Gemini, Zed, Copilot, etc.
- Strength: a huge curated workflow library and language/domain reviewers. Relevant
  examples for the user's stack: `rust-patterns`, `rust-reviewer`/`rust-build-resolver`,
  `typescript-reviewer`, `react-patterns`, `react-performance`, `react-testing`,
  `frontend-patterns`, `fastapi-patterns`, `fastapi-reviewer`, `python-patterns`,
  `python-testing`, `python-reviewer`, `api-design`, `backend-patterns`,
  `database-migrations`, `postgres-patterns`, `presentation`/`frontend-slides`,
  `documentation-lookup`, `deep-research`, `plan-orchestrate`, `plan-canvas`,
  `e2e-runner`, `security-review`, `e2e-testing`, `tdd-workflow`, `verification-loop`,
  `eval-harness`, `cost-aware-llm-pipeline`, `agent-security-hardening`.
- Strength: operational tooling around the harness — AgentShield scanning (prompts,
  hooks, MCP config, permissions, secrets, agent files), install profiles/modules
  metadata, hooks runtime, continuous-learning/instincts, GAN planner/generator/evaluator
  roles, memory vault, UI canvas scripts.
- Limits: Claude Code is the primary/stable surface; OpenCode is "beta built plugin"
  and "ships a subset of the catalog"; Windows-native continuous-learning/memory-vault
  writes have open defects; many features are shell/Claude-hook shaped. Installing
  all 328 skills would bloat prompts/context and duplicate Nix's own skills and
  installed user-scope skills.

## 3. Capability convergence matrix

| Capability | Nix today | Gentle-AI | ECC | Convergence call |
|------------|-----------|------------|-----|------------------|
| CLI + TUI lifecycle (install/sync/preview/backup/uninstall) | Owns (`nix-ai`, TS, global home, hashes, backups) | Mature Go binary + 17 adapters, self-update | Node installer + profiles/modules | **Nix owns**; absorb Gentle-AI adapter capability manifests and ECC profile metadata as inputs |
| Agent targets | OpenCode, Codex | 17 agents | Claude-first plugin + adapters | Keep OpenCode/Codex first (v1 verified); add adapters incrementally using Gentle-AI's capability model |
| Skills catalog | Pinned external (7) + bundled (3), provenance, conflicts | 11 skills, shipped with agent installs | 328 skills, loaded on demand | **Nix single catalog**: add curated ECC entries + Gentle-AI skills with pins/provenance; never install all |
| Planning/feature workflow | SDD engine + resumable records + slash commands | ODD (replaces SDD in v4+) | plan/canvas/brainstorm skills | Unify: ODD/RDD disciplines as core; keep Nix SDD/TDD as optional modes |
| Review gates | Heuristic `reviewers:run`, blind-judge ideas | RDD frozen candidate, 4R lenses, refuters, correction bounds, acknowledgement | code-reviewers, AgentShield, security-review | **Absorb Gentle-AI RDD contracts**; deterministic next-step state replaces heuristics; optional lenses |
| Adversarial review | Blind-judge for ideas only | Judgment Day dual blind review + fix rounds | review skills | Absorb Judgment Day for code changes |
| Test-first discipline | Optional TDD workflow engine | Default test-first policy, differential checks | tdd-workflow, verification-loop, e2e-runner | Keep Nix engine; adopt Gentle-AI discipline in contracts |
| Routing/delegation | None (Nix guides; no runtime routing) | ODD trigger rules, subagent roles, measured benchmarks | agents + loop-operator + orchestrator | Adopt routing/roles as guidance generated for agents; avoid hidden runtime magic |
| Agents library | 1 project-skill + advisor + authoring | Orchestrator, explore/worker/verify, 4R reviewers, refuter, validator, JD judges | 72 specialists (language reviewers/build resolvers/planners) | Curate a small role set; treat ECC specialists as opt-in skills/agents profiles |
| Security | Advisory Windows hooks; no read/edit deny-list overlay for sensitive paths | Permissions deny list + sensitive paths + ask rules; backups | AgentShield scan, hooks runtime, security-review skill | **Nix owns unified safety**: deny-list + destructive-operation guards + scan/doctor diagnostics; document limits |
| MCP catalog | 4 pinned global servers (playwright, codegraph, engram, rea) | Context7, CodeGraph, Engram | mcp-configs + memory-mcp | Add Context7 from Gentle-AI to catalog; keep single owner |
| Memory | Engram MCP contract | EngramT first-class | Memory vault + continuous learning | Keep Engram; no second memory system |
| Skills provenance/pinning | Strong (git ref + hashes + licenses) | Bundled skills only | Files in repo | Nix keeps pinning rules for all imported ECC/Gentle-AI skills |
| Cross-platform | Windows v1 only | macOS/Linux/Windows | Windows with limitations | Keep explicit support matrix; don't claim parity |
| Telemetry/self-update | None | Yes (self-update, telemetry) | Sponsor/Pro surfaces | Keep Nix explicit; no silent telemetry; updates via reviewed releases |
| Release/testing | 41 test files, manifest/checksums, release check | Large tested Go codebase, bench evidence | Node tests, fixtures | Keep `release:check`; port contract tests for any absorbed behavior |

## 4. Duplicates and conflicts to resolve in the Nix 2.0 ADR

1. **Two orchestration models**: Nix SDD/TDD workflow engine vs Gentle-AI ODD/RDD.
   Nix must own one model: ODD/RDD as the core discipline (proportional, deterministic,
   evidence-bound), with Nix's existing SDD/TDD records kept as optional user-selected
   modes or migrated into the same workflow record schema.
2. **Two installers/owners**: never let Gentle-AI and Nix both write the same agent
   config. Gentle-AI is reference material; Nix remains the sole managed owner with
   backups, hashes, conflict refusal and `--dry-run`/preview.
3. **Review vocabulary**: Nix's heuristic reviewer + blind-judge ideas vs Gentle-AI
   4R/RDD/refuters vs ECC reviewers/AgentShield. One contract: deterministic review
   transaction (freeze, assess, lenses, refute, bounded correction, acknowledge), plus
   an optional security scan. Remove/rename heuristic-only command claims that imply
   verified AI review.
4. **Skill overlap**: existing user-scope skills (e.g. `dotnet-backend-patterns`,
   `vercel-react-best-practices`, `vercel-composition-patterns`, `nix-core`) and
   already-installed ECC-like skills must not be duplicated by the catalog; keep the
   compatibility matrix as the review gate.
5. **Security spreads**: Nix hooks vs Gentle-AI permissions vs ECC AgentShield. One
   component owns deny-list/guards/diagnostics; no second hook runtime.
6. **Memory/learning**: Engram already exists; do not add ECC's memory vault or
   continuous-learning hooks.
7. **Agent surfaces**: installing 17 adapters at once multiplies test burden; start
   with OpenCode + Codex and promote additional adapters only with real capability
   tests (using Gentle-AI capability manifest ideas).

## 5. Recommended Nix 2.0 direction (input for ADR)

1. **Keep Nix as the product**: TypeScript CLI + TUI, single global home, ownership
   records, backups, previews, checksums, Windows-first explicit support matrix.
2. **Make ODD/RDD the workflow backbone** (adapted from Gentle-AI, written as
   Nix-owned contracts and tests):
   - deterministic next-step states for review transactions;
   - proportional routing/delegation guidance and test-first policy;
   - 4R lenses + refuters + one bounded correction + acknowledgement;
   - Judgment Day blind dual review;
   - work-unit/PR discipline skills (`work-unit-commits`, `chained-pr`, `branch-pr`,
     `comment-writer`, `cognitive-doc-design`).
3. **Curate, don't dump, skills**: a reviewed catalog of ECC skills aligned to the
   user's actual stack (Rust/Tauri, TS/React/Vite/Tailwind, Python/uv/FastAPI,
   .NET/Blazor/SQL Server/Dapper, Go, MCP authoring, security, docs, research) plus
   Gentle-AI workflow skills, each pinned with license/provenance and stack-tag
   review. Start with a small "recommended for my stack" profile; leave the rest
   discoverable/opt-in, never auto-installed.
4. **Adopt selected ECC operational patterns**: profile/module metadata for install
   selection, AgentShield-style static diagnostics for prompts/hooks/MCP/permissions/
   secrets as a `nix-ai` doctor/security command, and (later, opt-in) language specialist
   agents for the user's stack only if skills prove insufficient.
5. **17-agent adapters phased**: add Pi and Claude Code first if needed, keeping
   OpenCode/Codex as the verified core; new adapters ship only with contract tests.
6. **Phoenix integration comes after the CLI contract**: ensure Nix commands emit
   JSON (`--json`) for the future Phoenix panel (`435d4cb9`), so Phoenix calls
   `nix-ai` and never re-implements stack logic.

## 6. Proposed work packages mapped to the board

| Board task | Focus |
|------------|-------|
| `edd2a130` (ADR Nix 2.0) | Decide the above: single model, TS CLI retention, which ECC skills/profile set, which Gentle-AI contracts to port, adapter order, migration from 0.2.1 state, provenance/license policy, test/benchmark gates |
| `fc57d176` (agents/workflows) | Implement RDD review transaction, Judgment Day, ODD routing guidance, roles, and Gentle-AI workflow skills as Nix-owned contracts + tests |
| `22ada3c8` (skills catalog) | Extend catalog schema/commands for ECC curated entries + profiles, pins/licenses, dedupe with user-scope skills; add Gentle-AI workflow skills |
| `435d4cb9` (Phoenix panel) | `--json` contracts in Nix CLI + Phoenix panel consuming `nix-ai` (status/doctor/install/sync/catalog) |

Candidate follow-up tasks not yet on the board (decide in the ADR): additional agent
adapters (Pi/Claude Code/...), AgentShield-style security diagnostics, Context7 MCP
entry, and language-specialist agent profiles.

## 7. Evidence index

- Nix: `README.md`, `docs/roadmap.md`, `agents/{product-vision,architecture,workflows,component-catalog,skill-catalog,skill-compatibility,mcp-integrations,command-catalog,stack-inventory,tech-agent-roadmap}.md`, `src/core/**`, `skills/**`, `test/**`, `git log -15`.
- Gentle-AI: `README.md` (Features), `docs/components.md`, `skills/**`, `internal/agents/**`, `internal/assets/**`, `package.json`, `go.mod`.
- ECC: `README.md` (What's Inside, Platform Support), `manifests/install-profiles.json`, `agents/**`, `skills/**`, `.opencode/**`, `hooks/**`, `VERSION`, `package.json`.
