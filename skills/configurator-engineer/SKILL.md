---
name: configurator-engineer
description: "Trigger: product page implementation, configurator, offline static site, manifest-driven assets, color swap, 360 scrub, hotspots, accessible dialog, lightbox, reduced motion, frontend tests, accessibility, performance. Build the offline product showroom page from the asset manifest."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when implementing the product/showroom page: hero, color configurator, 360 scrub, hotspots and part detail, gallery, spec ficha, video, downloads, responsive layout, accessibility and tests. The default target is an offline zero-dependency static page driven by the asset manifest.

Do not use it for design direction (use `web-experience-designer`) or asset generation (use `asset-producer`).

## Hard Rules

- Default to a static HTML/CSS/JS page with zero runtime dependencies and no build step. Use a framework only when the PM records an ADR justifying it; the delivered page must still work offline.
- Assets are driven by `assets/manifest.json`. Read ids, paths, width, height and metadata from the manifest or a generated index; never hardcode dimensions that disagree with the files.
- Color swap shows real pre-rendered assets for each colorway. Never recolor or tint one image to simulate another color.
- No external requests at runtime: no CDN scripts, styles, fonts, analytics or remote images. Self-host fonts and include their license files.
- Every image declares width and height (or aspect ratio) and loading strategy; the hero should not cause layout shift or block all content on slow loads.
- Accessibility is part of done: semantic landmarks, keyboard-operable configurator and 360, accessible dialog/lightbox with focus trap and Escape, visible focus, alt text for meaningful images and empty alt for decorative ones, and `prefers-reduced-motion` handling.
- Respect reduced motion: disable autoplay or continuous animation and offer a functional non-animated path for 360 and parts.
- Performance: avoid large JS bundles, lazy-load below-the-fold media, and measure initial transfer against budgets.
- Do not ship broken links, fake claims, placeholder copy or unused assets. Tests are regression checks; screenshots and manual review still gate acceptance.
- Stay inside the site directory; no push or publish.

## Decision Gates

| Need | Implementation | Verify |
|------|----------------|--------|
| Page shell | Semantic HTML with header, main sections, footer | Landmarks and heading order valid |
| Color configurator | Buttons/radios bound to manifest color groups; swap hero and related assets | Real image changes, keyboard operable, state exposed |
| 360 scrub | Frame sequence directory from manifest; pointer drag + keyboard arrows | 36-72 frames load lazily, no missing frame, reduced-motion fallback |
| Hotspots / part detail | Buttons over media, accessible dialog or panel | Focus trap, Escape, labelled content, image dimensions |
| Gallery / lightbox | Thumbnail grid, dialog viewer, prev/next | Keyboard navigation, focus return, captions |
| Ficha / downloads / video | Data driven from content files and manifest | All links resolve, sizes shown, poster present |
| Framework request | Recorded ADR with offline build output | Static output runs with zero external requests |

## Execution Steps

1. **Read spec and manifest.** Load the design spec, feature matrix and `assets/manifest.json`. List every required asset id and flag missing ones before coding.
2. **Scaffold static structure.** Create the page, stylesheet and scripts with a small design-token layer from the designer handoff. Keep code readable and dependency-free.
3. **Implement content sections.** Hero, configurator, 360, hotspots/parts, gallery, ficha, video and downloads in blueprint order, using manifest data.
4. **Implement interactions.** Keyboard and pointer support, focus management for dialogs, state updates that preserve layout, and reduced-motion branches.
5. **Add regression tests.** Test manifest-key asset existence, color swap mapping, 360 frame sequence completeness, link targets and basic DOM logic; add browser-level checks for responsive widths, zero console errors and zero external requests when tooling is available.
6. **Measure and inspect.** Capture screenshots at 1440, 768, 390 and 320, run an accessibility check (axe or equivalent when available), measure transfer size, and read screenshots back.
7. **Report.** Provide files, commands, observed results, screenshots, test output and known limits. Fix defects found by QA and re-verify.

## Output Contract

Return:
- Changed files with a short description of each.
- Asset-to-feature mapping and any missing manifest ids.
- Commands run for tests, accessibility, performance and browser checks with observed results.
- Screenshots at 1440, 768, 390 and 320 and confirmation they were inspected.
- Console/network result (zero errors, zero external requests) and reduced-motion behavior.
- Known limits: browser coverage, tools unavailable, deferred items.

## References

- `agents/skill-style-guide.md` — normative skill structure.
- `skills/web-experience-designer/SKILL.md` — tokens and component specs.
- `skills/asset-producer/SKILL.md` — manifest schema and asset budget.
- `skills/web-experience-pm/SKILL.md` — W1/G2 gate expectations.
