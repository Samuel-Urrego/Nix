#!/usr/bin/env node
/**
 * craft-motion — gate, render and verify a Hyperframes composition.
 *
 * The composition is the source of truth. This runner refuses to render past a
 * failing check, then proves the file it produced: container, codec, size and a
 * duration that matches the composition's own data-duration.
 *
 * Usage:
 *   node craft-motion.mjs --doctor
 *   node craft-motion.mjs --composition ./assets/motion/hero --out ./assets/out/hero.webm
 */
import { createHash } from "node:crypto";
import { execFile } from "node:child_process";
import { mkdir, open, readFile, readdir, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);

const CLI_PIN = "hyperframes@0.9.64";
const DURATION_TOLERANCE_SECONDS = 0.5;

export class CraftError extends Error {
  constructor(message, remediation) {
    super(remediation ? `${message}\n${remediation}` : message);
    this.name = "CraftError";
    this.remediation = remediation ?? "";
  }
}

export function parseArgs(argv) {
  const options = { json: false, doctor: false, skipCheck: false };
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    const next = () => argv[++index];
    if (flag === "--composition") options.composition = next();
    else if (flag === "--out") options.out = next();
    else if (flag === "--cli") options.cli = next();
    else if (flag === "--json") options.json = true;
    else if (flag === "--doctor") options.doctor = true;
    else if (flag === "--skip-check") options.skipCheck = true;
    else if (flag === "--help" || flag === "-h") options.help = true;
    else throw new CraftError(`Unknown option: ${flag}`, "Run with --help.");
  }
  return options;
}

const HELP = `craft-motion — gate, render and verify a Hyperframes composition

  --composition <dir>  project folder containing index.html (required)
  --out <file>         output file; extension picks the container (default: <composition>/out.webm)
  --cli <version>      Hyperframes package spec (default: ${CLI_PIN})
  --skip-check         render without the check gate (not recommended; say why in the report)
  --json               print the manifest
  --doctor             report the Hyperframes environment and stop
  --help               this text

Exit codes: 0 gate passed and the render verified, 1 a step failed, 2 usage.`;

/** The length the composition declares for itself, in seconds. */
export function declaredDuration(html) {
  const match = /data-composition-id="[^"]*"[^>]*?data-duration="([0-9.]+)"/.exec(html) ?? /data-duration="([0-9.]+)"/.exec(html);
  const value = match?.[1];
  if (value === undefined) return undefined;
  const seconds = Number.parseFloat(value);
  return Number.isFinite(seconds) ? seconds : undefined;
}

/** Reads the composition root, failing closed when the folder is not a project. */
export async function readComposition(directory) {
  const indexPath = path.join(directory, "index.html");
  let html;
  try {
    html = await readFile(indexPath, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") {
      throw new CraftError(
        `No index.html in ${directory}.`,
        "A Hyperframes project is the folder that contains index.html; scaffold one with npx hyperframes init <dir>."
      );
    }
    throw error;
  }
  return { directory, indexPath, html, duration: declaredDuration(html) };
}

/** Turns check --json into the small shape a report needs. */
export function summarizeCheck(report) {
  if (!report || typeof report !== "object") return { ok: false, stages: [], errors: [{ stage: "check", code: "no_report", message: "check produced no JSON report" }] };
  if (report.error) return { ok: false, stages: [], errors: [{ stage: "check", code: report.error.code ?? "error", message: report.error.message ?? "unknown" }] };

  const stages = [];
  const errors = [];
  for (const [name, stage] of Object.entries(report)) {
    if (!stage || typeof stage !== "object" || Array.isArray(stage)) continue;
    if (!("ok" in stage) && !("findings" in stage)) continue;
    stages.push({ name, ok: stage.ok === true, errors: stage.errorCount ?? 0, warnings: stage.warningCount ?? 0 });
    for (const finding of stage.findings ?? []) {
      if (finding.severity === "error") errors.push({ stage: name, code: finding.code, message: finding.message });
    }
  }
  return { ok: report.ok === true, stages, errors };
}

/** Builds a spawn that works on Windows, where npx is a .cmd shim Node refuses to exec directly. */
export function npxInvocation(spec, args, platform = process.platform, comspec = process.env.ComSpec) {
  if (platform !== "win32") return { command: "npx", args: ["-y", spec, ...args] };
  const commandLine = ["npx", "-y", spec, ...args].map(quoteShellArg).join(" ");
  return { command: comspec ?? "cmd.exe", args: ["/d", "/s", "/c", commandLine] };
}

