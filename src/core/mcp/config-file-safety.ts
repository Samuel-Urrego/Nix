import { mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { getBackupsDirectory } from "../config/global-paths.js";
import type { McpAgent } from "./mcp-contracts.js";

/** How many previous versions of one configuration file Nix keeps. */
const BACKUP_RETENTION = 10;

/**
 * Raised when a configuration file cannot be rewritten safely.
 *
 * An agent configuration is the only copy of settings Nix does not own, so a
 * corrupted file must stop the write instead of being silently extended: the
 * append would destroy the user's evidence and could never be undone.
 */
export class ConfigCorruptionError extends Error {
  constructor(file: string, evidence: string) {
    super(`Refusing to modify ${file}: ${evidence}. Restore a valid file before Nix touches it again.`);
    this.name = "ConfigCorruptionError";
  }
}

/** Reads a configuration file, refusing content that was damaged outside Nix. */
export async function readConfigurationFile(file: string): Promise<string | null> {
  let bytes: Buffer;
  try {
    bytes = await readFile(file);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw error;
  }
  assertRewritable(file, bytes);
  return bytes.toString("utf8");
}

/**
 * Writes a configuration file after backing up the version it replaces.
 *
 * The backup is written first and the new content replaces the old file
 * atomically, so an interrupted write can never leave a half-written config.
 */
export async function writeConfigurationFile(file: string, agent: McpAgent, text: string): Promise<void> {
  const existing = await readConfigurationFile(file);
  await mkdir(path.dirname(file), { recursive: true });
  if (existing !== null && existing !== text) await backupConfigurationFile(file, agent, existing);

  const temporary = `${file}.${process.pid}.nix-tmp`;
  await writeFile(temporary, text, "utf8");
  try {
    await rename(temporary, file);
  } catch (error) {
    await rm(temporary, { force: true });
    throw error;
  }
}

function assertRewritable(file: string, bytes: Buffer): void {
  const nulBytes = countNulBytes(bytes);
  if (nulBytes > 0) {
    throw new ConfigCorruptionError(
      file,
      `the file is ${bytes.length} bytes and ${nulBytes} of them are NUL bytes, so its contents were lost`
    );
  }
  try {
    new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    throw new ConfigCorruptionError(file, "the file contains bytes that are not valid UTF-8");
  }
}

function countNulBytes(bytes: Buffer): number {
  let count = 0;
  for (const byte of bytes) if (byte === 0) count += 1;
  return count;
}

async function backupConfigurationFile(file: string, agent: McpAgent, content: string): Promise<void> {
  const directory = path.join(getBackupsDirectory(), "config", agent);
  await mkdir(directory, { recursive: true });
  const name = path.basename(file);
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  await writeFile(path.join(directory, `${name}.${stamp}.bak`), content, "utf8");
  await pruneBackups(directory, name);
}

async function pruneBackups(directory: string, name: string): Promise<void> {
  const prefix = `${name}.`;
  const backups = (await readdir(directory))
    .filter((entry) => entry.startsWith(prefix) && entry.endsWith(".bak"))
    .sort()
    .reverse();
  for (const stale of backups.slice(BACKUP_RETENTION)) {
    await rm(path.join(directory, stale), { force: true });
  }
}
