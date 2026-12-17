---
name: phoenix
description: "Use when working inside Phoenix (the Rust/Tauri desktop IDE), when `.phoenix/` exists, or when `phoenix-tasks` or `phoenix-debug` tools are exposed. Explains Phoenix capabilities, agent-callable MCPs, ownership, boards, debug and limits."
license: MIT
metadata:
  author: nix-ai
  version: "1.0.0"
---

# Phoenix Host Skill

Phoenix is the desktop development environment that hosts this session through OpenCode. Nix owns global installation, configuration, agent prompts, skills, catalog MCPs, workflows and backups. Phoenix owns the project workspace and its own UI state. Do not duplicate what the host already owns.

## Detect Phoenix before speaking about it

Treat the workspace as Phoenix-hosted when any of these is true:

- `.phoenix/` exists at the project root.
- `PHOENIX_PROJECT_DIR` is set.
- The harness exposes `phoenix-tasks` or `phoenix-debug` MCP tools.
- `nix-ai phoenix:status --root=.` reports `present: true` (or the text report says `Phoenix: detected`).

If none is true, do not invent Phoenix tools or panels.

## What Phoenix currently offers

Use this map to route work; the runtime tool list and `nix-ai phoenix:status` are the source of truth for what is installed right now.

| Surface | What it does | Who operates it |
|---|---|---|
| Chat / sessions / agent and model picker / context bar | Conversational agent client over OpenCode; history and status live in Phoenix | Human UI |
| Explorer + editor (CodeMirror) + save | Browse, open, edit and save project files | Agent via file tools; human UI |
| Live preview | iframe preview with manual or auto reload on file changes | Human UI; frontend agent can edit files |
| MCP panel | Lists MCP server status | Human UI; read-only |
| Component catalog | Live gallery of navbars, sidebars, buttons, burger menus, modals, forms, heroes, cards and more; search by tag, code view, "Pedir al agente" | Human UI; agent can propose/use catalog components |
| Git | Commit graph, commit detail, per-file diff, stage and commit | Human UI; agent uses git CLI only when asked |
| Parallel | Launches several feature agents (`opencode run`) in isolated worktrees with live logs, commits, diff stats, merge, stop, open and cleanup | Human UI; agent must not assume it can click it |
| Worktrees | Creates sibling copies under `<repo>-worktrees/<name>` on branch `wt/<name>`, lists changes and opens them in Phoenix | Human UI; agent can use git worktree commands if the human asks |
| Android | Detects SDK/JDK/adb/emulator/Gradle, lists AVDs/devices, creates Kotlin+Compose projects, builds debug APK, installs/launches, shows logcat and a 2.5s screenshot; emulator needs hypervisor | Human UI; agent can run Gradle/adb CLI when authorized |
| Debug (JS/TS) | Breakpoints from gutter, Node Inspector session, call stack, expandable variables, frame evaluator, capture history | Agent through `phoenix-debug` MCP; human UI |
| Database | Connections for SQLite, MySQL, Postgres, SQL Server and Mongo; schema browser and query runner | Human UI; never hardcode credentials |
| Skills | Installed skill catalog (skills.sh / `npx skills add`) | Human UI; Nix owns managed global catalog |
| Run | Launches multiple servers configured in `phoenix-settings.json` | Human UI; agent may run tests/builds in terminal |
| Open folder | Changes the active project without restarting Phoenix | Human UI |
| Notes | Markdown scratchpad in `.phoenix/notes.md` | Human and agent (scratch only) |
| Tasks | Board in `.phoenix/tasks.md`, statuses inbox/backlog/doing/done/approved; human approves done | Agent through `phoenix-tasks` MCP; human UI |
| Terminal | Integrated terminal (PTY) | Human UI; agent has shell tools |

Known limits worth remembering: OpenCode chat uses polling rather than SSE; one shared JS/TS Debug session; new MCP tools may need an OpenCode session restart; Android Kotlin has no IntelliSense; Android emulator screen is a periodic screenshot; emulator requires virtualization/hypervisor.

## Agent-callable Phoenix MCPs

### `phoenix-tasks`

Operate the task board through its MCP tools instead of editing `.phoenix/tasks.md` directly when the tools are available:

- `tasks_list` — list tasks with id and status.
- `tasks_create` — create a task in Inbox; pass a clear title.
- `tasks_update` — rename a task by id.
- `tasks_note` — save the implementation summary shown when the human clicks the task.
- `tasks_set_status` — move between `inbox`, `backlog`, `doing` and `done`; `done` is pending human approval, never self-approve.

Board vocabulary: Inbox → Backlog → En progreso (doing) → Hecho (done) → Aprobado (approved). If the MCP is not exposed, say so and do not silently hand-edit the board.

### `phoenix-debug`

Use only for JavaScript/TypeScript runtime debugging through Node Inspector. Available tools are `debug_set_breakpoints`, `debug_continue`, `debug_step`, `debug_state`, `debug_stop`, `debug_properties` and `debug_evaluate`. A session returns file, line, function, output and frames; expand objects/arrays with `debug_properties`; evaluate expressions in the correct frame (`frameIndex` when the variable lives in module/global scope). There is one shared session at a time; do not assume concurrent debug sessions.

## Ownership boundaries

- Nix owns global config, managed skills/agents, catalog MCPs, component lifecycle, backups, workflows and review records. Phoenix owns `.phoenix/tasks.md`, `.phoenix/notes.md`, `phoenix-settings.json`, project `opencode.json`, and its `phoenix-tasks`/`phoenix-debug` MCP registrations.
- Never overwrite, archive or delete `phoenix-*` MCP entries. Never move Phoenix state into the Nix home.
- Unmanaged files and user changes are never silently replaced. Preview before mutation and ask the human for global/irreversible changes.
- The agent cannot click Phoenix UI panels. Only call tools actually exposed by the harness; for UI-only work, prepare files or explain the exact panel action to the human.

## Working disciplines inside Phoenix

- ODD specs and evidence remain in `odd/tasks/<feature>.md`; `.phoenix/tasks.md` is the human-visible board summary. Link them by task id/title, and use `tasks_note` for completion evidence.
- Parallel/worktrees isolate execution, not review. RDD transactions and Judgment Day acknowledgements belong to Nix contracts; a merge or board `done` never replaces them.
- For UI work, combine design/accessibility/frontend skills with Phoenix preview and the component catalog; for runtime defects use `phoenix-debug` before guessing from logs; for browser flows use Playwright MCP when available.
- For existing configured servers read `phoenix-settings.json` before inventing a start command. The Run panel launches what is declared there.
- For database work, use credentials supplied by the environment or user; never write secrets into files or logs.
- When in doubt, report what you verified and what needs the human in Phoenix.
