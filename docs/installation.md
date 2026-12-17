# Install and configure Nix

Install the native `nix-ai` CLI, then use its interactive TUI to configure the AI tools you want. The TUI previews global targets and asks before each change; optional MCPs and security hooks are never silently enabled.

## Supported baseline

- **Operating system:** Windows 10 or Windows 11. Other platforms are not verified for the supported release.
- **Shell:** Windows PowerShell 5.1, `cmd.exe`, or Git Bash/MSYS.
- **Runtime:** none for the CLI itself. `nix-ai` is a single native Rust binary built with the stable Rust toolchain (`rustc` 1.100.1 was used for this port) and has no Node.js or npm runtime dependency.
- **Agents:** OpenCode and Codex. Additional agent adapters are not implemented.
- **Repository tools:** Git is required only when installing skills that are pinned to an upstream commit. Node.js/npm are required only by specific optional skills and MCP servers that declare them.

The authoritative compatibility record is the release manifest and the [support matrix](support-matrix.md).

## Install a release binary

Download the Windows release artifact from GitHub Releases:

```text
nix-ai.exe
release-manifest.json
```

Put `nix-ai.exe` in a directory on your user `PATH` (for example `%USERPROFILE%\bin`), open a new terminal, and confirm:

```powershell
nix-ai --version
```

Verify the downloaded artifact against the published SHA-256 manifest before using it. The manifest detects corruption or drift; it is not a signature.

## Build from source

You need the stable Rust toolchain (with `rustfmt` and `clippy` for the full release gate) and Git:

```powershell
git clone https://github.com/Samuel-Urrego/Nix.git nix
cd nix
cargo build --release --locked
.\target\release\nix-ai.exe --version
```

Copy `target\release\nix-ai.exe` onto your `PATH` if you want to invoke it as `nix-ai`. No npm package or Node.js runtime is needed to build or run the CLI.

### Prerequisites for source development

```powershell
rustc --version    # stable toolchain
cargo --version
rustfmt --version
cargo clippy --version
git --version      # only for pinned external skills
```

## Configure from the TUI

`nix-ai` without arguments opens the TUI. From there you can:

- choose OpenCode or Codex as a preferred target;
- preview and install Nix specialist agents, reusable skills, and workflow commands;
- preview and configure optional MCP integrations, including their prerequisites and network behavior;
- independently enable SDD/TDD preferences; and
- explicitly opt into or manage the advisory security hooks.

Each manager reuses Nix's ownership checks, previews the affected paths, and asks before writing. Unmanaged agent, skill, command, or MCP configuration is preserved. A saved agent preference is not itself an installation.

When the TUI closes, verify the setup with:

```powershell
nix-ai doctor
nix-ai agent:status
nix-ai skill:status
nix-ai mcp:status
```

Optional Git-based skills can download pinned upstream content during installation. MCPs that use `npx` may download their package on first run. Security hooks remain opt-in and advisory; they are not a sandbox.

## Source development

Run the CLI or TUI directly from a checkout:

```powershell
cargo run -p nix-ai -- --version
cargo run -p nix-ai -- doctor --root=.
cargo run -p nix-ai --
```

The workspace has two crates:

- `crates/nix-core`: `nix-core` library with config, contracts, reviewers, skills, agents, MCP adapters, workflows, judgment, security, and release manifest logic.
- `crates/nix-ai`: `nix-ai` binary with CLI command dispatch, rendering, the TUI, and the keyboard/screen runtime.

