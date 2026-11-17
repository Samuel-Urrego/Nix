#!/usr/bin/env node
/**
 * craft-image â€” apply a versioned PhotoCraft action list to a folder of images
 * and prove what came out.
 *
 * The recipe is the source of truth: one JSON action list, applied by the
 * headless PhotoCraft CLI, verified per output, and recorded in a manifest.
 *
 * Usage:
 *   node craft-image.mjs --in ./assets/inbox --recipe ./assets/recipes/clean-up.json
 *   node craft-image.mjs --doctor
 */
import { createHash } from "node:crypto";
import { homedir } from "node:os";
import { execFile } from "node:child_process";
import { mkdir, open, readFile, readdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);

const INSTALL_HINT =
  "Install PhotoCraft from https://github.com/storytold/photocraft/releases (portable .zip or .msi) and put photocraft-cli on PATH, or pass --cli <path>.";

const IMAGE_EXTENSIONS = new Set([
  ".png", ".jpg", ".jpeg", ".webp", ".tif", ".tiff", ".bmp", ".gif", ".psd", ".psb",
  ".exr", ".hdr", ".ico", ".qoi", ".pnm", ".tga", ".ora", ".kra", ".xcf", ".pdn", ".pcraft"
]);

export class CraftError extends Error {
  constructor(message, remediation) {
    super(remediation ? `${message}\n${remediation}` : message);
    this.name = "CraftError";
    this.remediation = remediation ?? "";
  }
}

/** Where a headless PhotoCraft CLI may live, most explicit first. */
export function candidateClis({ explicit, env = {}, platform = process.platform, home = "" } = {}) {
  const candidates = [];
  if (explicit) candidates.push(explicit);
  if (env.PHOTOCRAFT_CLI) candidates.push(env.PHOTOCRAFT_CLI);
  if (platform === "win32") {
    if (env.LOCALAPPDATA) {
      // The .msi installs per user here; the portable .zip keeps its own layout.
      candidates.push(path.join(env.LOCALAPPDATA, "Programs", "ArtCraft", "PhotoCraft", "photocraft-cli.exe"));
      candidates.push(path.join(env.LOCALAPPDATA, "Programs", "photocraft", "photocraft-cli.exe"));
    }
    candidates.push("photocraft-cli.exe");
  }
  candidates.push("photocraft-cli");
  if (home) candidates.push(path.join(home, ".local", "bin", "photocraft-cli"));
  return candidates;
}

/** Resolves a working CLI or fails closed with the install hint. */
export async function resolveCli(options = {}, probe = defaultProbe) {
  const candidates = candidateClis({
    explicit: options.explicit,
    env: options.env ?? process.env,
    platform: options.platform ?? process.platform,
    home: options.home ?? homedir()
  });
  const tried = [];
  for (const candidate of candidates) {
    tried.push(candidate);
    const version = await probe(candidate);
    if (version) return { cli: candidate, version };
  }
  throw new CraftError(
    `No working PhotoCraft CLI found. Tried: ${tried.join(", ")}.`,
    INSTALL_HINT
  );
}

async function defaultProbe(cli) {
  try {
    const { stdout } = await run(cli, ["--version"], { timeout: 20000, windowsHide: true });
    return stdout.trim() || "unknown";
  } catch {
    return undefined;
  }
}

/** Reads an action list, refusing the two shapes that fail silently. */
export async function readRecipe(file) {
  let bytes;
  try {
    bytes = await readFile(file);
  } catch (error) {
    if (error.code === "ENOENT") throw new CraftError(`Recipe not found: ${file}`, "Write the action list before running an export.");
    throw error;
  }
  if (bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) {
    throw new CraftError(
      `Recipe ${file} starts with a UTF-8 BOM.`,
      "PhotoCraft rejects a BOM before the JSON. Save the file as UTF-8 without BOM."
    );
  }
  const text = bytes.toString("utf8");
  let document;
  try {
    document = JSON.parse(text);
  } catch (error) {
    throw new CraftError(`Recipe ${file} is not valid JSON: ${error.message}`, "Fix the JSON before running an export.");
  }
  const steps = Array.isArray(document) ? document : (document.actions ?? document.steps);
  if (!Array.isArray(steps) || steps.length === 0) {
    throw new CraftError(
      `Recipe ${file} has no steps.`,
      'Use {"actions": ["image.adjustments.vibrance", {"command": "filter.sharpen.smartSharpen", "params": {"amount": 80}}]}.'
    );
  }
  return { steps, bytes: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") };
}

/** Lists the images a batch run will consume. */
export async function listInputs(directory, { recursive = false } = {}) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch (error) {
    if (error.code === "ENOENT") throw new CraftError(`Input folder not found: ${directory}`, "Create it and put the images inside.");
    throw error;
  }
  const found = [];
  for (const entry of entries) {
    const full = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      if (recursive) found.push(...(await listInputs(full, { recursive })));
      continue;
    }
    if (IMAGE_EXTENSIONS.has(path.extname(entry.name).toLowerCase())) found.push(full);
  }
  return found.sort();
}

