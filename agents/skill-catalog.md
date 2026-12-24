# Skill Catalog and Installation

Nix installs selected skills globally into agent skill directories. The catalog (`crates/nix-core/src/skills/catalog.rs`) contains 51 entries: 21 pinned external skills fetched from upstream commits and 30 bundled Nix skills compiled into `nix-ai.exe`. External skill trees are never vendored, so the catalog cannot drift into a stale copy.

## Catalog format

Every entry declares:

| Field | Meaning |
|-------|---------|
| `id` | Stable catalog identity and install directory name. |
| `name`, `description` | What the skill does and when it applies. |
| `source` | Either a Git repository, exact commit SHA, skill path and license path, or a bundled `skills/<id>` path embedded in the binary. |
| `license`, `version` | License verified at the pinned ref or bundled skill metadata, and the upstream version. |
| `dependencies` | Optional runtime tools, commands, files and network context reported by preview/status. They are never blocking install gates. |
| `compatibleAgents` | `opencode`, `codex`, or both. |
| `installPaths` | Global target path per agent. |
| `updatePolicy` | `pinned`: the ref advances only through a reviewed catalog change. |
| `stackTags` | Reviewable mapping into [`skill-compatibility.md`](skill-compatibility.md). |

## Pinned external skills

### Original curated set

| Id | Upstream | Pinned ref | Path | License | Version |
|----|----------|------------|------|---------|---------|
| `brag` | `latent-spaces/brag` | `069432cac935ed1895859df201c31436c07fb74e` | `skills/brag` | MIT | `0.4.0` |
| `grafana-k6` | `grafana/skills` | `cc33318b60a7fbc2c69a25122164baf00e805f79` | `skills/grafana-k6/k6` | Apache-2.0 | `main@cc33318` |
| `security-audit` | `cloudflare/security-audit-skill` | `c1c8a8c1471069fb0e188eeaff69b8e8db6564a8` | `skills/security-audit` | MIT | `main@c1c8a8c` |
| `rea` | `morluto/rea` | `160d821ac9a0310afcb8d1fc427862dd6508add5` | `.agents/skills/reverse-engineer-anything` | MIT | `6.8.0` |
| `emil-design-eng` | `emilkowalski/skills` | `2d228630ba1446365f614a108cb8252f1feda202` | `skills/emil-design-eng` | MIT | `main@2d22863` |
| `design-taste-frontend` | `Leonxlnx/taste-skill` | `6010f91a9935f1c167dfc500fb1a475681892e6b` | `skills/taste-skill` | MIT | `2.0.0-experimental` |
| `accessibility` | `addyosmani/web-quality-skills` | `afa8da942115f2961fdbfa80807ea0b232ff6c00` | `skills/accessibility` | MIT | `2.0` |

### Curated ECC stack subset

Pinned to `affaan-m/ECC` commit `bf100d562a6643406a67a0ec3c63a6b68058112f` (version `2.2.3`, MIT). This is a reviewed opt-in subset, never the full 328-skill catalog.

| Id | Path | Focus |
|----|------|-------|
| `rust-patterns` | `skills/rust-patterns` | Idiomatic Rust patterns |
| `rust-testing` | `skills/rust-testing` | Rust test patterns |
| `typescript-patterns` | `skills/typescript-patterns` | Strict TypeScript patterns |
| `react-patterns` | `skills/react-patterns` | React composition/state |
| `react-testing` | `skills/react-testing` | Behavior-first React tests |
| `frontend-patterns` | `skills/frontend-patterns` | Frontend/web performance |
| `fastapi-patterns` | `skills/fastapi-patterns` | FastAPI layout and async endpoints |
| `python-testing` | `skills/python-testing` | pytest and deterministic fixtures |
| `security-review` | `skills/security-review` | Auth, input, secrets, API review |
| `verification-loop` | `skills/verification-loop` | Build/lint/test verification discipline |
| `e2e-testing` | `skills/e2e-testing` | User-visible browser/e2e tests |
| `api-design` | `skills/api-design` | Contracts, validation, versioning |
| `database-migrations` | `skills/database-migrations` | Safe migrations and rollback |
| `postgres-patterns` | `skills/postgres-patterns` | Postgres schema/query patterns |

## Bundled skill library

Bundled skills are embedded in `nix-ai.exe` from `skills/`, so installing them needs no repository checkout or network. The original 12 and the eight Product Visualization Studio skills are Apache-2.0; the Nix-authored `0.3.0` skills (`phoenix`, `agent-browser`, `blind-judge`, `rdd`, `judgment-day`, delivery workflow skills) are MIT and version `1.0.0`.

