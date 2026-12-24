---
name: web-experience-designer
description: "Trigger: product page design, showroom UX, hero layout, color configurator UI, 360 scrub, hotspots, part detail, gallery, spec table, responsive design, accessibility, design tokens, benchmark patterns. Design premium product/showroom pages with evidence, not cloned layouts."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when designing the UX and visual system of a premium product or showroom page: hero, color configurator, 360 scrub, hotspots and part detail, gallery, spec ficha, video and downloads, responsive behavior and accessibility. The deliverable is a design specification and tokens that engineers can implement without guessing.

Do not use it for page code (use `configurator-engineer`) or program gating (use `web-experience-pm`).

## Hard Rules

- Follow the benchmark pattern map: borrow interaction patterns only, never copy a reference site's layout, copy, imagery or identity.
- Light editorial showroom direction by default: generous spacing, strong product imagery, restrained typography, clear hierarchy and one primary action per section. Extend the project's existing identity rather than inventing a new unrelated one.
- Every color in the configurator maps to a real pre-rendered asset of that exact colorway. Never tint or recolor one render to fake another color.
- Images carry known aspect ratios and reserved space to prevent layout shift; the hero must look intentional on mobile and desktop.
- Interactions must have visible keyboard focus, semantic roles, labels and reduced-motion behavior. Decorative motion is optional, never required to read content.
- Text contrast meets WCAG AA at minimum; interactive targets are at least 44x44 CSS pixels where practical.
- Do not promise a feature whose asset or content does not exist. If an asset is missing, design the empty or fallback state explicitly.
- Responsive verification happens at 1440, 768, 390 and 320 widths. Do not sign off from a single viewport.

## Decision Gates

| Element | Design decision | Verify |
|---------|-----------------|--------|
| Hero | One dominant product image, color name and primary action; responsive crop | Screenshot at 1440, 390, 320 |
| Color configurator | Segmented color selector bound to real asset sets, selected and focus states | Keyboard and pointer swap works; no layout shift |
| 360 viewer | Drag/scrub control plus optional step buttons, loading state | Pointer drag, keyboard arrows, reduced-motion fallback |
| Hotspots / part detail | Accessible trigger markers, dialog or side panel with part media | Focus trap, Escape close, readable labels |
| Gallery | Grid or strip with lightbox and captions | Keyboard navigation and image dimensions known |
| Ficha | Scannable specification rows grouped logically | Mobile readable, no horizontal overflow |
| Video / downloads | Poster, controls, download links with file type and size | Poster present, links point to real manifest assets |
| Missing asset | Explicit fallback state | No broken image or fake color |

## Execution Steps

1. **Gather inputs.** Read the brief, pattern map, asset manifest ids, colorways and content requirements.
2. **Define design tokens.** Set color palette, type scale, spacing, radii, shadows, container widths and breakpoints. Record contrast pairs.
3. **Design the page blueprint.** Order sections and map each feature to assets and states: default, hover, focus, active, loading, error and reduced motion.
4. **Specify components.** For each interactive component, write DOM semantics, keyboard behavior, ARIA relationships and motion rules.
5. **Produce visual references.** Create static mockups or coded compositions for key states, including dark/light surfaces if used, and inspect them visually.
6. **Write the responsive and accessibility spec.** Include expected layout at each width, focus order, target sizes and reduced-motion behavior.
7. **Hand off for implementation and review.** Provide tokens, component specs, asset mapping table and open questions. Review the built page against the spec.

## Output Contract

Return:
- Token set (colors, type, spacing, breakpoints) with contrast checks.
- Page blueprint and component state matrix mapped to manifest asset ids.
- Responsive layout notes for 1440, 768, 390 and 320.
- Accessibility annotations: roles, names, focus order, keyboard map, reduced motion.
- Visual references or mockup paths and open decisions.
- Explicit list of assets required but missing.

## References

- `agents/skill-style-guide.md` — normative skill structure.
- `skills/web-experience-pm/SKILL.md` — benchmark rules, feature matrix and gates.
- `skills/configurator-engineer/SKILL.md` — implementation constraints and manifest usage.
- `skills/asset-producer/SKILL.md` — asset ids and export constraints.
