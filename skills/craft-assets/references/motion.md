# Motion track — Hyperframes compositions

Hyperframes renders **HTML to video** by seeking a paused timeline frame by frame, so every render is identical. The composition is the recipe; the encoded file is a build artifact.

## The runner

```bash
node <skill-dir>/scripts/craft-motion.mjs --doctor
node <skill-dir>/scripts/craft-motion.mjs --composition ./assets/motion/hero --out ./assets/out/hero.webm
```

It gates on `check`, renders, then proves the file with `ffprobe` and refuses to report success when the encoded duration does not match the composition's own `data-duration` (tolerance 0.5 s). `--skip-check` exists for a deliberate exception and records `skipped: true` in the manifest.

A shipped example lives in `<skill-dir>/assets/compositions/hero-fade/`: copy it into the project before editing.

## Composition contract

- `index.html` is the root; one scene per file in `compositions/`, media and fonts in `assets/`.
- Every timed element carries `class="clip"`, `data-start` and `data-duration` in seconds.
- The root element declares `data-composition-id` and `data-duration`; that value **is** the video length.
- Each composition builds one paused GSAP timeline and registers it after its tweens: `window.__timelines["<id>"] = tl`.
- Nothing visible may depend on `Date.now()`, unseeded `Math.random()`, network fetches, timers or `repeat: -1`.
- Animate transforms and opacity. Tweening layout properties such as `letterSpacing` fails `check` with `gsap_non_transform_motion` — the framework enforces this, and it also breaks frame-accurate seeking.
- Asset paths are `assets/...` with no leading slash, in sub-compositions too.

## Gates

```bash
npx hyperframes check --json   # lint, runtime, layout, motion, contrast, craft, audio
npx hyperframes lint <dir>     # static mistakes only
npx hyperframes validate <dir> # headless Chrome runtime pass
npx hyperframes snapshot       # key frames as PNG for visual inspection
npx hyperframes measure <file> # clock, cuts, frames, motion of a render
```

`check` is the single gate before a render. It reports each stage separately, and its findings carry a `Fix:` line. A warning is weighed and reported; an error stops the render.

## Environment

| Probe | Gates |
|-------|-------|
| `npx hyperframes --version` | Every stage |
| `npx hyperframes doctor` | Authoritative environment report |
| FFmpeg **and** FFprobe on `PATH` | `render`, `measure`, `diff` |

Hyperframes manages its own `chrome-headless-shell`, so a system browser is irrelevant. FFmpeg must include `ffprobe`: a partial or temporary FFmpeg install reports as missing and blocks rendering.

On Windows the CLI is reached through `cmd /d /s /c` because `npx` is a `.cmd` shim that Node cannot exec directly (`ENOENT`, then `EINVAL`). The runner does this for you and rejects paths containing quotes, `%` or newlines before they reach the shell.

## Render formats

`render -o out.webm` is accepted, but **the extension does not decide the codec**: Hyperframes wrote an h264 stream in an MP4 container to a `.webm` name in testing. Always read the container and codec back from the file before publishing it or wiring it into a `<video>` tag. For a hero background, h264/MP4 plays everywhere; a real VP9/WebM needs an explicit encode step.
