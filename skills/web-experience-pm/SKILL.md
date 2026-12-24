---
name: web-experience-pm
description: "Trigger: web experience PM, product page program, premium product page benchmark, configurator feature matrix, W1, G2, UX review, page acceptance. Plan, benchmark and gate a premium product/configurator page without cloning references."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when you are the PM of a web experience program: a premium product page with configurator, 360 view, hotspots, gallery, spec table, video and downloads. You own benchmark pattern extraction, the feature matrix, design/UX review process and the W1/G2 gate recommendation.

Do not use it for visualization asset acceptance (that is `visualization-pm`) or direct implementation (that is `configurator-engineer`).

## Hard Rules

- Benchmarks extract patterns, never clone a reference site's layout, copy, imagery, logo, code or identity. Record what pattern is borrowed and how the design differs.
- Benchmark at least five premium product/configurator pages before fixing the feature matrix. Capture evidence (screenshots/notes) and record source URL and date; captures stay internal.
- The feature matrix is the scope of record: each feature has id, priority, owner, acceptance check and status. Add features only through the PM with the tradeoff stated.
- Tests catch regressions only. Page acceptance requires visual review at 1440, 768, 390 and 320 widths, zero console errors, zero external requests, accessibility checks and performance measurements.
- Independent QA reports to the owner and holds a veto on G2. PM resolves findings through the web cell or escalates.
- Offline honesty: no external URLs, fonts or scripts at runtime; self-host fonts and assets with recorded licenses.
- Never claim premium, accessible, fast or production-ready without measured evidence.
- No push or publish without explicit approval.

## Decision Gates

| Gate | Question | Evidence | Fail action |
|------|----------|----------|-------------|
| G0 web | Are patterns and scope defined? | >=5 benchmark captures, pattern map, feature matrix, ADR for stack | Send back for missing benchmark or scope |
| Design review | Does the design direction hold? | Hero, configurator, 360, hotspots, gallery, ficha, video/downloads specs + tokens | Request revision before build |
| W1 | Does the page work end to end? | Functional matrix pass, configurator swaps, 360 scrub, dialogs, downloads, offline check | Return to web cell with blockers |
| G2 | Does it pass visual and UX rubric? | Independent reviewer scores, responsive screenshots, a11y/perf/console evidence, veto status | Reject or iterate |

## Execution Steps

1. **Read the brief and asset contract.** Gather required ids, colors, features, asset manifest and owner constraints.
2. **Benchmark premium pages.** Capture at least five premium product/configurator pages at desktop and mobile, extract reusable interaction patterns, and write the pattern map with a "do not copy" list.
3. **Write the feature matrix.** Define must-have and should-have features with acceptance checks, owners and dependencies on assets.
4. **Set the UX/visual rubric and ADR.** Record the chosen stack with tradeoffs, design tokens direction and the G2 scoring rubric before implementation.
5. **Coordinate the design and engineering cells.** Review design handoffs for benchmark compliance and engineering handoffs for matrix coverage; keep the risk log updated.
6. **Run W1 and G2 reviews with QA.** Verify every matrix row against observed behavior and screenshots, confirm no external requests and zero console errors, and record verdicts with evidence.
7. **Deliver acceptance package.** Summarize matrix status, rubric scores, QA verdict, open defects and honest limits for owner and client.

## Output Contract

Return and keep on disk:
- Benchmark pattern map with >=5 sources, dates and what not to copy.
- `FEATURE-MATRIX.md` and `SPEC.md` with acceptance criteria.
- Design/UX rubric and stack ADR.
- W1/G2 verdicts with evidence paths, observed results and veto status.
- Risk log and acceptance recommendation for owner and client.

## References

- `agents/skill-style-guide.md` — normative skill structure.
- `skills/web-experience-designer/SKILL.md` — design execution.
- `skills/configurator-engineer/SKILL.md` — implementation execution.
- `skills/visualization-pm/SKILL.md` — visualization program gates and asset contract.
