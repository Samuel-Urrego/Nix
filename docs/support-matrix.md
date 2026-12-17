# Support matrix

This matrix records what the current release verifies. It is not a roadmap promise. A feature marked **Unverified** may exist in code but is not part of the supported release contract.

## Platform and runtime

| Area | Status | Notes |
|------|--------|-------|
| Windows 10/11 | **Supported** | The only verified platform for this release. |
| macOS | **Unverified** | Not part of the supported contract. |
| Linux | **Unverified** | Not part of the supported contract. |
| Native `nix-ai.exe` binary | **Supported** | Single Rust binary; no Node.js or npm runtime is required for the CLI. |
| Rust stable toolchain | **Supported** | Required only to build from source; validated with Rust 1.100.1 (`cargo fmt`, `cargo clippy`, `cargo test`, release build). |
| Node.js / npm | **Not required by the CLI** | Needed only when a selected optional skill or MCP server declares it (for example Playwright, REA, Brag, or the security-audit skill validators). |
| Git | **Optional** | Required only when installing skills pinned to upstream commits. |
| PowerShell | **Supported** | Security-hook inspection and CLI usage. |
| `cmd.exe` | **Supported** | Security-hook inspection and CLI usage. |
| Git Bash/MSYS | **Supported** | Security-hook inspection and CLI usage. |

## Agents

| Agent | Status | Supported surface |
|-------|--------|-------------------|
| OpenCode | **Supported** | Global skills, 13 managed specialist agents, MCP entries, security hooks, workflow slash commands, SDD/TDD workflows. |
| Codex | **Supported** | Global skills, 13 managed specialist agents, MCP entries, security hooks, workflow user skills, SDD/TDD workflows. Custom slash prompts are not supported. |
| Other agents | **Unsupported** | No adapter is implemented. |

Codex custom slash prompts are deprecated upstream; Nix installs Codex user skills under `~/.agents/skills` instead. The skills invoke the same CLI workflow executor.

## Components and features

| Feature | Status | Scope |
|---------|--------|-------|
| Nix Core component lifecycle | **Supported** | Global install, update, backup, restore, and uninstall for `skill.nix-core`. |
| Skill catalog | **Supported** | 19 skills: 7 pinned external Git skills plus 12 bundled skills embedded in the binary; global OpenCode and Codex targets. See [skill catalog](skill-catalog.md). |
| Specialist agent catalog | **Supported** | 13 managed agents for OpenCode/Codex, including orchestrator, skill runner, stack advisors, and domain specialists. |
| Optional MCP integrations | **Supported** | Playwright, CodeGraph, Engram, REA, and Context7; global; prerequisites apply. |
| SDD/TDD workflows | **Supported** | Independently configurable, project-keyed records under the Nix home, CLI execution. |
| Workflow command catalog | **Supported** | 7 commands: `/new-feat`, `/refactor`, `/new-idea`, `/new-project`, `/araxys`, `/security-audit`, `/new-startup`; global OpenCode commands and Codex user skills. |
| Blind-judge evaluation | **Supported** | Isolated context groups, five neutral evaluators, bounded synthesis; not a process sandbox. |
| Security hooks | **Supported, advisory** | Opt-in, global, Windows shells; not a sandbox. |
| Configuration and doctor | **Supported** | Global `config.json`, stack preferences, diagnostic report. |
| Release checksums | **Supported** | SHA-256 manifest and verification; integrity only. |
| Release signing | **Not implemented** | No key infrastructure or trust root. |
| Global configuration | **Supported** | State, config, managed records, and agent surfaces live under the Nix home and global agent config directories. |
| Project-local installation | **Unsupported** | Component, skill, agent, MCP, workflow-command, and hook operations are global. |
| Automatic state migration | **Unsupported** | Unsupported schemas are rejected. |
| Sandboxing | **Unsupported** | Hooks and blind-judge evaluation are advisory boundaries, not sandboxes. |
| AI-backed reviewer execution | **Unsupported** | The reviewer command remains heuristic. |
| Legacy TypeScript/npm CLI | **Retired** | Replaced by the Rust `nix-core` + `nix-ai` workspace. |

## Compatibility contract

- Stack state schema: `1`.
- Global configuration: `config.json` under the Nix home, partial, unknown keys ignored.
- Component upgrade: higher version only; downgrade and same-version replacement refused.
- Release artifact: staged `dist/` tree (`nix-ai.exe`) plus `release-manifest.json`.
- Manifest runtime: `rust-stable`.
- Supported platform: Windows.
- Supported agents: OpenCode and Codex.

## Evidence

- Core module suites: `crates/nix-core/tests/*.rs` (config, stack, reviewers, architecture, tasks, skills, components, MCP, agents, workflows, commands, judgment, security, release).
- CLI integration journeys: `crates/nix-ai/tests/cli.rs`.
- Scripted TUI journeys and layout contracts: `crates/nix-ai/tests/tui.rs`.
- Release manifest and verification: `crates/nix-core/tests/release_tests.rs` and `crates/nix-ai/tests/cli.rs`.
- Full release gate: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, `cargo build --release --locked`, then `release:manifest` and `release:verify`.
- Manual interactive TUI checklist: [installation guide](installation.md#clean-machine-acceptance-checklist).

## Related documents

- [Installation and first run](installation.md)
- [Release and compatibility](release.md)
- [Component catalog](../agents/component-catalog.md)
- [Security hooks](../agents/security-hooks.md)
- [Skill catalog](../agents/skill-catalog.md)
- [Skill compatibility](skill-compatibility.md)
- [Roadmap](roadmap.md)
