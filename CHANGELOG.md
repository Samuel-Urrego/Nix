# Changelog

## Unreleased

### Added

- Bundled Product Visualization Studio skills (Apache-2.0, author Samuel Urrego, version 1.0): `visualization-pm`, `forge-modeler`, `render-engineer`, `lookdev-artist`, `asset-producer`, `web-experience-pm`, `web-experience-designer` and `configurator-engineer`, covering visualization program gates, sculta-forge geometry, sculta-pbr engineering, lookdev, asset production and the configurator product page.
- Corresponding Nix-catalog specialist agents (`visualization-pm`, `forge-modeler`, `render-engineer`, `lookdev-artist`, `asset-producer`, `web-experience-pm`, `web-experience-designer`, `configurator-engineer`) for OpenCode and Codex, each reporting to its PM/owner with handoff and visual-gate rules; specs added under `agents/specs/`.

### Changed

- Catalog expanded to 51 skills (21 pinned external, 30 bundled) and 28 managed agents.

## 0.3.0 — Phoenix-aware agent stack

### Added

- Phoenix host awareness: read-only `phoenix:status` and `doctor` detection (`.phoenix/`, tasks/notes/settings, `PHOENIX_PROJECT_DIR`, `phoenix-tasks`/`phoenix-debug` registrations), reserved `phoenix-*` MCP ownership and preservation tests.
- Bundled `phoenix` skill documenting every current Phoenix surface, agent-callable MCPs (`phoenix-tasks`, `phoenix-debug`), ownership boundaries, workflows and limits; `nix` primary prompt now includes `## Host: Phoenix`.
- Deterministic RDD review transactions (`review:start|freeze|assess|finding|correct|validate|ack|status|list`) under the Nix home project state with one bounded correction and acknowledgement hash.
- Judgment Day blind dual review (`judgment:start|record|fix|rejudge|status|list`) with two blind judges, at most two scoped fix/re-judgment rounds and deterministic escalation.
- Bundled Nix-authored skills: `phoenix`, `rdd`, `judgment-day`, `work-unit-commits`, `branch-pr`, `chained-pr`, `comment-writer`, `cognitive-doc-design`, `blind-judge`.
- Curated ECC catalog subset pinned to `affaan-m/ECC` (`rust-patterns`, `rust-testing`, `typescript-patterns`, `react-patterns`, `react-testing`, `frontend-patterns`, `fastapi-patterns`, `python-testing`, `security-review`, `verification-loop`, `e2e-testing`, `api-design`, `database-migrations`, `postgres-patterns`) plus `stack`, `workflow`, `phoenix` profiles and `skill:profiles`/`skill:profile`.
- Managed review/engineering roles: `explore`, `worker`, `verify`, `review-lens`, `review-refuter`, `review-validator`, `judgment-judge`.
- Unified safety diagnostics: `evaluate_sensitive_path`, `security:scan --root=. [--json]`, redacted secret findings, dangerous-command, wildcard shell-allow and unpinned-package rules.
- Docs: `agents/phoenix-host.md`, `agents/review-transactions.md`, updated README/installation/release/support matrix/catalog docs.
- Machine-readable `--json` output for `doctor`, `skill:status`, `skill:list`, `skill:profiles`, `agent:status`, `agent:list`, `mcp:status`, `mcp:list`, `workflow:status` and `security:hooks --action=status`, so a host UI such as Phoenix can render and manage the stack without parsing text.
- Optional `agent-browser` MCP integration pinned to `agent-browser@0.45.1` with the `core` tool profile and a Node.js 22+ prerequisite, plus a bundled `agent-browser` skill covering isolated sessions, accessibility snapshots/refs, HTTP reads, safe defaults and browser-runtime troubleshooting; both are surfaced by the Nix catalogs and the Phoenix Nix panel.

### Changed

- Workspace version bumped to `0.3.0`.
- Catalog expanded to 43 skills, six optional MCP integrations and 20 managed agents.
- `phoenix-*` MCPs are rejected by Nix MCP lifecycle commands and preserved in adapter edits.

### Fixed

- `Environment` now normalizes environment variable keys case-insensitively on Windows, so real-process `PATH` lookups work for MCP version probes and executable discovery (fixes `rea` prerequisite detection with Node installed on Windows).

### Tests

- Core suites: Phoenix detection/MCP guard, review/Judgment Day engine, security scan, skill profiles; CLI integration journeys for Phoenix status/doctor, profiles, review, Judgment Day and security scan; TUI version/install journeys updated.