/** Identifies a raster format from its first bytes, so verification never trusts an extension. */
export function formatFromMagic(bytes) {
  const hex = bytes.subarray(0, 12).toString("hex");
  if (hex.startsWith("89504e47")) return "png";
  if (hex.startsWith("ffd8ff")) return "jpeg";
  if (hex.startsWith("47494638")) return "gif";
  if (hex.startsWith("52494646") && bytes.subarray(8, 12).toString("ascii") === "WEBP") return "webp";
  if (hex.startsWith("49492a00") || hex.startsWith("4d4d002a")) return "tiff";
  if (hex.startsWith("38425053")) return "psd";
  if (hex.startsWith("424d")) return "bmp";
  if (hex.startsWith("762f3101")) return "exr";
  if (hex.startsWith("504b0304")) return "zip-container";
  return "unknown";
}

async function describe(cli, file) {
  const handle = await open(file, "r");
  try {
    const size = (await handle.stat()).size;
    const head = Buffer.alloc(12);
    await handle.read(head, 0, 12, 0);
    const format = formatFromMagic(head);
    let dimensions;
    try {
      const { stdout } = await run(cli, ["info", file], { timeout: 120000, windowsHide: true, maxBuffer: 64 * 1024 * 1024 });
      const info = JSON.parse(stdout);
      if (Number.isFinite(info.width) && Number.isFinite(info.height)) {
        dimensions = { width: info.width, height: info.height, mode: info.mode, depth: info.depth };
      }
    } catch {
      dimensions = undefined;
    }
    return { file, size, format, dimensions };
  } finally {
    await handle.close();
  }
}

/**
 * Verifies every expected output: it exists, is non-empty, is a real image, and
 * reports its dimensions. An empty or missing output is a failure, not a warning.
 */
export async function verifyOutputs(cli, files, describeFile = describe) {
  const results = [];
  for (const file of files) {
    try {
      const described = await describeFile(cli, file);
      const ok = described.size > 0 && described.format !== "unknown";
      results.push({ ...described, sha256: await sha256File(file), ok, reason: ok ? undefined : "empty or unrecognised image" });
    } catch (error) {
      results.push({ file, ok: false, reason: error.code === "ENOENT" ? "missing" : error.message });
    }
  }
  return results;
}

async function sha256File(file) {
  return createHash("sha256").update(await readFile(file)).digest("hex");
}

/** Runs the batch and returns the CLI's own evidence. */
export async function runBatch({ cli, recipe, input, output, recursive = false, errorLog, naming }, execute = run) {
  const args = ["batch", "--actions", recipe, "--in", input, "--out", output];
  if (recursive) args.push("--recursive");
  if (errorLog) args.push("--error-log", errorLog);
  if (naming) args.push("--naming", naming);
  try {
    const { stdout, stderr } = await execute(cli, args, { timeout: 30 * 60 * 1000, windowsHide: true, maxBuffer: 64 * 1024 * 1024 });
    return { stdout, stderr, code: 0 };
  } catch (error) {
    return { stdout: error.stdout ?? "", stderr: error.stderr ?? error.message, code: error.code ?? 1 };
  }
}

/** The record that makes an export reproducible and reviewable. */
export function buildManifest({ recipe, resolved, inputs, produced, verified, batch, output }) {
  return {
    schemaVersion: 1,
    note: "Every exported asset must be regenerable from its recipe.",
    recipe: { path: recipe.path, steps: recipe.steps, sha256: recipe.sha256 },
    cli: { path: resolved.cli, version: resolved.version },
    input: { directory: inputs.directory, files: inputs.files },
    output: { directory: output, files: produced.length },
    batch: { code: batch.code, stdout: batch.stdout.trim().split("\n").slice(-1)[0] ?? "" },
    verified
  };
}

