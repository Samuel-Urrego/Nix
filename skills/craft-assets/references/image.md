# Image track — PhotoCraft headless CLI

PhotoCraft exposes one command registry (500+ commands) to its UI, its CLI, a JSON control channel and an MCP server. The CLI is **headless and deterministic**: file in, commands applied, file out. That is what makes an image asset regenerable.

## Prerequisites

| Probe | Gates |
|-------|-------|
| `photocraft-cli --version` | Every stage |
| `photocraft-cli commands --json --filter <text>` | Authoring a recipe |
| `photocraft-cli info <file>` | Verifying an output |

Install from the PhotoCraft GitHub releases: Windows ships `.msi` installers and portable `.zip` builds that contain `photocraft-cli.exe`; macOS ships a separate `photocraft-cli` archive; a Linux AppImage exposes the CLI with `--cli`. The `craft-image` runner resolves `--cli`, then `PHOTOCRAFT_CLI`, then `PATH`, then the per-user Windows install, so a portable install works without touching `PATH`.

PhotoCraft is early alpha. Keep recipes short, re-runnable, and verify the output pixels rather than trusting the command's exit code alone.

## The drop-folder contract

```text
assets/
  inbox/                  images the user drops in
  recipes/clean-up.json   the versioned action list
  out/                    results + manifest.json
```

```bash
node <skill-dir>/scripts/craft-image.mjs --doctor
node <skill-dir>/scripts/craft-image.mjs --in ./assets/inbox --recipe ./assets/recipes/clean-up.json
```

The runner lists the inbox, runs `photocraft-cli batch`, then verifies every output by content: it checks the file exists, is non-empty, matches a real image format by magic bytes, and reports width/height from `photocraft-cli info`. It writes `out/manifest.json` with the recipe hash, the CLI version, and each output's sha256.

## Recipe shape

An action list is a JSON array, `{"actions": [...]}` or `{"steps": [...]}`. Each step is a bare command id, a `{"command": id, "params": {...}}` object, or an `[id, params]` pair.

```json
{
  "actions": [
    { "command": "image.adjustments.curves", "params": { "points": [[0, 0], [64, 52], [192, 208], [255, 255]] } },
    { "command": "image.adjustments.vibrance", "params": { "vibrance": 25, "saturation": 5 } },
    { "command": "filter.sharpen.unsharpMask", "params": { "amount": 120, "radius": 1.4, "threshold": 2 } },
    { "command": "image.imageSize", "params": { "width": 1600, "height": 1600, "units": "px" } },
    { "command": "layer.flattenImage" }
  ]
}
```

Shipped recipes live in `<skill-dir>/assets/recipes/`: `clean-up` (vibrance + unsharp mask), `cinematic-grade` (curves + desaturate + sharpen), `web-ready` (resize + light grade). Copy one into the project before editing it.

Two rules that cost real debugging time:

- **Save the recipe as UTF-8 without BOM.** PhotoCraft rejects a BOM with `actions JSON: expected value at line 1 column 1`, which reads like broken JSON and is not.
- **Never invent a command id or parameter.** `photocraft-cli commands --json --filter curves` prints the exact id, label, menu path and parameter schema, including ranges and defaults.

## Layers, masks and type

Prefer adjustment layers and masks over destructive pixel edits so the result stays editable:

- `layer.newAdjustmentLayer.*` creates a live adjustment layer; `image.adjustments.*` bakes it into pixels.
- `type.create` takes `{x, y, text}` or `box` for paragraph text; `type.info` reads a layer back.
- Write `.psd` instead of a flat format when the user will reopen the file.

## Export formats

- **Web asset:** WebP or AVIF for photographic content, PNG when alpha edges must stay crisp, SVG for vector work (not a rasterised screenshot of a vector).
- **Responsive:** export the sizes the page needs and name them by width; do not ship one oversized master.
- **Alpha:** verify transparency survived the encoder. A WebP that silently flattened onto black fails.
- **Bit depth:** 8-bit formats reduce high-depth sources; keep PNG 16-bit or an OpenEXR master when the depth matters.

## Failure handling

- Missing CLI: the runner reports the candidates it tried and the releases URL, and exits 2.
- Unknown command id: read the registry and correct the id; do not approximate with a different command.
- Output that does not match the request: report the observed dimensions and format instead of declaring success.
