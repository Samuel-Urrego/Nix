# Image track — PhotoCraft headless CLI

PhotoCraft exposes one command registry (500+ commands) to its UI, its CLI, a JSON control channel and an MCP server. The CLI is **headless and deterministic**: file in, commands applied, file out. That is what makes an image asset regenerable.

## Prerequisites

| Probe | Gates |
|-------|-------|
| `photocraft-cli --help` | Every stage |
| `photocraft-cli batch --help` | Batch runs and action lists |

Install from the PhotoCraft GitHub releases: Windows ships `.msi` installers and portable `.zip` builds; the CLI is also reachable from an AppImage with `--cli`. If `photocraft-cli` is not on `PATH`, report the probe result and the install source — never fake an edit with another tool and present it as PhotoCraft output.

PhotoCraft is early alpha. Keep recipes short, re-runnable, and verify the output pixels rather than trusting the command's exit code alone.

## Stage 1 — Recipe

An `actions.json` file is the recipe: an ordered list of commands with typed parameters. It lives beside its inputs in the project and is committed.

```json
{
  "actions": [
    { "command": "filter.sharpen.smartSharpen", "params": { "amount": 80 } },
    { "command": "layer.newAdjustmentLayer.curves", "params": { "points": [[0, 0], [64, 48], [192, 212], [255, 255]] } }
  ]
}
```

Discover command ids and parameter shapes from the tool itself — `photocraft-cli batch --help` and the command's own help. Never invent a command id or a parameter name; a wrong id fails silently or edits the wrong thing.

## Stage 2 — Apply

Single document, chained edits:

```bash
photocraft-cli run input.psd \
  --cmd filter.sharpen.smartSharpen --params '{"amount":80}' \
  --cmd layer.newAdjustmentLayer.curves --params '{"points":[[0,0],[64,48],[192,212],[255,255]]}' \
  --out out.png
```

A folder, one action list:

```bash
photocraft-cli batch --actions actions.json --in ./raw --out ./graded
```

Layered output when the user will reopen the file: write `.psd` instead of a flat format. Prefer adjustment layers and masks over destructive pixel edits so the result stays editable.

## Stage 3 — Export formats

- **Web page asset:** export the format the page actually serves — WebP or AVIF for photographic content, PNG when alpha edges must stay crisp, SVG for vector work (not a rasterised screenshot of a vector).
- **Progressive/responsive:** export at the sizes the page needs and name them by width; do not ship one oversized master.
- **Alpha:** verify transparency survived the encoder. A WebP that silently flattened onto black fails.
- **Bit depth:** high-depth sources are reduced by 8-bit formats; if the user needs the depth, keep PNG 16-bit or an OpenEXR master.

## Stage 4 — Verify

For each output, check that it exists, is non-zero, opens at the expected dimensions, and matches the requested format and colour model. Report the exact probe you ran. A command that exits zero after editing the wrong layer still produces a plausible-looking file.

## Failure handling

- Missing CLI: report `photocraft-cli --help` output and the install source; stop.
- Unknown command id: read the tool's help and correct the id; do not approximate with a different command.
- Output that does not match the request: report the mismatch with the observed dimensions/format instead of declaring success.