Run the release gate with:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release --locked
```

## Install the Nix Core component

```powershell
nix-ai component --action=preview --component=skill.nix-core --root=.
nix-ai component --action=install --component=skill.nix-core --root=. --yes
```

The install writes only to the global Codex user-skill directory:

```text
~/.agents/skills/nix-core/SKILL.md
~/.agents/skills/nix-core/.nix-ai-managed.json
```

Mutating actions require `--yes`. Nix refuses to overwrite an unowned target or content it does not manage.

## Phoenix host awareness

When Nix runs inside Phoenix, inspect the host read-only:

```powershell
nix-ai phoenix:status --root=. [--json]
nix-ai doctor --root=.
```

It reports `.phoenix/tasks.md`, `.phoenix/notes.md`, `phoenix-settings.json`, `PHOENIX_PROJECT_DIR`, and `phoenix-tasks`/`phoenix-debug` MCP registrations. Nix reserves `phoenix-*` MCP names and preserves them across its own `opencode.json` edits; it never edits Phoenix project state. Install the bundled Phoenix guide when you want the agent to know the current host surface:

```powershell
nix-ai skill:profile --name=phoenix --agent=opencode --root=. --preview
nix-ai skill:profile --name=phoenix --agent=opencode --root=. --yes
```

Use the `phoenix` skill from any OpenCode/Codex session hosted by Phoenix; it maps chat, editor, preview, component catalog, Git, Parallel, Worktrees, Android, Debug/`phoenix-debug`, Database, Skills, Run, Notes, Terminal and Tasks/`phoenix-tasks`.

## Optional global setup

Security hooks are opt-in and advisory, not a sandbox; the static scan and sensitive-path policy are read-only diagnostics:

```powershell
nix-ai security:hooks --action=preview --root=.
nix-ai security:hooks --action=install --root=. --yes
nix-ai security:scan --root=. [--json]
```

Curated skill profiles (`stack`, `workflow`, `phoenix`):

```powershell
nix-ai skill:profiles
nix-ai skill:profile --name=stack --agent=opencode --root=. --preview
```

Deterministic review transactions and Judgment Day:

```powershell
nix-ai review:start --title="Harden CLI contract" --root=. --yes
nix-ai judgment:start --title="Blind review" --root=. --yes
```

See [RDD review and Judgment Day contracts](../agents/review-transactions.md) and [Phoenix host integration](../agents/phoenix-host.md) for the full state machine and MCP boundaries.

Enable SDD and/or TDD independently:

```powershell
nix-ai workflow:configure --sdd=on --tdd=on --yes
nix-ai workflow:status
```

Optional MCP integrations, specialist agents, and skills:

```powershell
nix-ai mcp:list
nix-ai mcp:preview --id=codegraph --agent=opencode --root=.
nix-ai mcp:install --id=codegraph --agent=opencode --root=. --yes

nix-ai agent:list
nix-ai agent:preview --id=rust-specialist --agent=codex --root=.
nix-ai agent:install --id=rust-specialist --agent=codex --root=. --yes

