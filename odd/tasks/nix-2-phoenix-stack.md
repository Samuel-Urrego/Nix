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

- T1 S1-S4 Phoenix host: prompt section, bundled skill, detection/status/doctor, MCP guard, tests. Route: inline. Status: pending.
- T2 S5 Skills and profiles: bundled workflow skills, ECC curated entries, skill profiles CLI/core, tests. Route: inline. Status: pending.
- T3 S6-S7 Review + Judgment Day engine and CLI commands, tests. Route: inline. Status: pending.
- T4 S8-S9 Security scan + role agents, tests. Route: inline. Status: pending.
- T5 S10 Version/docs/release gate and commit. Route: inline. Status: pending.

## Log

- L1: "Okay estoy de acuerdo con lo que tu dices, pero la idea es que cuando uno instale Phoenix se pueda seleccionar que tambien se instala Nix, pero todo lo de la instalacion lo hacemos despues, para ver como hacemos ese Wizard, de momento, quiero que hagas eso de dejar a Nix al 100% actual que entienda que es Phoenix y que le metas todo lo de ECC y Gentle-ai. Sé ambicioso quiero que me entregues practicamente una version nueva de Nix, para empezar a usarla desde Phoenix y empezar a resolver las feats pendiente probar e ir mejorando los dos proyectos, necesito que todo quede perfecto y lo más importante sé ambicioso y perfeccionista"
- L2 (evidence baseline): Rust port on `feat/rust-port` at `3b1882f`; `cargo test --workspace --locked` green (90 tests across core/CLI/TUI); ADR D2-D5 accepted in working tree.
- L3 (scope decisions): installation wizard for Phoenix+Nix is explicitly deferred; implement Nix-side Phoenix awareness + approved ADD/ECC must-haves now; do not install all 328 ECC skills or 72 agents; never add a second installer/hook runtime/memory vault.
