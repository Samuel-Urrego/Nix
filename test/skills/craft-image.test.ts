import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";

const craft = (await import("../../skills/craft-assets/scripts/craft-image.mjs")) as {
  CraftError: new (message: string, remediation?: string) => Error & { remediation: string };
  buildManifest: (input: Record<string, unknown>) => Record<string, any>;
  candidateClis: (options: Record<string, unknown>) => string[];
  formatFromMagic: (bytes: Uint8Array) => string;
  listInputs: (directory: string, options?: { recursive?: boolean }) => Promise<string[]>;
  readRecipe: (file: string) => Promise<{ steps: unknown[]; sha256: string; bytes: number }>;
  resolveCli: (options: Record<string, unknown>, probe?: (cli: string) => Promise<string | undefined>) => Promise<{ cli: string; version: string }>;
  runBatch: (input: Record<string, unknown>, execute?: (cli: string, args: string[], options?: unknown) => Promise<{ stdout: string; stderr: string }>) => Promise<{ stdout: string; stderr: string; code: number }>;
  verifyOutputs: (cli: string, files: string[], describeFile?: (cli: string, file: string) => Promise<any>) => Promise<any[]>;
};

const PNG_1X1 = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64"
);

async function fixture(prefix: string) {
  const root = await mkdtemp(path.join(os.tmpdir(), prefix));
  return { root, cleanup: () => rm(root, { recursive: true, force: true }) };
}

test("the CLI resolver fails closed with an install hint instead of guessing", async () => {
  const missing = async () => undefined;
  await assert.rejects(craft.resolveCli({ explicit: "no-such-cli", env: {} }, missing), (error: any) => {
    assert.match(error.message, /No working PhotoCraft CLI found/);
    assert.match(error.message, /no-such-cli/);
    assert.match(error.remediation, /github\.com\/storytold\/photocraft\/releases/);
    return true;
  });

  const explicit = await craft.resolveCli({ explicit: "C:\\tools\\photocraft-cli.exe", env: {} }, async (cli) =>
    cli === "C:\\tools\\photocraft-cli.exe" ? "photocraft-cli 0.23.1" : undefined
  );
  assert.deepEqual(explicit, { cli: "C:\\tools\\photocraft-cli.exe", version: "photocraft-cli 0.23.1" });
});

test("the resolver finds a per-user Windows install without PATH changes", async () => {
  const candidates = craft.candidateClis({
    env: { LOCALAPPDATA: "C:\\Users\\someone\\AppData\\Local", PHOTOCRAFT_CLI: "C:\\custom\\cli.exe" },
    platform: "win32",
    home: "C:\\Users\\someone"
  });
  const local = path.join("C:\\Users\\someone\\AppData\\Local", "Programs");
  assert.equal(candidates[0], "C:\\custom\\cli.exe");
  assert.deepEqual(candidates.slice(1, 3), [
    path.join(local, "ArtCraft", "PhotoCraft", "photocraft-cli.exe"),
    path.join(local, "photocraft", "photocraft-cli.exe")
  ]);
});

test("a recipe with a BOM or no steps is refused before any edit runs", async () => {
  const { root, cleanup } = await fixture("nix-craft-recipe-");
  try {
    const withBom = path.join(root, "bom.json");
    await writeFile(withBom, Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from('{"actions":["layer.flattenImage"]}')]));
    await assert.rejects(craft.readRecipe(withBom), /BOM/);

    const empty = path.join(root, "empty.json");
    await writeFile(empty, '{"actions":[]}');
    await assert.rejects(craft.readRecipe(empty), /has no steps/);

    const invalid = path.join(root, "invalid.json");
    await writeFile(invalid, "{");
    await assert.rejects(craft.readRecipe(invalid), /not valid JSON/);

    await assert.rejects(craft.readRecipe(path.join(root, "missing.json")), /Recipe not found/);
  } finally {
    await cleanup();
  }
});

test("every documented recipe shape is accepted and hashed", async () => {
  const { root, cleanup } = await fixture("nix-craft-shapes-");
  try {
    const shapes = {
      array: '["layer.flattenImage"]',
      actions: '{"actions":["layer.flattenImage"]}',
      steps: '{"steps":[["image.adjustments.vibrance",{"vibrance":10}]]}'
    };
    for (const [name, body] of Object.entries(shapes)) {
      const file = path.join(root, `${name}.json`);
      await writeFile(file, body);
      const recipe = await craft.readRecipe(file);
      assert.equal(recipe.steps.length, 1, name);
      assert.equal(recipe.sha256.length, 64, name);
      assert.equal(recipe.bytes, Buffer.byteLength(body), name);
    }
  } finally {
    await cleanup();
  }
});

