# Skill Catalog and Installation

Nix installs selected skills globally into agent skill directories. The catalog contains 19 entries: 7 pinned external skills fetched from upstream commits, and 12 bundled skills compiled into the `nix-ai` binary. It does not vendor external skill trees, so the catalog cannot drift into a stale copy.

## Catalog format

Every entry in `crates/nix-core/src/skills/catalog.rs` declares:

| Field | Meaning |
|-------|---------|
| `id` | Stable catalog identity and install directory name. |
| `name`, `description` | What the skill does and when it applies. |
| `source` | Either a Git repository, exact commit SHA, skill path, and license path, or a bundled `skills/<id>` path embedded into the binary. |
| `license`, `version` | License verified at the pinned ref or bundled license marker, and the upstream version or version marker. |
| `dependencies` | Optional runtime tools, commands, files, and network needs reported by preview/status. They are never blocking install prerequisites. |
| `compatibleAgents` | `opencode`, `codex`, or both. |
| `installPaths` | Global target path per agent. |
| `updatePolicy` | `pinned`: the ref advances only through a reviewed catalog change. |
| `stackTags` | Reviewable mapping into [`skill-compatibility.md`](skill-compatibility.md). |

## Pinned external skills

| Id | Upstream | Pinned ref | Path | License | Version |
|----|----------|------------|------|---------|---------|
| `brag` | `latent-spaces/brag` | `069432cac935ed1895859df201c31436c07fb74e` | `skills/brag` | MIT | `0.4.0` |
| `grafana-k6` | `grafana/skills` | `cc33318b60a7fbc2c69a25122164baf00e805f79` | `skills/grafana-k6/k6` | Apache-2.0 | `main@cc33318` |
| `security-audit` | `cloudflare/security-audit-skill` | `c1c8a8c1471069fb0e188eeaff69b8e8db6564a8` | `skills/security-audit` | MIT | `main@c1c8a8c` |
| `rea` | `morluto/rea` | `160d821ac9a0310afcb8d1fc427862dd6508add5` | `.agents/skills/reverse-engineer-anything` | MIT | `6.8.0` |
| `emil-design-eng` | `emilkowalski/skills` | `2d228630ba1446365f614a108cb8252f1feda202` | `skills/emil-design-eng` | MIT | `main@2d22863` |
| `design-taste-frontend` | `Leonxlnx/taste-skill` | `6010f91a9935f1c167dfc500fb1a475681892e6b` | `skills/taste-skill` | MIT | `2.0.0-experimental` |
| `accessibility` | `addyosmani/web-quality-skills` | `afa8da942115f2961fdbfa80807ea0b232ff6c00` | `skills/accessibility` | MIT | `2.0` |

The external skill paths were verified at their pinned commits when the catalog was authored. External installs require network access and `git`.

## Bundled skill library

Bundled skills are embedded in `nix-ai.exe` from `skills/`, so installing them needs no repository checkout or network access. All are Apache-2.0 and version `1.0.0` in the catalog.

| Id | Focus |
|----|-------|
| `python-fastapi` | Async FastAPI APIs with explicit Pydantic validation, `uv`, and pytest conventions. |
| `araxys-integration` | Consumer-only Araxys integration for FastAPI applications. |
| `craft-assets` | Hyperframes motion bundles and PhotoCraft image-edit asset recipes. |
| `rust-stack` | Rust framework selection from installed crates. |
| `go-stack` | Go framework selection from module and lockfile. |
| `csharp-stack` | C#/.NET stack selection from the project file. |
| `cpp-stack` | C++ toolchain selection from build files. |
| `python-stack` | Python framework selection from lockfiles. |
| `css-stack` | CSS strategy selection from the build pipeline. |
| `javascript-stack` | JavaScript stack selection from `package.json`. |
| `typescript-stack` | TypeScript stack selection from `tsconfig` and lockfile. |
| `startup-tank` | Isolated investor-panel evaluation for startup ideas. |

## Install locations

