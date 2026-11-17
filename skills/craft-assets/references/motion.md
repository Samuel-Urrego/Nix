# Motion track — Hyperframes compositions

Hyperframes writes video and web motion as an **HTML composition**: one page, CSS, and a JS timeline. Treat the composition as the recipe and the export as a build artifact.

## Prerequisites

| Probe | Gates |
|-------|-------|
| `npx hyperframes --version` | Every stage |
| `npx hyperframes doctor` | Authoritative environment report; it is the only check to trust |
| FFmpeg **and** FFprobe on `PATH` | `render`, `measure`, `diff` |

Do not tell the user to install a system Chrome. Hyperframes manages its own `chrome-headless-shell` and `doctor` reports its cache path; a system browser is irrelevant. What `doctor` does not fix by itself is FFmpeg: both `ffmpeg` and `ffprobe` must be on `PATH`, and a partial or temporary FFmpeg install reports as missing. `init`, `lint`, the static half of `check`, and the web export need neither FFmpeg nor Chrome.

## Stage 1 — Scaffold

```bash
npx hyperframes init <composition-dir>
```

Keep the composition directory inside the project (for example `assets/motion/<name>/`). The project's `index.html` is the composition entry.

## Stage 2 — Author

- Write the animation as deterministic CSS/JS with an explicit fixed timeline. Frame-accurate means time-driven, not event-driven: no `setTimeout` chains, no randomness without a seed.
- Pin every runtime dependency to an exact version. Prefer vendoring the animation library into the composition so the web export does not depend on a CDN.
- Keep text as real text and shapes as real DOM/SVG rather than baked images when the target is a page.

## Stage 3 — Validate

```bash
npx hyperframes lint <composition-dir>      # static mistakes
npx hyperframes check <composition-dir>     # lint + runtime validation + layout inspection
npx hyperframes validate <composition-dir>  # headless Chrome: JS errors, missing assets, contrast
```

`check` is the single gate before either export. A failing gate is never published as "good enough".

## Stage 4 — Export

**Web bundle (default for pages).** Ship the composition directory as static files: `index.html`, its CSS/JS, vendored libraries, fonts and media. Before reporting, confirm that the bundle opens without a dev server, that every referenced asset exists inside the bundle, and that no absolute or machine-local path appears.

**Video (only when a `<video>` element or a social embed needs it).**

```bash
npx hyperframes render -o out.mp4
npx hyperframes render -o out.webm
npx hyperframes render -c ./composition.html -o out.mp4
```

## Stage 5 — Verify

```bash
npx hyperframes snapshot      # key frames as PNG for visual inspection
npx hyperframes measure out.mp4   # clock, cuts, frames, motion
npx hyperframes info          # project metadata
```

Read the frames before claiming the motion looks right: a composition can lint clean and still animate nothing. Report the snapshot paths you inspected.

## Failure handling

- `doctor` reporting a missing dependency: report the dependency, the probe output, and the install step. Do not substitute a different renderer.
- `check` failure: fix the composition or report the exact failing rule. Do not lower the gate.
