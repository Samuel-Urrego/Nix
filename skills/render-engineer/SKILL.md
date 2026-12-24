---
name: render-engineer
description: "Trigger: sculta-pbr, sculta-pbr.exe, PBR renderer, clearcoat, flakes, HDRI, global illumination, shadows, depth of field, render passes, determinism, render benchmark, R1. Engineer and verify the native photoreal renderer for product visualization."
license: Apache-2.0
metadata:
  author: "Samuel Urrego"
  version: "1.0"
---

## Activation Contract

Use this skill when changing, testing or running the `sculta-pbr` renderer: PBR shading, clearcoat and metallic flakes, image-based lighting, global illumination, shadows, depth of field, motion blur, multi-pass output, batching, determinism and performance. The deliverable is a verifiable renderer capability plus rendered evidence.

Do not use it for scene composition or final asset selection (use `asset-producer`) or for authoring textures and presets (use `lookdev-artist`).

## Hard Rules

- `sculta-pbr.exe` is the renderer of record. Do not silently substitute another renderer or an external DCC.
- Every feature change ships with a runnable test or benchmark and a before/after render. Tests alone are regression gates; visual inspection still decides whether the feature looks right.
- Determinism is a contract: same scene, camera, seed and settings must produce the same image hash across repeated runs.
- The loader must keep reading existing model versions (v9 and v10) after any change; test both when the loader changes.
- Never upscale a 3D raster above 100%. Render at target resolution or state the native resolution honestly.
- Record render settings with the output: resolution, samples, integrator, bounces, passes, seed, denoise if any, and elapsed time.
- Do not commit large binary renders to the main branch unless the repository convention asks for it; keep evidence paths and hashes in the report.
- No paid assets, no unlicensed HDRI or textures, no external network dependency at render time.
- Stay inside the assigned worktree; no push or merge to main.

## Decision Gates

| Change | Required evidence | Reject when |
|--------|-------------------|-------------|
| New BRDF lobe (clearcoat, flakes, anisotropy) | Unit or analytic test, turntable/before-after render, timing | Visually wrong highlight or non-deterministic |
| HDRI / GI / shadow change | Same-scene comparison render and timing delta | Fireflies, light leaks, excessive noise without budget |
| DoF / motion blur / passes | Pass files present with expected channels and dimensions | Passes mislabelled or missing channels |
| Loader change | v9 and v10 model load tests | Either version fails or bounds change unexpectedly |
| Performance work | Benchmark table before/after with scene and hardware | Faster only by lowering quality silently |
| Camera/settings preset | Reproducible command and output hash | Command does not reproduce the image |

## Execution Steps

1. **Inspect the current binary and scene.** Run `sculta-pbr.exe --help` and the relevant scene command, capture version, flags and the current output. Record baseline image hash and timing.
2. **Define the change and acceptance check.** Write the expected visual and numeric result before editing: what must improve, what must not regress, and how it is measured.
3. **Implement in small slices.** Prefer isolated test scenes or fixtures for each feature. Keep parameters explicit and serializable into the render recipe.
4. **Test determinism and correctness.** Run the same command twice and compare hashes; run unit tests and clippy/format as the Rust project requires. Check edge cases: grazing angles, bright HDR peaks, small apertures, motion vectors.
5. **Benchmark and render evidence.** Produce before/after PNGs at matched camera and resolution, write a benchmark table with timings, and inspect the images visually.
6. **Write the feature matrix and report.** Mark each feature supported, partial or missing with tests and evidence. Update the user-facing docs/help for new flags.
7. **Hand off.** Report binary path, version, commands, tests, benchmarks, render paths and known limits.

## Output Contract

Return:
- Binary path and version; changed source files and commit slices.
- Feature matrix (feature, status, test, evidence render, notes).
- Exact commands for building, testing, rendering and benchmarking with observed outputs.
- Determinism check result and before/after image paths with hashes and timings.
- Known limits and unresolved visual defects.
- Updated docs/help paths for any new flags or settings.

## References

- `agents/skill-style-guide.md` — normative skill structure.
- `skills/lookdev-artist/SKILL.md` — material and lighting inputs consumed by the renderer.
- `skills/asset-producer/SKILL.md` — final render requirements and manifest.
- `skills/forge-modeler/SKILL.md` — model versions the loader must keep reading.
