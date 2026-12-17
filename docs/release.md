# Release and compatibility

Nix is a Rust workspace that builds one native binary, `nix-ai.exe`, plus a staged `dist/` directory with a SHA-256 checksum manifest. The release process is intentionally small: build, stage, hash, verify, publish the release artifacts, and record the supported compatibility contract. The npm publishing pipeline from the retired TypeScript prototype is no longer used.

## Versioning

- The release version comes from the workspace `Cargo.toml` (`version = "0.2.1"`), and `project_metadata().version` reads the compiled `CARGO_PKG_VERSION`. They cannot drift.
- The project is pre-1.0, so a minor release may include breaking changes; patch releases are intended to be compatible.
- `nix-ai --version` and `nix-ai version` print the CLI version. `nix-ai doctor` also reports it.

## Build and manifest

```powershell
cargo build --release --locked
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item .\target\release\nix-ai.exe .\dist\nix-ai.exe -Force
.\target\release\nix-ai.exe release:manifest --root=. --dist=dist
.\target\release\nix-ai.exe release:verify --root=. --dist=dist --manifest=dist/release-manifest.json
```

`release:manifest`:

1. scans the staging directory (`dist/` by default) recursively;
2. records every regular file with its POSIX-relative path, byte count, and SHA-256;
3. sorts file entries by path;
4. writes `dist/release-manifest.json`.

The manifest itself is excluded from the hash list. Symlinks and unsupported file types are rejected rather than silently included.

The manifest records:

- schema version `1`;
- package name `nix-ai-stack`;
- binary version;
- generation timestamp;
- compatibility contract: stack state schema `1`, config file `config.json`, runtime `rust-stable`, Windows platform, OpenCode and Codex agents;
- the hashed file list.

To inspect without writing:

```powershell
.\target\release\nix-ai.exe release:manifest --root=. --dist=dist --json
```

To verify a manifest against a different build directory:

```powershell
.\target\release\nix-ai.exe release:verify --root=. --dist=dist --manifest=dist/release-manifest.json
```

The verify command reports `missing`, `modified`, and `extra` files and exits non-zero when any difference exists. `--json` prints the machine-readable result.

## Signing status

**Release signing is not implemented.** This repository has no signing key infrastructure, key custody process, or published public key. The SHA-256 manifest detects accidental corruption and drift; it does not prove authenticity and does not protect against an attacker who can replace both the files and the manifest.

Do not describe these checksums as signatures or as a supply-chain guarantee. A future signing design must define key ownership, rotation, verification, and the trust root before it is advertised.

## Packaging

The release artifact is the native Windows binary plus its manifest:

```text
dist/
├── nix-ai.exe
└── release-manifest.json
```

There is no npm package, Node.js runtime dependency, or consumer install lifecycle script for the CLI. The binary is self-contained and reads its embedded agent, skill, and security-hook assets at runtime.

Release artifacts are published as GitHub Release assets for the tagged version. Pushing a `v*` tag runs the Rust release workflow: it checks out the tagged source, runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, builds the release binary, stages it under `dist/`, generates and verifies the SHA-256 manifest, and uploads the artifacts. A failing check blocks the release before any artifact is uploaded.

Manual release check from a clean checkout:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

## Upgrade compatibility policy

### Stack state

- Current schema: `1`.
- The loader rejects an unsupported schema with a validation error. It does not guess at a migration.
- Every successful state save copies the previous file to `<state>.bak` before writing the new state.
- A failed write restores the backup.

### Global configuration

- File name: `config.json` under the Nix home (`NIX_AI_HOME`, otherwise `%APPDATA%\Nix AI Stack` on Windows).
- The file is optional and read as a partial configuration; missing fields use defaults.
- Unknown keys are ignored, which keeps older builds forward-compatible with newer configuration files.
- Configuration initialization writes only the global file.

### Components

- Component identity is the manifest `id`.
- An update requires a higher version than the installed owner record.
- Downgrades and same-version content replacements are refused.
- Managed content is verified against the owner record before update, backup, restore, or uninstall.
- Backups live under `<nix-home>/backups/components` and can restore a previous version after an uninstall.
- A hard process kill can leave an unowned partial directory. The component installer cleans up failures it detects during the write, but manual review is required after an interrupted process.

### Runtime and targets

- Runtime: native Rust binary (`runtime: "rust-stable"` in the manifest); no Node.js/npm runtime is required for the CLI.
- Windows is the only verified platform for this release.
- OpenCode and Codex are the only verified agents.
- Codex custom slash prompts remain unsupported because they are deprecated upstream; Codex receives workflow user skills under `~/.agents/skills` instead.
- Security hooks are advisory and opt-in, not a sandbox. Their runtime assets are JavaScript modules executed by the supported agents' hook systems, not by the Nix CLI.

### Upgrades

- `nix-ai upgrade` uses `NIX_AI_UPGRADE_COMMAND` when the distribution configures one. Without it, it reports the manual replacement path instead of guessing a remote registry.
- `NIX_AI_LATEST_VERSION` may supply the target version for display; without it the update screen reports the version as unavailable.
- A replaced binary reports its own version with `nix-ai --version`.

## Release checklist

Run from a clean source checkout:

1. Confirm `Cargo.toml` holds the release version and `Cargo.lock` is committed.
2. `cargo fmt --all -- --check`
3. `cargo clippy --workspace --all-targets -- -D warnings`
4. `cargo test --workspace --locked`
5. `cargo build --release --locked`
6. Stage `target\release\nix-ai.exe` under `dist\`, run `release:manifest`, and run `release:verify`
7. Complete the [clean-machine acceptance checklist](installation.md#clean-machine-acceptance-checklist)
8. Confirm documentation matches observed behavior
9. Confirm the worktree contains no unintended release artifacts
10. Record the version, manifest checksum, and known limitations

## Rollback

- **Component:** `component --action=backup`, then `uninstall`, then `restore --backup=<id>`.
- **Stack state:** restore the `.bak` file only after confirming it is the intended previous state.
- **Binary:** replace `nix-ai.exe` with the previous release artifact and confirm with `nix-ai --version`. Checksums verify the artifact you built or downloaded; they do not provide a trusted history.

## Known limitations

- No separate digital-signing key is configured; the local SHA-256 manifest is not a signature.
- No macOS or Linux verification.
- No automatic migration for unsupported stack-state schemas.
- No project-local installation mode; component, skill, agent, MCP, and security-hook operations are global.
- No sandbox for hooks or blind-judge evaluation.
- No non-interactive `install --preset` for unattended configuration; the TUI and the per-resource CLI commands are the only configuration surfaces.
- Automatic self-update requires a distribution-provided `NIX_AI_UPGRADE_COMMAND`.
