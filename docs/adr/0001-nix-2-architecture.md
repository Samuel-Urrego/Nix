# ADR 0001 — Nix 2.0 architecture: unified personal AI stack

- Status: proposed — D1 (Rust migration) accepted by owner on 2026-12-16; remaining decisions pending owner approval
- Date: 2026-12-16
- Inputs: `docs/convergence-ecc-gentle.md` (inventory of Nix, ECC, Gentle-AI)

## Context

Nix is a working TypeScript CLI + TUI prototype (`0.2.1`) that owns a global home,
managed component/skill/MCP lifecycles, pinned skill provenance, SDD/TDD workflow
records, a blind-judge idea evaluator, advisory Windows security hooks, and a
checksum-verified release. Gentle-AI contributes mature deterministic delivery
contracts (ODD, RDD review transactions, Judgment Day, 4R lenses/refuters, verify
tiers, work-unit/PR skills) and 17 agent adapters. ECC contributes a very large
curated skill/agent/rules/hooks library (328 skills, 72 agents), install profiles,
and harness security scanning, but is Claude-first and not at feature parity on
OpenCode/Windows.

The user wants one owned stack — "the perfect AI stack for me" — that keeps the
strongest ideas of both projects, fits the user's real technology stack
(Rust/Tauri, TypeScript/React/Vite/Tailwind, Python/uv/FastAPI, .NET/Blazor/SQL
Server/Dapper, Go, MCP authoring), stays understandable, and is consumable by
OpenCode, Codex and Phoenix. This ADR fixes the architecture and boundaries for
Nix 2.0 so the implementation tasks (`fc57d176`, `22ada3c8`, `435d4cb9`) do not
drift into a second competing stack.

## Decisions

### D1 — Nix 2.0 is Rust and remains the single owner and implementation

- Nix 2.0 is implemented in **Rust** as a Cargo workspace:
  - `nix-core` (library crate): contracts, config/state, component/skill/MCP
    lifecycles, catalogs, workflows, review transactions, security guards,
    blind-judge engine, doctor diagnostics and release manifest.
  - `nix-ai` (binary crate): the only user-facing executable, exposing the CLI
    (clap) and the TUI (ratatui) over `nix-core`.
- Rationale: memory and type safety without GC, exhaustive sum types for
  deterministic workflow/review states (no stringly states or nil), deterministic
  single-binary performance with no Node/npm runtime dependency or npm supply-chain
  surface for the CLI, and one language shared with Phoenix (Rust/Tauri).
- The existing TypeScript `0.2.1` prototype is ported with parity tests before
  Nix 2.0 feature work (N3/N4) starts. Once parity is verified, the TypeScript/Node
  implementation and npm distribution pipeline are retired; no dual implementation
  is maintained.
- Nix stays the sole writer of managed agent configuration, skills, MCP entries and
  workflow records. Gentle-AI/ECC are reference and upstream source material only;
  no embedded `gentle-ai` binary or ECC plugin runtime.
- Global home remains `<nix-home>` (`NIX_AI_HOME` or `%APPDATA%\Nix AI Stack` on
  Windows). Ownership records, backups, conflict refusal, preview/`--yes` discipline
  and the release gate remain mandatory.
- State schema changes are explicit: the Rust implementation reads/migrates an
  existing TypeScript-era state/config only through an explicit, backed-up migration
  (or refuses with the exact migration command). Silent schema rewrites or silent
  overwrites of unmanaged files are forbidden.