function quoteShellArg(value) {
  if (/["%\r\n]/.test(value)) {
    throw new CraftError(
      `Refusing to pass ${JSON.stringify(value)} to the Hyperframes CLI.`,
      "A path passed to cmd must not contain quotes, percent signs or newlines."
    );
  }
  return /\s/.test(value) ? `"${value}"` : value;
}

async function cli(execute, spec, args, cwd) {
  const invocation = npxInvocation(spec, args);
  try {
    const { stdout, stderr } = await execute(invocation.command, invocation.args, {
      cwd,
      timeout: 60 * 60 * 1000,
      windowsHide: true,
      maxBuffer: 128 * 1024 * 1024
    });
    return { code: 0, stdout, stderr };
  } catch (error) {
    return { code: error.code ?? 1, stdout: error.stdout ?? "", stderr: error.stderr ?? error.message };
  }
}

/** Parses the JSON the CLI prints after its progress lines. */
export function extractJson(text) {
  const start = text.indexOf("{");
  if (start < 0) return undefined;
  try {
    return JSON.parse(text.slice(start));
  } catch {
    return undefined;
  }
}

export async function checkComposition(execute, spec, directory) {
  const result = await cli(execute, spec, ["check", "--json"], directory);
  const report = extractJson(result.stdout) ?? extractJson(await newestCheckArtifact(directory) ?? "");
  const summary = summarizeCheck(report);
  return { ...summary, exitCode: result.code };
}

async function newestCheckArtifact(directory) {
  const folder = path.join(directory, ".hyperframes", "artifacts", "checks");
  try {
    const files = await readdir(folder);
    const newest = files.filter((name) => name.endsWith(".json")).sort().reverse()[0];
    return newest ? await readFile(path.join(folder, newest), "utf8") : undefined;
  } catch {
    return undefined;
  }
}

/** ffprobe is the authority on what was actually encoded, not the file extension. */
export async function probeMedia(file, execute = run) {
  const { stdout } = await execute(
    "ffprobe",
    ["-v", "error", "-show_entries", "format=duration,format_name", "-show_entries", "stream=codec_name,width,height,r_frame_rate", "-of", "json", file],
    { timeout: 120000, windowsHide: true, maxBuffer: 8 * 1024 * 1024 }
  );
  const probe = JSON.parse(stdout);
  const stream = probe.streams?.[0] ?? {};
  return {
    container: probe.format?.format_name,
    duration: Number.parseFloat(probe.format?.duration ?? "0"),
    codec: stream.codec_name,
    width: stream.width,
    height: stream.height,
    frameRate: stream.r_frame_rate
  };
}

/** A render counts only when it is a real video and as long as the composition says. */
export function verifyRender(probe, declared) {
  const problems = [];
  if (!probe.container) problems.push("no container reported");
  if (!probe.codec) problems.push("no video stream");
  if (!(probe.duration > 0)) problems.push("zero duration");
  if (declared !== undefined && Math.abs(probe.duration - declared) > DURATION_TOLERANCE_SECONDS) {
    problems.push(`duration ${probe.duration.toFixed(2)}s does not match the declared ${declared}s`);
  }
  return { ok: problems.length === 0, problems };
}

export function buildManifest({ composition, version, check, output }) {
  return {
    schemaVersion: 1,
    note: "The composition is the source of truth; the render is a build artifact.",
    composition: { directory: composition.directory, indexHtml: composition.indexPath, declaredDuration: composition.duration },
    cli: { package: version },
    check: check ? { ok: check.ok, skipped: false, stages: check.stages, errors: check.errors } : { ok: false, skipped: true },
    output
  };
}

async function sha256File(file) {
  return createHash("sha256").update(await readFile(file)).digest("hex");
}

export async function main(argv, { execute = run } = {}) {
  const options = parseArgs(argv);
  if (options.help) {
    process.stdout.write(`${HELP}\n`);
    return 0;
  }
  const spec = options.cli ?? CLI_PIN;

  if (options.doctor) {
    const version = await cli(execute, spec, ["--version"], process.cwd());
    const doctor = await cli(execute, spec, ["doctor"], process.cwd());
    process.stdout.write(`${(version.stdout || version.stderr).trim()}\n`);
    const lines = (doctor.stdout || doctor.stderr).split("\n").filter((line) => /FFmpeg|FFprobe|Chrome|Node\.js/.test(line));
    process.stdout.write(`${lines.join("\n")}\n`);
    return 0;
  }

  if (!options.composition) throw new CraftError("--composition is required.", "Run with --help.");
  const composition = await readComposition(options.composition);
  if (composition.duration === undefined) {
    throw new CraftError(`Cannot read data-duration from ${composition.indexPath}.`, "The root element of a composition must declare data-duration, or the render length is unverifiable.");
  }

  let check;
  if (!options.skipCheck) {
    check = await checkComposition(execute, spec, composition.directory);
    if (!check.ok) {
      const detail = check.errors.slice(0, 5).map((item) => `  [${item.stage}] ${item.code}: ${item.message}`).join("\n");
      throw new CraftError(`Composition check failed for ${composition.directory}.\n${detail}`, "Fix every error before rendering; a failing gate is never good enough to publish.");
    }
  }

  const out = path.resolve(options.out ?? path.join(composition.directory, "out.webm"));
  await mkdir(path.dirname(out), { recursive: true });
  const render = await cli(execute, spec, ["render", "-o", out], composition.directory);
  if (render.code !== 0) {
    throw new CraftError(`Render failed.\n${(render.stderr || render.stdout).trim().split("\n").slice(-5).join("\n")}`, "Read the render diagnostics above; do not report a file you do not have.");
  }

  const probe = await probeMedia(out);
  const verdict = verifyRender(probe, composition.duration);
  const size = (await stat(out)).size;
  const output = { file: out, size, sha256: await sha256File(out), ...probe, verified: verdict.ok, problems: verdict.problems };
  const manifest = buildManifest({ composition, version: spec, check, output });
  await writeFile(`${out}.manifest.json`, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");

  if (options.json) process.stdout.write(`${JSON.stringify(manifest, null, 2)}\n`);
  else {
    const stages = (check?.stages ?? []).map((stage) => `${stage.name}:${stage.ok ? "ok" : "FAIL"}`).join(" ");
    process.stdout.write(
      [
        `composition ${composition.directory} (declared ${composition.duration}s)`,
        `check       ${check ? (check.ok ? "passed" : "FAILED") : "skipped"}${stages ? `  ${stages}` : ""}`,
        `render      ${path.basename(out)}  ${probe.container}  ${probe.codec}  ${probe.width}x${probe.height}  ${probe.duration.toFixed(2)}s  ${Math.round(size / 1024)} KiB`,
        `verified    ${verdict.ok ? "yes" : `NO (${verdict.problems.join("; ")})`}`,
        `manifest    ${out}.manifest.json`
      ].join("\n") + "\n"
    );
  }
  return verdict.ok ? 0 : 1;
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
