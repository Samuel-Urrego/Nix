# Nix overview video — HyperFrames recipe

Source recipe for `docs/media/nix-overview.mp4` (14 s, 1280×720, 30 fps, H.264 yuv420p, silent, ~1.5 MB) and its poster `docs/media/nix-overview-poster.png`.

The film is a single silent HyperFrames composition (`index.html`, GSAP timeline, 1280×720) in Nix's identity palette: dark ink (`#080c14`–`#101a2c`) with gold accent `#e3b55e`. Four scenes:

1. **Title** (0–3.6 s) — Nix wordmark, tagline, and a terminal card with the real build/verify commands.
2. **Architecture pipeline** (3.6–7.2 s) — surfaces (OpenCode · Codex · Phoenix host) → `nix-ai` → `nix-core` modules → Nix home / Engram / pinned git skills.
3. **Key chips** (7.2–10.8 s) — 51 skills · 28 agents, RDD review transactions, Judgment Day blind dual review, SDD + TDD workflows with 7 commands.
4. **Get started** (10.8–14.0 s) — `github.com/Samuel-Urrego/Nix` and `cargo build --release --locked`.

Counts in the film (51 skills, 28 agents, 6 MCPs, 7 workflow commands, v0.3.0) match `nix-ai skill:list`, `agent:list`, `mcp:list`, `workflow:commands` for the 0.3.0 workspace.

## Re-render

Requires Node.js 22+, FFmpeg, and Chrome/Chromium for HyperFrames (HyperFrames manages its own browser).

```powershell
# From this folder (docs/media/nix-overview)
npx hyperframes check
npx hyperframes render . --quality looks -o ../nix-overview.mp4

# Poster (a settled title frame at t = 1.7 s)
ffmpeg -y -ss 1.7 -i ../nix-overview.mp4 -frames:v 1 ../nix-overview-poster.png
```

With the installed standalone skill, the equivalent launcher is:

```powershell
node "$HOME\.agents\skills\hyperframes\scripts\plugin-cli.mjs" render . --quality looks -o ../nix-overview.mp4
```

## README inline player

GitHub does not render a player for repository-hosted MP4 paths. The README therefore embeds a GitHub **user-attachment** copy of this exact file (issue #10, comment attachment); `docs/media/nix-overview.mp4` remains the committed backup. To refresh the attachment, comment the file on the tracking issue with `gh issue comment 10 --body "Nix overview video" --attach docs/media/nix-overview.mp4` and replace the `user-attachments` URL in the README.

## Verification

- `check-report.txt` — `hyperframes check` summary: overall `ok`, 0 lint/runtime/layout/contrast errors. Remaining notes are warnings only: 4 structure hints (scenes kept in one file rather than sub-compositions) and 2 craft notes (silent film, no music bed; metadata label sizing).
- `ffprobe.txt` — codec, resolution, frame rate, pixel format, duration, size.
- The rendered file and poster were also inspected frame by frame after encoding (title, architecture pipeline, key chips, CTA).
