import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";

const motion = (await import("../../skills/craft-assets/scripts/craft-motion.mjs")) as {
  buildManifest: (input: Record<string, unknown>) => Record<string, any>;
  declaredDuration: (html: string) => number | undefined;
  extractJson: (text: string) => unknown;
  npxInvocation: (spec: string, args: string[], platform?: string, comspec?: string) => { command: string; args: string[] };
  readComposition: (directory: string) => Promise<{ indexPath: string; duration?: number; html: string }>;
  summarizeCheck: (report: unknown) => { ok: boolean; stages: any[]; errors: any[] };
  verifyRender: (probe: Record<string, unknown>, declared?: number) => { ok: boolean; problems: string[] };
};

const COMPOSITION = `<!doctype html><html><body>
<div id="root" data-composition-id="hero" data-start="0" data-duration="4" data-width="1920" data-height="1080"></div>
</body></html>`;

test("the declared duration comes from the composition, not from a guess", () => {
  assert.equal(motion.declaredDuration(COMPOSITION), 4);
  assert.equal(motion.declaredDuration('<div data-composition-id="x" data-duration="12.5"></div>'), 12.5);
  assert.equal(motion.declaredDuration("<div></div>"), undefined);
});

test("a folder without index.html is refused with the scaffold command", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "nix-motion-read-"));
  try {
    await assert.rejects(motion.readComposition(root), (error: any) => {
      assert.match(error.message, /No index\.html/);
      assert.match(error.remediation, /hyperframes init/);
      return true;
    });
    await writeFile(path.join(root, "index.html"), COMPOSITION);
    const composition = await motion.readComposition(root);
    assert.equal(composition.duration, 4);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("the check summary keeps the stages and every error", () => {
  const ok = motion.summarizeCheck({ ok: true, lint: { ok: true, errorCount: 0, warningCount: 0 }, runtime: { ok: true, errorCount: 0 } });
  assert.equal(ok.ok, true);
  assert.deepEqual(ok.stages.map((stage) => stage.name), ["lint", "runtime"]);
  assert.equal(ok.errors.length, 0);

  const failed = motion.summarizeCheck({
    ok: false,
    lint: {
      ok: false,
      errorCount: 1,
      warningCount: 0,
      findings: [{ code: "gsap_non_transform_motion", severity: "error", message: "animates letterSpacing" }]
    }
  });
  assert.equal(failed.ok, false);
  assert.equal(failed.errors[0].code, "gsap_non_transform_motion");
  assert.equal(failed.errors[0].stage, "lint");

  assert.equal(motion.summarizeCheck(undefined).ok, false);
  assert.equal(motion.summarizeCheck({ error: { code: "runtime_error", message: "No composition found" } }).ok, false);
});

test("the CLI report is read past its progress lines", () => {
  const output = "[hyperframes] check: starting Chrome\n[hyperframes] check: samples 1/9\n{\"ok\":true,\"lint\":{\"ok\":true}}";
  assert.deepEqual(motion.extractJson(output), { ok: true, lint: { ok: true } });
  assert.equal(motion.extractJson("no json here"), undefined);
});

test("a render is verified against the declared duration, not the extension", () => {
  const probe = { container: "matroska,webm", codec: "vp9", width: 1920, height: 1080, duration: 4 };
  assert.deepEqual(motion.verifyRender(probe, 4), { ok: true, problems: [] });

  const wrongLength = motion.verifyRender({ ...probe, duration: 9 }, 4);
  assert.equal(wrongLength.ok, false);
  assert.match(wrongLength.problems[0], /does not match the declared 4s/);

  assert.equal(motion.verifyRender({ container: undefined, codec: undefined, duration: 0 }, 4).problems.length >= 3, true);
  assert.equal(motion.verifyRender(probe, undefined).ok, true);
});

test("npx runs through cmd on Windows because the shim cannot be exec'd directly", () => {
  const posix = motion.npxInvocation("hyperframes@0.9.64", ["check", "--json"], "linux");
  assert.deepEqual(posix, { command: "npx", args: ["-y", "hyperframes@0.9.64", "check", "--json"] });

  const windows = motion.npxInvocation("hyperframes@0.9.64", ["render", "-o", "C:\\a b\\out.webm"], "win32", "cmd.exe");
  assert.equal(windows.command, "cmd.exe");
  assert.deepEqual(windows.args.slice(0, 3), ["/d", "/s", "/c"]);
  assert.equal(windows.args[3], 'npx -y hyperframes@0.9.64 render -o "C:\\a b\\out.webm"');

  assert.throws(() => motion.npxInvocation("hyperframes@0.9.64", ["-o", "C:\\100%\\out.webm"], "win32"), /Refusing to pass/);
  assert.throws(() => motion.npxInvocation("hyperframes@0.9.64", ["-o", 'C:\\a"b\\out.webm'], "win32"), /Refusing to pass/);
});

test("the manifest records the gate, the composition and the encoded file", () => {
  const manifest = motion.buildManifest({
    composition: { directory: "assets/motion/hero", indexPath: "assets/motion/hero/index.html", duration: 4 },
    version: "hyperframes@0.9.64",
    check: { ok: true, stages: [{ name: "lint", ok: true, errors: 0, warnings: 0 }], errors: [] },
    output: { file: "assets/out/hero.webm", size: 316732, sha256: "c".repeat(64), container: "matroska,webm", codec: "vp9", width: 1920, height: 1080, duration: 4, verified: true, problems: [] }
  });
  assert.equal(manifest.composition.declaredDuration, 4);
  assert.equal(manifest.check.ok, true);
  assert.equal(manifest.check.skipped, false);
  assert.equal(manifest.output.codec, "vp9");
  assert.equal(manifest.output.verified, true);
});
