---
name: forge-modeler
description: "Trigger: sculta-forge, product modeling, geometry, SubD cage, crease, panel gap, detail library, fasteners, hoses, cables, wheels, engine, lamp, multi-view reference fitting, GLB. Build product-grade geometry procedurally without Blender or paid models."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when building or revising product geometry with `sculta-forge` and the Nix/Phoenix geometry toolchain: SubD cages, creases, panel gaps, detail libraries and multi-view fitting against references. The deliverable is a manifest-backed model (GLB plus metadata) that survives a side-by-side fidelity gate.

Do not use it for renderer internals (use `render-engineer`), texture authoring (use `lookdev-artist`) or when the task is only inspecting a reference image.

## Hard Rules

- No Blender, no other DCC, no paid model, no AI image-to-3D. Geometry comes from `sculta-forge` and project code.
- Reference photos are internal only. Never commit, publish or embed them in the deliverable; fit against them in the work folder and record the measurement basis.
- Build from a multi-view reference set (side, 3/4, front, top, detail crops) and state which view drives each major proportion. One view is never enough.
- Keep real-world units and scale. Record wheelbase, seat height, overall length and width against the reference; a wrong proportion is a blocker, not a polish item.
- Use SubD control cages with deliberate creases for hard edges and panel breaks; keep surfaces continuous where the product is continuous. No melted or noisy hero surfaces.
- Panel gaps are real geometry or deliberate shading breaks, never accidental seams. Signature details get their own parts: fasteners, hoses, cables, wheels, engine covers, lamp internals.
- Every detail must be modeled or explicitly justified as out of scope. Do not fake features with flat decals on blank geometry.
- Export a GLB plus a part manifest (names, counts, triangles, bounds, hashes) and keep the source recipe under version control.
- Label the model honestly: unofficial design study, not an OEM part. Never claim "production-ready" without evidence.
- Stay inside the assigned worktree and output paths; no push or merge to main.

## Decision Gates

| Need | Approach | Verify |
|------|----------|--------|
| Major body proportion | SubD cage from side/top/front references | Silhouette overlay at matched angle |
| Hard body edge or crease | Crease or controlled edge loop | Close-up render without shading artifacts |
| Panel shut line | Geometry gap with consistent width | Distance check and close-up render |
| Small mechanical detail | Library part instance or new library part | Part manifest entry and render |
| Complex assembly (engine, wheel, lamp) | Named sub-assembly with manifest | Assembly review from two angles |
| Reference conflict with existing model | Re-measure and record the conflict | PM/owner decision before rewriting |

## Execution Steps

1. **Collect references and measurements.** List the views and crops, extract key dimensions, and record unit assumptions. Flag any missing view before modeling.
2. **Block out the primary forms.** Build the main body, wheelbase and mass proportions with low-density cages; check silhouette against the side and front references before adding detail.
3. **Refine with SubD and creases.** Add control loops where curvature or hard edges require them. Keep topology clean enough for shading and later deformation.
4. **Add signature detail.** Place panel gaps, fasteners, hoses/cables, wheels, brakes, engine castings/covers, seat, tail, tank and lamp internals using reusable library parts where possible.
5. **Check from matched views.** Render or preview from the reference angles and compare side by side. Record feature-level gaps and fix blockers before polishing.
6. **Export and hash.** Write the GLB and part manifest with part counts, triangle counts, bounds and sha256. Re-import to confirm the loader reads it.
7. **Hand off evidence.** Report files, hashes, render/preview paths, known geometric limits and the reference-fit table.

## Output Contract

Return:
- Model GLB path, bytes, sha256 and part/triangle counts.
- Source recipe or script paths and how to regenerate the model.
- Part manifest listing major parts, detail libraries used and bounds.
- Reference-fit notes: measured dimensions vs model dimensions and driving views.
- Rendered or preview checks from matched angles and the remaining geometric gaps.
- Honest limits: what is modeled, simplified or missing.

## References

- `agents/skill-style-guide.md` — normative skill structure.
- `skills/lookdev-artist/SKILL.md` — materials and decals applied after geometry.
- `skills/render-engineer/SKILL.md` — preview and final render pipeline.
- `skills/visualization-pm/SKILL.md` — G1 gate evidence requirements.
