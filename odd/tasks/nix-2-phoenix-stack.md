# Nix 2.0 Phoenix-aware agent stack

Objective: turn the Rust Nix port into the Nix 2.0 agent stack that understands Phoenix, absorbs the approved Gentle-AI/ECC contracts and skills, and is ready to be used from Phoenix and extended by its panel.

## Specs

- S1 Phoenix host awareness: the primary Nix agent prompt detects a Phoenix host (`.phoenix/`, `PHOENIX_PROJECT_DIR`, or `phoenix-*` MCP tools), loads the bundled `phoenix` skill, respects Phoenix/ Nix ownership and never pretends to click Phoenix UI panels.
- S2 Phoenix detection and diagnostics: `nix-core` detects Phoenix workspace markers, `phoenix-tasks`/`phoenix-debug` registrations, and `nix-ai doctor` plus `phoenix:status` report them read-only (human `--json` supported).
- S3 Phoenix MCP protection: `phoenix-*` server names are reserved to Phoenix and never listed, installed, updated or removed by Nix MCP commands; existing Phoenix entries in OpenCode config survive Nix adapter edits.
- S4 Bundled Phoenix skill: a globally installable bundled `phoenix` skill documents every current Phoenix capability (chat, explorer/editor, preview, MCP status, component catalog, Git, Parallel, Worktrees, Android, Debug/`phoenix-debug`, Database, Skills, Run, folder switch, Notes, Tasks/`phoenix-tasks`, terminal), the agent-callable vs human UI boundary, ownership, and limits.
- S5 Gentle-AI/ECC workflow skills: bundled Nix-authored skills for `rdd`, `judgment-day`, `work-unit-commits`, `branch-pr`, `chained-pr`, `comment-writer`, `cognitive-doc-design`, plus a pinned ECC curated catalog subset for the user's stack (Rust, TypeScript/React, Python/FastAPI, security, verification/e2e, API/database) with profiles `stack`, `workflow`, `phoenix`.
- S6 Deterministic RDD review transaction: Nix-owned contracts and persisted project records with candidate freeze, risk/lens assessment, findings, at most one bounded correction, validation and exact acknowledgement, deterministic next-step state, and human-owned delivery.
- S7 Judgment Day contract: separate blind dual-review transaction with judge A/B findings, at most two scoped fix/re-judgment rounds, persisted records and deterministic closure.
- S8 Unified safety diagnostics: sensitive-path deny policy, `security:scan` static diagnostics for prompts/hooks/MCP/permission configs and secret-like values, `security:hooks` existing behavior preserved.
- S9 Review/judgment agent roles: managed role definitions for explore, worker, verify, review lens/refuter/validator and Judgment Day judge for OpenCode/Codex.
- S10 Release readiness: version bumped to `0.3.0`, all catalog/docs/README/support-matrix/ADR/CHANGELOG reflect new behavior, `cargo fmt --check`, `cargo clippy -D warnings`, full `cargo test`, release build and manifest verified.

## Tasks

- T1 S1-S4 Phoenix host: prompt section, bundled skill, detection/status/doctor, MCP guard, tests. Route: inline. Status: done (commit `fdea17e` for ADR baseline + feature commit).
  - Evidence: `crates/nix-core/src/phoenix.rs`, `skills/phoenix/SKILL.md`, prompt `## Host: Phoenix` in `crates/nix-core/assets/agents-catalog.json`, `phoenix:status`/doctor CLI, `phoenix_tests.rs` (4), CLI Phoenix test, reserved `phoenix-*` MCP guards.
- T2 S5 Skills and profiles: bundled workflow skills, ECC curated entries, skill profiles CLI/core, tests. Route: inline. Status: done.
  - Evidence: 9 new bundled skills under `skills/`, 14 pinned ECC entries + `phoenix`/`blind-judge` in `skills/catalog.rs`, profiles `stack`/`workflow`/`phoenix`, `skill:profiles`/`skill:profile`, `skills_tests` 9 passing, CLI profiles test.
- T3 S6-S7 Review + Judgment Day engine and CLI commands, tests. Route: inline. Status: done.
  - Evidence: `crates/nix-core/src/review.rs`, `crates/nix-ai/src/review_cli.rs`, `review:*` and `judgment:*` commands, `review_tests` 5 passing, CLI review/Judgment tests.
- T4 S8-S9 Security scan + role agents, tests. Route: inline. Status: done.
  - Evidence: `crates/nix-core/src/security_scan.rs`, `security:scan`, 7 new role agents in catalog (20 total), `security_scan_tests` 3 passing, agents tests, CLI security scan test.
- T5 S10 Version/docs/release gate and commit. Route: inline. Status: done.
  - Evidence: workspace version `0.3.0`; README/install/release/support matrix/CHANGELOG/skill/MCP/security docs; `cargo fmt --all -- --check` exit 0; `cargo clippy --locked --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --locked` 108 tests green; `cargo build --release --locked`; `release:manifest` + `release:verify` exit 0; release binary `0.3.0`; actual Phoenix root `phoenix:status` detected `.phoenix/`, tasks/notes, `phoenix-tasks`/`phoenix-debug`; actual Phoenix `security:scan` 0 errors/4 warnings (warnings on existing user configs, no false dangerous-command from deny rules).

## Log

- L1: "Okay estoy de acuerdo con lo que tu dices, pero la idea es que cuando uno instale Phoenix se pueda seleccionar que tambien se instala Nix, pero todo lo de la instalacion lo hacemos despues, para ver como hacemos ese Wizard, de momento, quiero que hagas eso de dejar a Nix al 100% actual que entienda que es Phoenix y que le metas todo lo de ECC y Gentle-ai. Sé ambicioso quiero que me entregues practicamente una version nueva de Nix, para empezar a usarla desde Phoenix y empezar a resolver las feats pendiente probar e ir mejorando los dos proyectos, necesito que todo quede perfecto y lo más importante sé ambicioso y perfeccionista"
- L2 (evidence baseline): Rust port on `feat/rust-port` at `3b1882f`; `cargo test --workspace --locked` green (90 tests across core/CLI/TUI); ADR D2-D5 accepted in working tree.
- L3 (scope decisions): installation wizard for Phoenix+Nix is explicitly deferred; implement Nix-side Phoenix awareness + approved ADD/ECC must-haves now; do not install all 328 ECC skills or 72 agents; never add a second installer/hook runtime/memory vault.
- L4 (implementation): all five tasks implemented inline as one release unit; no user global config was mutated; user dirty `odd/tasks/npm-security-hardening.md`, `odd/tasks/web-asset-flow.md`, `.playwright-mcp/` untouched. Phoenix `security:scan` initially flagged permission deny patterns (`git push * --force`) as dangerous commands; fixed by excluding the `permission` matcher map from dangerous-command scanning and added regression coverage; re-scan shows 0 errors.
- L5 (verification and release): final gate commands above all passed; 108 tests total: CLI 17, TUI 15, core agents 6, components 7, config 12, judgment 5, MCP 10, Phoenix 4, release 3, review 5, security scan 3, security 7, skills 9, workflows 5. Release gate verified. Task status: done.