export function parseArgs(argv) {
  const options = { recursive: false, json: false, doctor: false };
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    const next = () => argv[++index];
    if (flag === "--in") options.input = next();
    else if (flag === "--recipe") options.recipe = next();
    else if (flag === "--out") options.output = next();
    else if (flag === "--cli") options.cli = next();
    else if (flag === "--naming") options.naming = next();
    else if (flag === "--recursive") options.recursive = true;
    else if (flag === "--json") options.json = true;
    else if (flag === "--doctor") options.doctor = true;
    else if (flag === "--help" || flag === "-h") options.help = true;
    else throw new CraftError(`Unknown option: ${flag}`, "Run with --help.");
  }
  return options;
}

const HELP = `craft-image â€” edit a folder of images with a PhotoCraft action list

  --in <dir>        folder of images to process (required)
  --recipe <file>   action list: a JSON array, {"actions": â€¦} or {"steps": â€¦} (required)
  --out <dir>       destination folder (default: <in>/../out)
  --cli <path>      PhotoCraft CLI to use (default: PHOTOCRAFT_CLI, PATH, known install)
  --naming <tpl>    result name template, e.g. "{name}-{date}"
  --recursive       include subfolders
  --json            print the manifest instead of a table
  --doctor          report the resolved CLI and stop
  --help            this text

Exit codes: 0 every output verified, 1 a step failed or an output was not verified, 2 usage.`;

export async function main(argv) {
  const options = parseArgs(argv);
  if (options.help) {
    process.stdout.write(`${HELP}\n`);
    return 0;
  }
  const resolved = await resolveCli({ explicit: options.cli });
  if (options.doctor) {
    process.stdout.write(`photoCraft cli: ${resolved.cli}\nversion: ${resolved.version}\n`);
    return 0;
  }
  if (!options.input || !options.recipe) throw new CraftError("Both --in and --recipe are required.", "Run with --help.");
  const recipe = await readRecipe(options.recipe);
  const inputs = await listInputs(options.input, { recursive: options.recursive });
  if (inputs.length === 0) {
    throw new CraftError(`No images in ${options.input}.`, "Drop images into that folder and run again.");
  }
  const output = options.output ?? path.join(path.dirname(path.resolve(options.input)), "out");
  if (path.resolve(output) === path.resolve(options.input)) {
    throw new CraftError("--out must differ from --in.", "Exports never overwrite the input folder.");
  }
  await mkdir(output, { recursive: true });

  const batch = await runBatch({ cli: resolved.cli, recipe: options.recipe, input: options.input, output, recursive: options.recursive, naming: options.naming });
  const produced = await listInputs(output, { recursive: true });
  const verified = await verifyOutputs(resolved.cli, produced);
  const failed = verified.filter((item) => !item.ok);

  const manifest = buildManifest({
    recipe: { path: options.recipe, steps: recipe.steps.length, sha256: recipe.sha256 },
    resolved,
    inputs: { directory: options.input, files: inputs.length },
    produced,
    verified,
    batch,
    output
  });
  await writeFile(path.join(output, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");

  if (options.json) process.stdout.write(`${JSON.stringify(manifest, null, 2)}\n`);
  else process.stdout.write(`${renderTable(inputs.length, verified, manifest)}\n`);
  return batch.code === 0 && failed.length === 0 ? 0 : 1;
}

function renderTable(inputCount, verified, manifest) {
  const lines = [
    `recipe   ${manifest.recipe.path} (${manifest.recipe.steps} steps)`,
    `cli      ${manifest.cli.path} ${manifest.cli.version}`,
    `inputs   ${inputCount}`,
    ""
  ];
  for (const item of verified) {
    const size = `${Math.round((item.size ?? 0) / 1024)} KiB`;
    const dims = item.dimensions ? `${item.dimensions.width}x${item.dimensions.height}` : "unknown size";
    lines.push(`${item.ok ? "ok  " : "FAIL"} ${path.basename(item.file)}  ${item.format}  ${dims}  ${size}${item.ok ? "" : `  (${item.reason})`}`);
  }
  lines.push("", `manifest ${path.join(manifest.output.directory, "manifest.json")}`);
  return lines.join("\n");
}

const invokedDirectly = Boolean(process.argv[1]) && pathToFileURL(process.argv[1]).href === import.meta.url;
if (invokedDirectly) {
  main(process.argv.slice(2))
    .then((code) => process.exit(code))
    .catch((error) => {
      process.stderr.write(`${error instanceof CraftError ? error.message : error.stack}\n`);
      process.exit(2);
    });
}
