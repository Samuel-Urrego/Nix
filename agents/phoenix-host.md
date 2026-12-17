# Phoenix Host Integration

Phoenix is the Rust/Tauri desktop IDE that hosts OpenCode sessions. Nix `0.3.0` recognizes Phoenix as a host without taking over Phoenix-owned state.

## Detection

`nix-ai phoenix:status --root=<project> [--json]` and `nix-ai doctor --root=<project>` report read-only detection when any of these exist:

- `.phoenix/` directory at the project root;
- `.phoenix/tasks.md`, `.phoenix/notes.md`, or `phoenix-settings.json`;
- `PHOENIX_PROJECT_DIR` in the environment;
- a `phoenix-tasks` or `phoenix-debug` MCP registration in the project `opencode.json` or Nix's global OpenCode config.

`doctor` adds a `Phoenix:` section only when detected. Nix never creates, edits or migrates `.phoenix/`, notes, tasks or Phoenix settings.

## Ownership

| Owner | State / surface |
|-------|-----------------|
| Phoenix | `.phoenix/tasks.md`, `.phoenix/notes.md`, `phoenix-settings.json`, project `opencode.json`, `phoenix-tasks` and `phoenix-debug` MCP registrations, Phoenix UI panels |
| Nix | Global installs/configuration, managed skills/agents/catalog MCPs, backups, workflow/review records, global hooks and security diagnostics |

- `phoenix-` is a reserved MCP name prefix. Nix `mcp:install`, `mcp:update`, `mcp:remove`, and `mcp:preview` reject `phoenix-*` names with an explicit owned-by-Phoenix error.
- Nix MCP adapter edits preserve existing direct `mcp.phoenix-*` entries and `mcp.servers.phoenix-*` entries; tests assert they survive installing/removing a Nix-managed server.
- Nix never moves or copies Phoenix project state into `<nix-home>`.

## Agent awareness

The primary `nix` prompt includes a compact `## Host: Phoenix` section. When Phoenix is detected, the agent loads the bundled `phoenix` skill, which maps the current Phoenix version:

- chat/sessions/agent and model picker/context bar;
- explorer/editor, live preview, MCP status;
- component catalog and its agent request flow;
- Git graph, Parallel feature runs, sibling Worktrees;
- Android SDK/Gradle/adb panel and its emulator limitations;
- JS/TS Debug panel backed by `phoenix-debug`;
- Database panel (SQLite/MySQL/Postgres/SQL Server/Mongo);
- Skills panel, Run panel from `phoenix-settings.json`, open-folder, notes, terminal and Tasks board.

The prompt keeps a thin boundary contract while the skill carries the detailed capabilities. This avoids a giant stale system prompt when Phoenix adds features.

## Agent-callable MCPs

Phoenix exposes two MCPs that the agent may call when present in the tool roster:

- `phoenix-tasks`: `tasks_list`, `tasks_create`, `tasks_update`, `tasks_note`, `tasks_set_status`. Board statuses: inbox, backlog, doing (in progress), done (Hecho, pending human approval), approved. Only the human approves.
- `phoenix-debug`: `debug_set_breakpoints`, `debug_continue`, `debug_step`, `debug_state`, `debug_stop`, `debug_properties`, `debug_evaluate`. One shared JS/TS Node Inspector session; new MCP registrations may require an OpenCode session restart.

Phoenix panels not backed by MCP tools are human-operable UI. The agent prepares files/state and tells the human which panel action is needed; it never claims to have clicked a panel.

## Workflow boundaries

- ODD feature docs/evidence stay in `odd/tasks/<feature>.md`. `.phoenix/tasks.md` is the human-visible board summary, updated through `phoenix-tasks` when available.
- Phoenix Parallel and Worktrees isolate execution; they are not review receipts. RDD transactions and Judgment Day acknowledge their own frozen candidates; merge or board `done` never substitutes for them.
- When the future Phoenix stack panel is built, it consumes `nix-core` or `nix-ai --json`; it does not revive the retired AI-Stack panel or duplicate install logic.

## Evidence

- Core detection/MCP guard tests: `crates/nix-core/tests/phoenix_tests.rs`.
- CLI status/doctor contract: `crates/nix-ai/tests/cli.rs` (`phoenix_status_and_doctor_report_host_detection_read_only`).
- Bundled `phoenix` skill: `skills/phoenix/SKILL.md`, catalog entry `phoenix`, profile `phoenix`.