| Id | Focus |
|----|-------|
| `phoenix` | Phoenix host capabilities, MCPs, ownership and limits |
| `agent-browser` | Safe pinned browser automation: sessions, snapshots/refs, HTTP reads, MCP core tools |
| `blind-judge` | Isolated pro/con idea evaluation |
| `rdd` | Receipt-Driven Development review transaction |
| `judgment-day` | Blind dual adversarial review with scoped fix/re-judgment |
| `work-unit-commits` | Reviewable commits with behavior/tests/docs together |
| `branch-pr` | Branch and PR preparation following destination policy |
| `chained-pr` | Stacked/feature-branch chained PR slices |
| `comment-writer` | Warm, direct collaboration comments |
| `cognitive-doc-design` | Low-cognitive-load docs |
| `python-fastapi` | FastAPI APIs with uv/pydantic/pytest |
| `araxys-integration` | Consumer-only Araxys integration |
| `craft-assets` | Hyperframes motion and PhotoCraft image assets |
| `rust-stack` | Rust framework selection |
| `go-stack` | Go framework selection |
| `csharp-stack` | C#/.NET stack selection |
| `cpp-stack` | C++ toolchain selection |
| `python-stack` | Python framework selection |
| `css-stack` | CSS strategy selection |
| `javascript-stack` | JavaScript stack selection |
| `typescript-stack` | TypeScript stack selection |
| `startup-tank` | Isolated investor-panel startup evaluation |
| `visualization-pm` | Product visualization program PM: WBS, scorecard, G0/G1/A1 gates |
| `forge-modeler` | sculta-forge geometry: SubD, creases, gaps, detail libraries |
| `render-engineer` | sculta-pbr renderer: PBR, clearcoat, lighting, passes, determinism |
| `lookdev-artist` | PBR materials, textures, decals, HDRI/sets, lighting presets |
| `asset-producer` | Final render assets, manifest, hashes, web exports |
| `web-experience-pm` | Web program PM: benchmark patterns, feature matrix, W1/G2 |
| `web-experience-designer` | Product page UX: configurator, 360, hotspots, gallery, ficha |
| `configurator-engineer` | Offline manifest-driven page, color swap, accessible interactions |

## Profiles

`nix-ai skill:profiles` lists curated selection sets. `skill:profile --name=<profile> --agent=opencode|codex --root=. [--preview] --yes` previews or installs them; each skill still previews and records its own ownership.

- `stack`: stack-aligned Nix + ECC skills for Rust/Tauri, TypeScript/React/Vite/Tailwind, Python/FastAPI, API/database, security, verification and e2e.
- `workflow`: `rdd`, `judgment-day`, `work-unit-commits`, `branch-pr`, `chained-pr`, `comment-writer`, `cognitive-doc-design`, `blind-judge`.
- `phoenix`: `phoenix` host skill.

## Install locations

| Agent | Directory | Discovery |
|-------|-----------|-----------|
| OpenCode | `<opencode-config-directory>/skills/<id>/` | OpenCode global skills |
| Codex | `~/.agents/skills/<id>/` (or `$CODEX_HOME` equivalent) | Codex user skills |

Catalog installs are global. `skill:new --scope=project` writes a new project-local skill under `.opencode/skills/<id>/` or `.agents/skills/<id>/`.

## Commands

```text
nix-ai skill:list
nix-ai skill:profiles
nix-ai skill:profile --name=phoenix --agent=codex --root=. [--preview] --yes
nix-ai skill:status --root=.
nix-ai skill:preview --id=brag --agent=codex --root=.
nix-ai skill:install --id=brag --agent=codex --root=. --yes
nix-ai skill:adopt   --id=brag --agent=codex --root=. --yes
nix-ai skill:update  --id=brag --agent=codex --root=. --yes
nix-ai skill:remove  --id=brag --agent=codex --root=. --yes
nix-ai skill:new     --id=release-notes --scope=project --agent=codex --root=.
```

`--source=<dir>` reads a local skill directory instead of fetching the pin or embedded asset; preview still shows catalog provenance.

## Ownership and safety

| Situation | Preview | Install | Update | Remove |
|-----------|---------|---------|--------|--------|
| No directory, no record | `install` | writes the tree | refuses | refuses |
| Managed and matches record/catalog | `already-current` | no-op | rewrites | removes |
| Managed and catalog version/ref changed | `update` | rewrites + record | rewrites | removes |
| Managed but edited outside Nix | `conflict` | refuses | restores reviewed tree | refuses |
| Directory exists without a Nix record | `conflict` | `skill:adopt` when content identical | refuses | refuses |
| Agent incompatible | `incompatible` | refuses | refuses | refuses |

Installation refuses path traversal, symlinks, non-regular files, duplicate files and trees without `SKILL.md`. Ownership is recorded in `<nix-home>/managed/skills.json`.

## Declared runtime tools

Dependencies are optional context, never install gates: `brag` (Node 22+, FFmpeg, npx; optional uv), `grafana-k6` (k6), `security-audit` (Node), `rea` (Node 22.23.4+/24.22.1+/26.12.1+, npm), `agent-browser` (Node 22+, npx; optional Chrome for Testing or system Chrome), `design-taste-frontend` (Node 22+, Chrome/Edge/Chromium), `accessibility` (lighthouse/npx), `craft-assets` (npx, FFmpeg/FFprobe, photocraft-cli).

## Update policy and limits

The catalog is pinned; update requires a reviewed catalog change. External installs need network + `git`; bundled installs work offline. ECC/Gentle-AI material keeps its MIT provenance in catalog metadata and is not a wholesale vendor copy. Broad ECC coverage remains opt-in/discoverable; no automatic install of the full catalog.