- Windows is the first supported platform with a pinned Rust stable toolchain;
  additional platforms stay unverified until tested. The release gate becomes
  `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, release build and
  SHA-256 manifest verification (the Rust equivalent of `release:check`).

### D2 — One workflow backbone: ODD + RDD, with SDD/TDD as optional modes

- Adopt Organic Driven Development (ODD) as shared routing guidance and
  Receipt-Driven Development (RDD) as the deterministic review transaction model,
  written as Nix-owned contracts, tests and generated agent guidance (no wholesale
  copied prompts; retain provenance/notices where material is derived from MIT
  sources).
- RDD transaction contract:
  1. freeze one candidate identity (lineage, revision, target) before review;
  2. read-only risk assessment selects depth (passive / medium / focused lenses);
  3. scoped lenses (risk, resilience, readability, reliability) only as chosen;
  4. refuter batch for severe claims, one bounded correction at most;
  5. targeted validation, then exact acknowledgement;
  6. deterministic next-step states (`Working`, `Checking`, `Ready`,
     `Needs your decision`) derived from on-disk state — never model votes;
  7. delivery (commit, push, PR, release) stays human-owned and unmanaged.
- Judgment Day (blind adversarial dual review, fix and at most one re-judgment
  round) is a separate command/flow over the same frozen-candidate primitives.
- Nix's existing SDD and TDD settings/records remain supported as independent,
  user-selectable workflow modes. They must map to the same project-keyed record
  store and command catalog; no duplicate workflow engine.
- The existing heuristic `reviewers:run` is either retired or explicitly labelled
  heuristic advisory; it must never present itself as a verified AI review.

### D3 — Agent surfaces and capability manifests

- OpenCode and Codex remain the verified v1 surfaces (Windows first). Every adapter
  declares a capability manifest (skills, commands, MCP, hooks, permissions, review,
  model assignment) and tests assert only declared capabilities.
- Additional Gentle-AI-style adapters (Pi, Claude Code, others) are added
  incrementally only with contract tests and a documented support-matrix status;
  no parity claims without tests.
- Nix generates the orchestrator/explore/worker/verify/reviewer/refuter/validator/
  judge role definitions it uses for its own workflows for the supported agents;
  role templates are versioned with Nix and installed/removed as managed assets.

### D4 — Curated skill catalog with pinned provenance

- Single Nix skill catalog remains the source of truth. Every entry records source
  repo + exact ref, path, license/license path, version, dependencies, compatible
  agents, install paths, update policy `pinned`, and stack tags.
- Imported ECC and Gentle-AI skills are pinned git entries or Nix-authored bundles
  with retained license notices; third-party skill trees are never vendored.
- Curation rule: only skills that map to the maintained stack matrix or to a chosen
  delivery workflow enter the catalog. Start with a small `stack` profile aligned to
  the user's stack and a `workflow` profile for delivery skills; broad ECC coverage
  stays opt-in/discoverable and is never installed by default.
- Dedupe against skills already installed at user scope (record relationship in the
  compatibility matrix instead of reinstalling).
- Installation/update/remove keeps existing hash ownership, conflict refusal and
  preview behavior. Profiles select catalog sets; they do not bypass verification.

### D5 — Unified safety model

- One Nix safety component owns:
  - destructive-operation safeguards for supported shells (advisory, tested);
  - a read/edit deny-list overlay for sensitive paths (`.ssh`, `.env*`, keys,
    credentials, cloud/gh configs) with explicit allow/deny documentation and
    adapter capability declarations;
  - AgentShield-style static diagnostics (prompts, hooks, MCP config, permissions,
    secrets/agent files) exposed via a Nix scan/doctor command;
  - backups before managed writes; no literal secrets in config.
- Hooks remain advisory guardrails, not a sandbox. Limitations are documented in
  the security model.

### D6 — MCP and memory ownership

- Nix keeps the single global MCP catalog (`playwright`, `codegraph`, `engram`,
  `rea`) and adds `context7` from Gentle-AI. No duplicate MCP installation path.
- Engram remains the only memory provider contract. ECC memory vault and
  continuous-learning hooks are not adopted.

### D7 — Stable JSON contract and shared Rust crate for Phoenix

- All commands Phoenix may consume (`doctor`, status, catalog list/status,
  install/sync preview/apply, workflow status) support `--json` with a versioned
  schema. Phoenix calls `nix-ai` and never re-implements stack logic.
- Because both products are Rust, Phoenix may additionally depend on `nix-core` as a
  library crate (path/git) for direct, typed access to the same contracts and state
  logic; the `--json` CLI contract remains the stable boundary for decoupled use.
- Feature work for the Phoenix panel (`435d4cb9`) builds on those contracts.

### D8 — Release quality and governance

- Absorbed behaviors ship with contract tests, fixtures and documentation; no
  behavior is claimed without a test or documented exception.
- Provenance/license records travel with imported content; MIT/other notices are
  preserved.
- The Cargo release gate (`cargo fmt --check`, `cargo clippy -- -D warnings`,
  `cargo test`, release build, SHA-256 manifest + verify) stays mandatory;
  support matrix and component/skill/command catalogs are updated in the same
  change as behavior.

## Out of scope for Nix 2.0

- Reimplementing Gentle-AI's 17-adapter parity or Go runtime/telemetry/self-update.
- Keeping the TypeScript/Node runtime, the npm package as a supported distribution,
  or maintaining two parallel implementations after Rust parity is reached.
- Installing ECC's full 328-skill catalog, command shims, GAN/loop operators,
  continuous-learning, or Claude-specific hook runtime.
- Replacing Engram, adding a second memory system, or moving ownership to an
  external plugin/paid service.
- AI-backed execution hidden inside `nix-ai` itself: Nix writes contracts, records
  and agent guidance; the agent performs reasoning, Nix owns deterministic state.

## Consequences

- First, the TypeScript `0.2.1` prototype is ported to the Rust workspace
  (`nix-core` + `nix-ai`) with parity tests; this new task precedes `fc57d176` and
  `22ada3c8`.
- `fc57d176` implements the RDD/ODD/Judgment Day contracts and role definitions in
  Rust on `nix-core` with tests, replacing heuristic review claims.
- `22ada3c8` extends the skill catalog with `stack`/`workflow` profiles and pinned
  ECC/Gentle-AI entries plus dedupe metadata.
- `435d4cb9` consumes `nix-core`/`nix-ai --json` from the Phoenix panel.
- Follow-up candidates (decide later): extra agent adapters, security scan command,
  Context7 catalog entry, optional language-specialist agents.