| Agent | Directory | Discovery |
|-------|-----------|-----------|
| OpenCode | `<opencode-config-directory>/skills/<id>/` | OpenCode global skills |
| Codex | `~/.agents/skills/<id>/` (or `$CODEX_HOME` user skills equivalent) | Codex user skills |

Skill catalog installs are global. `skill:new --scope=project` writes a new project-local skill under `.opencode/skills/<id>/` or `.agents/skills/<id>/`.

## Commands

```text
nix-ai skill:list
nix-ai skill:status --root=.
nix-ai skill:preview --id=brag --agent=codex --root=.
nix-ai skill:install --id=brag --agent=codex --root=. --yes
nix-ai skill:adopt   --id=brag --agent=codex --root=. --yes
nix-ai skill:update  --id=brag --agent=codex --root=. --yes
nix-ai skill:remove  --id=brag --agent=codex --root=. --yes
nix-ai skill:new     --id=release-notes --scope=project --agent=codex --root=.
```

`--agent` accepts `opencode` or `codex`. Mutating install/adopt/update/remove actions require `--yes`.

`skill:install` for a pinned external skill fetches the exact pinned commit with `git fetch --depth 1`, copies the selected skill directory plus the repository `LICENSE` (and `NOTICE` when declared), and records file hashes in `<nix-home>/managed/skills.json`. For a bundled skill it reads the embedded skill directory from the binary and records the same ownership data.

`--source=<dir>` is an explicit development or authoring override that reads a local skill directory instead of fetching the pin or embedded asset. The preview still shows the catalog provenance; use it for local skill development, not for normal installs.

## Ownership and safety

| Situation | Preview | Install | Update | Remove |
|-----------|---------|---------|--------|--------|
| No directory, no record | `install` | writes the tree | refuses (not managed) | refuses (not managed) |
| Managed and matches the record and catalog | `already-current` | no-op | rewrites | removes |
| Managed and catalog version/ref changed | `update` | rewrites and updates the record | rewrites | removes |
| Managed but edited outside Nix | `conflict` | refuses | restores the reviewed tree | refuses |
| Directory exists without a Nix record | `conflict` | refuses | refuses | refuses |
| Directory matches the catalog content exactly, no record | `install` | `skill:adopt` claims it and adds a record | refuses | refuses |
| Agent not compatible | `incompatible` | refuses | refuses | refuses |
| Required dependency missing | `install` with `missing` | refuses | — | — |

Installation refuses path traversal, symlinks, non-regular files, duplicate files, and trees without `SKILL.md`. `skill:adopt` claims an unmanaged directory only when every file is identical to what Nix would install; any difference or extra file is reported as a conflict.

## Declared runtime tools

These are reported by preview/status as optional context; they do not block installation:

| Skill | Declared tools |
|-------|----------------|
| `brag` | Node.js 22+, FFmpeg, `npx`; optional `uv` for custom music cues |
| `grafana-k6` | `k6` v2.0+ |
| `security-audit` | Node.js for findings/coverage validators |
| `rea` | Node.js 22.23.4+, 24.22.1+, or 26.12.1+; npm |
| `design-taste-frontend` | Node.js 22+, Chrome/Edge/Chromium; network for reference images |
| `accessibility` | `lighthouse` or `npx` |
| `craft-assets` | `npx`, FFmpeg/FFprobe, `photocraft-cli` |

## Update policy

The catalog is pinned. Updating an external skill means changing its `ref` and `version` in a reviewed catalog change, then running `skill:update` in each project. `skill:update` never follows upstream `main` on its own. Bundled skills update with a new `nix-ai` release.

## Current limits

- Downloading an external skill requires network access and `git`.
- The installer copies skill files; it does not execute setup scripts or install toolchains.
- `security-audit` is supported on OpenCode and Codex; parallel sub-agents provide its full audit workflow.
- The REA skill provides workflow guidance; install the separate REA MCP integration to expose its analysis tools to the agent.
- The catalog records provenance but does not re-verify upstream content signatures.
