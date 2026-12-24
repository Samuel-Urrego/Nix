---
name: asset-producer
description: "Trigger: asset production, final renders, hero render, 360 turntable, detail macro, product film, wallpaper, asset manifest, sha256, web export, A1. Produce, verify and package final visualization assets with evidence."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when turning approved models, lookdev and renderer output into the final deliverable asset set: hero renders per color, aspect variants, 360 turntable frames, detail macros, film, wallpapers and web-optimized copies with a manifest. The deliverable is a verified, honest asset package ready for web and QA.

Do not use it for renderer feature work (use `render-engineer`) or page implementation (use `configurator-engineer`).

## Hard Rules

- Produce from the approved model, lookdev library and renderer; never invent an asset or present a placeholder as final.
- No upscaling of a 3D raster above 100%. Render at target resolution; record native dimensions and render settings for every master.
- Keep masters and web copies separate: masters in the renders directory at full resolution, web copies under the site assets directory within the agreed size budget.
- Every manifest entry is truthful: id, kind, color if applicable, path, width, height, bytes, sha256, and optional title/description. Hashes are computed from the files on disk, never typed from memory.
- Verify each file exists, is non-empty, decodes at the declared dimensions and matches its hash after any copy or optimization.
- Colors and ids follow the product contract (for example `athens-blue`, `nebula-black`; hero, aspect, street, studio-dark, detail, spin, film, parts). Do not rename ids silently.
- 360 spin: consistent frame count, angle step, framing and lighting; all frames present and named sequentially. Film: include duration, fps, codec and a poster frame.
- No reference photos, OEM logos or unlicensed assets in any deliverable. Label the work as an unofficial design study where the product is a real brand.
- Web exports must stay within budget (hero about 1 MB, other images about 1.5 MB, WebP or JPG) and preserve aspect ratio and color.
- Do not push or publish assets without explicit approval.

## Decision Gates

| Asset class | Master requirement | Web copy | Block if |
|-------------|--------------------|----------|----------|
| Hero studio/street per color | Full resolution PNG, >=1920x1080 (4K if feasible) | WebP/JPG within budget | Missing colorway, wrong framing, visible defects |
| Aspect variants (4:5, 1:1) | Rendered at target aspect, not cropped from a bad frame | WebP/JPG | Cropping breaks composition |
| 360 turntable | 36-72 sequential frames | Directory of web frames + manifest entry | Missing/duplicate frames, flicker |
| Detail macros | High-res PNG per detail id | WebP/JPG | Detail out of focus or mislabeled |
| Film | Final video + poster | Web-optimized MP4 + poster | No poster, wrong duration or codec |
| Wallpapers | Full-res PNG/JPG | Not required | Upscaled or unlicensed source |
| Parts stills/loops | Per-slug still, loop, poster | Web copies | Slug mismatch with manifest |

## Execution Steps

1. **Confirm inputs.** Check the approved model hash, lookdev manifest and renderer version. If any input is unapproved or missing, stop and report the blocker.
2. **Lock the shot list.** Enumerate ids, colors, camera, lighting set, resolution, aspect and output path for each asset before rendering.
3. **Render masters.** Run the renderer (or `sculta-studio` batch) for all shots with fixed seeds and settings; capture logs and timings per shot.
4. **Inspect every master.** Open each image, check framing, exposure, defects, correct colorway and that no reference artifacts appear. Reject and re-render defects.
5. **Derive web copies.** Convert to WebP/JPG with deliberate quality, verify size budgets, and never crop important content; keep aspect ratio.
6. **Build and verify the manifest.** Compute bytes, dimensions and sha256 from disk; write `assets/manifest.json`; run a checker that re-hashes every entry and compares.
7. **Package and report.** List masters, web copies, manifest path and hash, verification output, rejected shots and any missing ids.

## Output Contract

Return:
- Shot list locked with ids, colors, cameras, sets and resolutions.
- Master render paths with dimensions, bytes and sha256.
- Web asset paths with dimensions, bytes, hash and budget status.
- `assets/manifest.json` plus the verification command and observed output.
- Film/spin metadata: frames, fps, duration, codec, poster.
- List of rejected or missing assets and the reason, with honest limits.

## References

- `agents/skill-style-guide.md` — normative skill structure.
- `skills/render-engineer/SKILL.md` — renderer commands and settings.
- `skills/lookdev-artist/SKILL.md` — material and environment sets.
- `skills/configurator-engineer/SKILL.md` — how the page consumes the manifest.