test("the inbox scan keeps images, drops everything else, and can recurse", async () => {
  const { root, cleanup } = await fixture("nix-craft-inbox-");
  try {
    await mkdir(path.join(root, "nested"), { recursive: true });
    await writeFile(path.join(root, "a.png"), PNG_1X1);
    await writeFile(path.join(root, "b.JPG"), PNG_1X1);
    await writeFile(path.join(root, "notes.txt"), "not an image");
    await writeFile(path.join(root, "nested", "c.webp"), PNG_1X1);

    const flat = await craft.listInputs(root);
    assert.deepEqual(flat.map((file) => path.basename(file)), ["a.png", "b.JPG"]);

    const deep = await craft.listInputs(root, { recursive: true });
    assert.deepEqual(deep.map((file) => path.basename(file)), ["a.png", "b.JPG", "c.webp"]);

    await assert.rejects(craft.listInputs(path.join(root, "absent")), /Input folder not found/);
  } finally {
    await cleanup();
  }
});

test("outputs are identified by content, not by their extension", () => {
  assert.equal(craft.formatFromMagic(PNG_1X1), "png");
  assert.equal(craft.formatFromMagic(Buffer.from([0xff, 0xd8, 0xff, 0xe0])), "jpeg");
  assert.equal(craft.formatFromMagic(Buffer.from("RIFF1234WEBP", "ascii")), "webp");
  assert.equal(craft.formatFromMagic(Buffer.from([0x38, 0x42, 0x50, 0x53])), "psd");
  assert.equal(craft.formatFromMagic(Buffer.from([0x00, 0x01, 0x02, 0x03])), "unknown");
});

test("the batch call passes the folder contract and reports a failure honestly", async () => {
  let seen: string[] = [];
  const execute = async (_cli: string, args: string[]) => {
    seen = args;
    return { stdout: "2 succeeded, 0 failed\n", stderr: "" };
  };
  const ok = await craft.runBatch(
    { cli: "cli", recipe: "recipe.json", input: "in", output: "out", recursive: true, naming: "{name}-{date}" },
    execute
  );
  assert.equal(ok.code, 0);
  assert.deepEqual(seen, ["batch", "--actions", "recipe.json", "--in", "in", "--out", "out", "--recursive", "--naming", "{name}-{date}"]);

  const failing = async () => {
    throw Object.assign(new Error("failed"), { code: 1, stdout: "", stderr: "error: actions JSON: expected value at line 1 column 1" });
  };
  const failed = await craft.runBatch({ cli: "cli", recipe: "r", input: "i", output: "o" }, failing);
  assert.equal(failed.code, 1);
  assert.match(failed.stderr, /expected value/);
});

test("an empty or missing output is a failure, never a silent success", async () => {
  const { root, cleanup } = await fixture("nix-craft-verify-");
  try {
    const good = path.join(root, "good.png");
    const empty = path.join(root, "empty.png");
    await writeFile(good, PNG_1X1);
    await writeFile(empty, Buffer.alloc(0));

    const results = await craft.verifyOutputs("cli", [good, empty, path.join(root, "missing.png")], async (_cli, file) => {
      const bytes = file.endsWith("missing.png") ? [] : await import("node:fs/promises").then((fs) => fs.readFile(file));
      const size = file.endsWith("missing.png") ? 0 : bytes.length;
      if (file.endsWith("missing.png")) throw Object.assign(new Error("missing"), { code: "ENOENT" });
      return { file, size, format: craft.formatFromMagic(bytes), dimensions: { width: 1, height: 1 } };
    });

    assert.equal(results[0]!.ok, true);
    assert.equal(results[0]!.dimensions.width, 1);
    assert.equal(results[0]!.sha256.length, 64);
    assert.equal(results[1]!.ok, false);
    assert.equal(results[2]!.ok, false);
    assert.equal(results[2]!.reason, "missing");
  } finally {
    await cleanup();
  }
});

test("the manifest records what makes an export reproducible", () => {
  const manifest = craft.buildManifest({
    recipe: { path: "recipes/clean-up.json", steps: 2, sha256: "a".repeat(64) },
    resolved: { cli: "C:\\photocraft-cli.exe", version: "photocraft-cli 0.23.1" },
    inputs: { directory: "assets/inbox", files: 2 },
    produced: ["assets/out/a.png"],
    verified: [{ file: "assets/out/a.png", ok: true, sha256: "b".repeat(64) }],
    batch: { code: 0, stdout: "1 succeeded, 0 failed\n" },
    output: "assets/out"
  });
  assert.equal(manifest.schemaVersion, 1);
  assert.equal(manifest.recipe.sha256, "a".repeat(64));
  assert.equal(manifest.cli.version, "photocraft-cli 0.23.1");
  assert.equal(manifest.input.files, 2);
  assert.equal(manifest.batch.stdout, "1 succeeded, 0 failed");
  assert.equal(manifest.verified[0].ok, true);
});
