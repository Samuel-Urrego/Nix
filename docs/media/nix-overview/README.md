# Nix overview video — HyperFrames recipe

Source recipe for `docs/media/nix-overview.mp4` (28 s, 1920×1080, 30 fps, H.264) and its poster `docs/media/nix-overview-poster.png`.

The film is a single HyperFrames composition (`index.html`, GSAP timeline, 1920×1080) with five scenes:

1. **Title** — Nix, tagline, and a terminal card with the real build/verify commands.
2. **Problem** — speed-first AI setups: prompt chaos, unverified automation, session-bound memory.
3. **Architecture** — surfaces → `nix-ai` → `nix-core` → Nix home / Engram / pinned git skills.
4. **What it does today** — catalog, RDD review, Judgment Day, SDD/TDD workflows, guardrails, 6 MCPs.
5. **Get started** — repository URL and `cargo build --release --locked`.

Counts in the film (51 skills, 28 agents, 6 MCPs, 7 workflow commands, v0.3.0) match `nix-ai skill:list`, `agent:list`, `mcp:list`, `workflow:commands` for the 0.3.0 workspace.

## Re-render

Requires Node.js 22+, FFmpeg, and Chrome/Chromium for HyperFrames (HyperFrames manages its own browser).

```powershell
# From this folder (docs/media/nix-overview)
npx hyperframes check
npx hyperframes render . --quality looks -o ../../../docs/media/nix-overview.mp4

# Poster (a settled title frame at t = 2.0 s)
ffmpeg -y -ss 2.0 -i ../nix-overview.mp4 -frames:v 1 ../nix-overview-poster.png
```

With the installed standalone skill, the equivalent launcher is:

```powershell
node "$HOME\.agents\skills\hyperframes\scripts\plugin-cli.mjs" render . --quality looks -o ../nix-overview.mp4
```

## Verification

- `check-report.txt` — latest `hyperframes check` summary: overall `ok`, 0 lint/runtime/layout/contrast errors. Remaining notes are warnings only: 5 structure hints (scenes kept in one file rather than sub-compositions) and 9 craft notes (small metadata labels below the 28 px type floor; the film is intentionally silent, no music bed).
- `ffprobe.txt` — codec, resolution, frame rate, duration, size.
- The rendered file and poster were also inspected frame by frame after encoding.
