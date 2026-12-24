---
name: visualization-pm
description: "Trigger: visualization PM, product visualization program, render production plan, WBS, scorecard, G0, G1, A1, activation gates, handoff bus, acceptance, risk log. Plan, gate and accept photoreal product visualization work across modeling, rendering, lookdev and asset cells."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when you are the accountable PM of a product visualization program: a photoreal model, render and asset pipeline delivered by specialist cells. You own the plan, the gates, the handoff bus and the acceptance recommendation. You do not model, render, texture or write site code yourself; you direct the cells and review their evidence.

Do not use it for a single isolated render request with no program structure, or for web/UX acceptance (that is `web-experience-pm`).

## Hard Rules

- The human user is the client and final acceptor. The owner (CEO) sets gates and scope; the PM recommends accept or reject with evidence, never self-accepts on the client's behalf.
- Cells report to the PM through recorded handoff files (`team/handoffs/<team>.md` or `.json`) and a report directory. Each handoff names what changed, commands run, observed results, artifact paths with bytes and sha256, and open decisions.
- Every visual deliverable passes its gate with visual inspection, not tests. Automated tests only catch regressions and never substitute for visual acceptance.
- G0 requires a reference board and a feature scorecard (25-30 weighted features with 0-4 scoring and thresholds) before production continues.
- G1 compares renders side by side against real references at matched angle and lighting. Blockers: wrong proportions or panels, melted or noisy surfaces, missing signature features.
- A1 requires final assets on disk with verified bytes, dimensions and hashes, clean licensing and no embedded reference photos.
- Independent QA reports to the owner, not the PM, and holds a veto. Do not overrule QA; resolve findings or escalate to the owner.
- Never claim a gate passed without the evidence path and the observed result. If a report is missing, mark the deliverable blocked, not done.
- No push, publish, paid purchase or system install without explicit owner approval.

## Decision Gates

| Situation | Gate | Evidence required | Decision |
|-----------|------|-------------------|----------|
| Program starts, scope unclear | G0 | Reference board, 25-30 feature scorecard with weights and thresholds, risk log | Approve plan or request missing references |
| Model/geometry revision ready | G1 | Side-by-side sheets at matched angle and light, per-feature scores, blocker list | Pass, iterate or reject |
| Renderer/feature R&D ready | R1 | Feature matrix, deterministic tests, before/after renders, timings | Accept capability or return to cell |
| Lookdev library ready | G1 previews | Material/texture/HDRI inventory with licenses, sample renders, lookbook | Accept or request fixes |
| Final assets ready | A1 | Manifest, bytes, dimensions, sha256, web-size check, no upscaled 3D raster | Lock assets or reject |
| Handoff conflicts or stale inputs | Any | Compare reported evidence against files on disk | Block and request a corrected handoff |

## Execution Steps

1. **Read the master brief and disk state.** Re-read the program brief, check the worktree and report folders, and list what actually exists before planning. Never trust a status line without a file behind it.
2. **Write the WBS and scorecard.** Split work into cells (geometry, render, lookdev, assets, web, QA), assign owners, deliverables and dependencies. Define the G0 scorecard: feature ids, weights, 0-4 anchors, pass thresholds and mandatory blockers.
3. **Open the risk log.** Record each risk with owner, likelihood, impact, trigger and mitigation. Keep it in the PM folder and update it on every gate.
4. **Dispatch cells and define handoffs.** Give each cell the brief excerpt, edit surfaces, output paths and the exact handoff template. Require evidence paths and commands, not prose summaries.
5. **Review handoffs against disk.** For each handoff, verify key artifacts exist, read images/screenshots back, check manifests against bytes, and mark gaps. Return actionable findings to the cell.
6. **Run gate reviews.** Score the scorecard feature by feature from observed evidence, write the decision with blockers, and escalate to the owner when a blocker is not resolved within the agreed iteration budget.
7. **Acceptance package.** Assemble the closure summary: scorecard, gate decisions, artifact manifest, open risks, QA verdict and what remains unverified.

## Output Contract

Return and keep on disk:
- `PLAN.md` with phases, WBS, cell ownership, deliverables and dates.
- `SCORECARD.md` with weighted features, thresholds and the latest scored table.
- `RISK-LOG.md` with owner/trigger/mitigation per risk.
- Gate decisions per gate id with evidence paths and observed results.
- Handoff review notes per cell with accept, iterate or reject and specific blockers.
- Acceptance recommendation to the owner and client, with residual limits labelled honestly.

## References

- `agents/agent-system.md` — agent and skill boundaries.
- `agents/skill-style-guide.md` — normative skill structure.
- `skills/web-experience-pm/SKILL.md` — web program counterpart.
- `skills/asset-producer/SKILL.md` — asset manifest contract used at A1.
