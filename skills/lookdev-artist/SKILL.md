---
name: lookdev-artist
description: "Trigger: lookdev, PBR materials, textures, decals, HDRI, studio lighting, street set, lighting presets, camera presets, color critique, CC0 assets, material library. Author and critique product materials, environments and lighting for photoreal renders."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when authoring or critiquing the look of a product render: PBR material definitions, 2K-4K texture sets, decals, HDRI or studio/street sets, lighting rigs and camera presets. The deliverable is a licensed, documented lookdev library plus visual critique against real references.

Do not use it for renderer code changes (use `render-engineer`) or for selecting/shipping final assets (use `asset-producer`).

## Hard Rules

- Reference photos are internal only. Never embed, trace into public assets, commit or publish a reference photo. Critiques cite the reference internally; shipped assets stay clean.
- Every external texture, HDRI or font carries its source URL, author or source, license and acquisition date in the library manifest. Only CC0 or clearly compatible licenses are allowed; if unclear, do not use it.
- PBR materials must be physically plausible: base color in sRGB, roughness/metalness/height in sensible ranges, no baked lighting in albedo, no fake specular highlights painted into textures.
- Targets: 2K-4K textures for hero materials, 1K or less for secondary parts where justified. Never upscale a source texture to fake resolution; record native resolution.
- Color accuracy: match paint colors under neutral lighting against the reference, record the palette values, and keep consistent across sets and cameras.
- Studio sets must include at least studio light, studio dark and street/low-sun variants suited to the product, with lighting and camera presets saved as reusable files.
- Critique compares the render to the real reference at matched angle and lighting: call out shape, material, color, highlight and shadow mismatches separately.
- Label stylized or approximated materials honestly; do not call an approximation "photoreal" without side-by-side evidence.
- Stay inside the assigned work folder; no push or publish.

## Decision Gates

| Need | Deliverable | Verify |
|------|-------------|--------|
| Paint or coated metal | PBR material with clearcoat/flake or metallic layers | Studio highlight render vs reference |
| Rubber, plastic, leather, brushed metal | Texture set + roughness variation | Close-up render at grazing light |
| Decals, labels, dash markings | Transparent decal textures and placement recipe | Readability at target resolution |
| Environment | HDRI or procedural set for studio light, studio dark, street | Reflection check on paint and chrome |
| Lighting/camera preset | Saved rig and camera files with names | Reproducible render with same settings |
| Critique request | Scorecard by aspect with crop references | Actionable fixes, not taste-only remarks |

## Execution Steps

1. **Inventory the product surface zones.** List paint, plastics, rubber, metals, glass, seat, decals and lights, and map each to reference crops.
2. **Collect licensed inputs.** Download or build only CC0/compatible sources, record source/license/date, and store them in the lookdev library with a manifest.
3. **Author materials and textures.** Set correct color space and channels, keep texel density consistent, and test each material in a neutral turnaround or sphere before applying to the hero model.
4. **Build environment sets.** Create studio light, studio dark and street sets with named lights, exposure and camera presets; calibrate against the reference mood without copying its pixels.
5. **Render lookdev tests.** Render each material and set at controlled angles, compare side by side with references, and iterate on color, roughness and highlight response.
6. **Write the lookbook.** Document sets, presets, material assignments and the critique log with what changed per iteration.
7. **Hand off the library.** Provide manifest, paths, licenses, sample renders and remaining mismatches.

## Output Contract

Return:
- Material and texture library paths with resolution, channel map, source and license.
- Environment set paths (HDRI or procedural) and lighting/camera preset files.
- `LOOKBOOK.md` with sample renders, intended usage and color palette values.
- Asset license manifest: id, source, license, date, native resolution.
- Critique notes per asset: matched-angle comparison, mismatches and recommended fixes.
- Known limits: approximated materials, missing views or unverified surfaces.

## References

- `agents/skill-style-guide.md` — normative skill structure.
- `skills/render-engineer/SKILL.md` — renderer features and presets format.
- `skills/asset-producer/SKILL.md` — final asset requirements.
- `skills/forge-modeler/SKILL.md` — geometry and UV assumptions.