nix-ai skill:list
nix-ai skill:preview --id=brag --agent=codex --root=.
nix-ai skill:install --id=brag --agent=codex --root=. --yes
```

OpenCode slash commands and Codex workflow skills for the workflow catalog:

```powershell
nix-ai workflow:install-commands --agent=opencode --root=. --yes
nix-ai workflow:install-commands --agent=codex --root=. --yes
```

Codex custom slash prompts are deprecated upstream and are not used. Codex receives user skills under `~/.agents/skills` that invoke the same CLI executor.

## Diagnose

```powershell
nix-ai doctor --root=.
nix-ai phoenix:status --root=. [--json]
nix-ai component --action=list-backups --component=skill.nix-core --root=.
nix-ai security:hooks --action=status --root=.
nix-ai security:scan --root=. [--json]
nix-ai workflow:status
nix-ai review:list --root=. [--json]
nix-ai judgment:list --root=. [--json]
nix-ai mcp:status --root=.
nix-ai agent:status --root=.
nix-ai skill:status --root=.
```

`doctor` reports the stack-state schema, configuration source, workflow settings, reviewer sources, and release compatibility. An invalid stack-state file is reported as invalid; Nix does not silently replace it.

## Update the CLI

```powershell
nix-ai upgrade
```

Automatic self-update depends on the distribution channel. A deployment can set `NIX_AI_UPGRADE_COMMAND` to the exact updater command (for example a package-manager or release-download invocation); `nix-ai upgrade` prints that command, runs it, and reports its exit status. Without `NIX_AI_UPGRADE_COMMAND`, the command fails honestly with the manual reinstall path instead of guessing a registry that does not publish this binary.

`NIX_AI_LATEST_VERSION` may be set by the distribution to report the available target version. Without it, the update screen reports `latest published version (registry unavailable)` and never invents a version. Replace `nix-ai.exe` with the new release artifact to upgrade manually, then confirm with:

```powershell
nix-ai --version
```

## Update a managed component

```powershell
nix-ai component --action=preview --component=skill.nix-core --root=.
nix-ai component --action=update --component=skill.nix-core --root=. --yes
```

Upgrade rules:

- An update requires a higher component version.
- A downgrade is refused.
- A same-version replacement with different content is refused.
- Stack state schema 1 is current. An unsupported schema is rejected with a clear error instead of being migrated implicitly.
- `config.json` under the Nix home is read as a partial configuration; unknown keys are ignored for forward compatibility.

## Backup, restore, and rollback

Create a backup before a risky change:

```powershell
nix-ai component --action=backup --component=skill.nix-core --root=. --yes
nix-ai component --action=list-backups --component=skill.nix-core --root=.
```

Roll back by removing the managed component and restoring the backup:

```powershell
nix-ai component --action=uninstall --component=skill.nix-core --root=. --yes
nix-ai component --action=restore --component=skill.nix-core --backup=<backup-id> --root=. --yes
```

Backups live under `<nix-home>/backups/components`. A restore refuses to overwrite an existing managed target. Stack-state writes also keep a `.bak` copy of the previous state file.

## Remove

Remove the binary:

```powershell
Remove-Item <path-to-nix-ai.exe>
```

Remove only what Nix manages:

```powershell
nix-ai component --action=uninstall --component=skill.nix-core --root=. --yes
nix-ai security:hooks --action=uninstall --root=. --yes
nix-ai workflow:install-commands --agent=opencode --root=. --remove --yes
nix-ai mcp:remove --id=codegraph --agent=opencode --root=. --yes
nix-ai skill:remove --id=brag --agent=codex --root=. --yes
nix-ai agent:remove --id=rust-specialist --agent=codex --root=. --yes
```

Uninstall refuses to remove content that no longer matches the managed owner record. Use `skill:update`, `agent:update`, or `mcp:update` to restore managed content first, then remove it.

Removing a component does not delete user-owned files, unrelated agent configuration, backups, or stack state. Delete those manually only after reviewing them.

## Clean-machine acceptance checklist

Use a fresh Windows user profile or a disposable VM:

1. Confirm the `nix-ai.exe` release artifact and `release-manifest.json` are present, and verify the manifest before installing.
2. Put `nix-ai.exe` on `PATH` and confirm `nix-ai --version` reports the published version.
3. Run `nix-ai` and confirm the TUI opens.
4. In the TUI, preview and install one specialist, one skill, one command surface, and an optional MCP; verify a declined confirmation changes no files.
5. Confirm an existing unmanaged target is preserved and an unmet MCP prerequisite is reported.
6. Confirm security hooks remain disabled until explicitly enabled.
7. Run `nix-ai doctor` and the status commands for the selected integrations.
8. Run the release gate from a source checkout: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo build --release --locked`, then generate and verify a manifest for a staged `dist/`.
9. Confirm the [support matrix](support-matrix.md) matches what you observed.

The interactive TUI journey requires a real terminal. Automated TUI tests drive the TUI with a scripted driver and isolate user configuration under a temporary directory; the release journey covers CLI lifecycles separately.

## Troubleshooting

- **`nix-ai` is not recognized:** the directory containing `nix-ai.exe` is not on your `PATH`. Add the user directory, open a new terminal, or invoke the binary by full path.
- **`nix-ai upgrade` fails:** no automatic updater is configured, or the configured `NIX_AI_UPGRADE_COMMAND` failed. Run the printed command manually or download the new release binary and replace the old one.
- **`doctor` reports an invalid stack state:** inspect the file at the reported path. Restore the `.bak` only after confirming it is the intended previous state.
- **Install reports a conflict:** the target exists and is not owned by Nix, or its content differs. Back up and remove the target manually only after reviewing it.
- **Update refuses the version:** Nix refuses downgrades and same-version replacements. Publish a higher component version for a real upgrade.
- **Release verification fails:** a file is missing, modified, or extra. Regenerate the manifest only after confirming the change is intentional.
- **A hard process kill leaves a partial directory:** automatic cleanup covers failures detected during the write. A killed process can leave an unowned directory; review it and remove it manually before reinstalling.

## Related documents

- [Release and compatibility](release.md)
- [Support matrix](support-matrix.md)
- [Component catalog](../agents/component-catalog.md)
- [Security hooks](../agents/security-hooks.md)
- [Workflows](../agents/workflows.md)
- [MCP integrations](../agents/mcp-integrations.md)
- [Skill catalog](../agents/skill-catalog.md)
