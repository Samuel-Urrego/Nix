# Nix Agent Instructions

## Mission

Nix is a personal AI stack for disciplined software delivery. Its core foundations are SDD, strict TDD, reviewer workflows, Judgment Day, and persistent memory through Engram.

## Architecture rules

- Keep orchestration decisions centralized.
- Treat memory, review, and external tooling as adapters behind clear contracts.
- Do not couple workflow policy to a single implementation detail.
- Prefer small, composable project skills over giant generic prompts.

## Project layout

- `crates/nix-core` — Rust core library (config, reviewers, skills, agents, MCP, workflows, judgment, security, release)
- `crates/nix-ai` — native `nix-ai` CLI binary and TUI
- `skills/` — bundled project skills and templates embedded into the binary
- `agents/` — agent catalogs, role definitions, and specialization plans
- `docs/` — architecture, conventions, installation, release, and planning docs

## Skill creation rule

When a workflow becomes repeatable, encode it as a project skill instead of re-explaining it in chat.

Use `agents/skill-style-guide.md` as the normative guide for new project skills.

## Project skills

- `nix-core` (`skills/nix-core/SKILL.md`) — Nix architecture and safe-delivery conventions; activate for Nix AI Stack work.
- `blind-judge` (`skills/blind-judge/SKILL.md`) — isolated idea evaluation with pro/con groups and five neutral evaluators; optional decision support.
- `araxys-integration` (`skills/araxys-integration/SKILL.md`) — version-verified, consumer-only Araxys integration; never modifies the library repository.
- `python-fastapi` (`skills/python-fastapi/SKILL.md`) — uv, async FastAPI, explicit validation, and pytest conventions.
- `mcp-authoring` (`skills/mcp-authoring/SKILL.md`) — MCP tool contracts, input validation, side-effect boundaries, and adapter tests.
- `visualization-pm` (`skills/visualization-pm/SKILL.md`) — product visualization program PM: WBS, scorecard, G0/G1/A1 gates, handoff bus, risk log.
- `forge-modeler` (`skills/forge-modeler/SKILL.md`) — sculta-forge product geometry: SubD, creases, gaps, detail libraries, multi-view fitting.
- `render-engineer` (`skills/render-engineer/SKILL.md`) — sculta-pbr renderer: PBR, clearcoat/flakes, HDRI/GI, passes, determinism, tests and benchmarks.
- `lookdev-artist` (`skills/lookdev-artist/SKILL.md`) — PBR materials, textures, decals, HDRI and studio/street sets, lighting/camera presets, critique.
- `asset-producer` (`skills/asset-producer/SKILL.md`) — final render assets: hero, colors, 360, details, film, web exports, manifest and hashes.
- `web-experience-pm` (`skills/web-experience-pm/SKILL.md`) — web experience PM: benchmark patterns, feature matrix, W1/G2 gates.
- `web-experience-designer` (`skills/web-experience-designer/SKILL.md`) — product page UX/design: configurator, 360, hotspots, gallery, ficha, accessibility.
- `configurator-engineer` (`skills/configurator-engineer/SKILL.md`) — offline manifest-driven product page, real color swap, accessible interactions, tests.

## Agent strategy

- Use one core orchestrator.
- Add specialized agents by domain, not by hype.
- Create a dedicated agent only when the domain has stable constraints, repeated workflows, or non-trivial review heuristics.

## Language rule

Project artifacts default to English unless a specific artifact explicitly needs another language.
