import type { FileEntry } from "./protocol.ts";
import type { Checked } from "./validate.ts";
import { byteLength } from "./validate.ts";
import type { Entry, PreviousBoost } from "./history.ts";
import { EXTENSIONS_FOLDER, inside, joinPath, parentOf, slugOf } from "./targets.ts";

export type Paths = { storageDir: string; pluginDir: string; homeDir: string | null; dataDir: string | null; configDir: string | null };

export type FsApi = {
  paths: () => Paths;
  readText: (path: string) => Promise<string>;
  writeText: (path: string, text: string) => Promise<unknown>;
  mkdir: (path: string, options: { recursive: boolean }) => Promise<unknown>;
  remove: (path: string, options: { recursive: boolean }) => Promise<unknown>;
  exists: (path: string) => Promise<boolean>;
};

export type EngineApi = { call: (service: string, args: Record<string, unknown>) => Promise<unknown> };
export type BrowserApi = { call: (method: string, params: Record<string, unknown>) => Promise<unknown> };

export type ChangeKind = "new" | "changed" | "same" | "removed";
export type Change = { path: string; size: number; kind: ChangeKind };

export type Destination = { dir: string; root: string };

export const MAX_FOLDER_TRIES = 50;

export class InstallError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "InstallError";
  }
}

function home(paths: Paths): string {
  if (!paths.homeDir) throw new InstallError("Ardia couldn't find your home folder.");
  return paths.homeDir;
}

export function extensionsRoot(paths: Paths): string {
  return joinPath(home(paths), EXTENSIONS_FOLDER);
}

export function pluginsRoot(paths: Paths): string {
  if (!paths.configDir) throw new InstallError("Ardia couldn't find its plugins folder.");
  return joinPath(paths.configDir, "plugins");
}

export async function extensionDestination(fs: FsApi, checked: Checked, entry: Entry | null): Promise<Destination> {
  const root = extensionsRoot(fs.paths());
  if (entry) {
    if (!inside(root, entry.location)) throw new InstallError("This extension's folder isn't in Ardia Extensions anymore.");
    return { dir: entry.location, root };
  }
  const slug = slugOf(checked.bundle.name, "extension");
  for (let count = 1; count <= MAX_FOLDER_TRIES; count++) {
    const dir = joinPath(root, count === 1 ? slug : `${slug}-${count}`);
    if (!(await fs.exists(dir))) return { dir, root };
  }
  throw new InstallError(`Ardia Extensions already has ${MAX_FOLDER_TRIES} folders named ${slug}.`);
}

export async function pluginDestination(fs: FsApi, checked: Checked, entry: Entry | null): Promise<Destination> {
  const paths = fs.paths();
  const root = pluginsRoot(paths);
  const id = checked.pluginId;
  if (!id) throw new InstallError("The plugin has no id.");
  const dir = joinPath(root, id);
  if (entry) {
    if (entry.location !== dir) throw new InstallError(`This plugin's id must stay ${entry.location.slice(entry.location.lastIndexOf("/") + 1)}.`);
    return { dir, root };
  }
  if (await fs.exists(dir)) throw new InstallError(`A plugin folder named ${id} already exists. Ask for a different id, or open it from History to change it.`);
  if (paths.dataDir && (await fs.exists(joinPath(joinPath(paths.dataDir, "Plugins"), id)))) {
    throw new InstallError(`An installed plugin already uses the id ${id}. Ask for a different id.`);
  }
  return { dir, root };
}

async function existing(fs: FsApi, path: string): Promise<string | null> {
  if (!(await fs.exists(path))) return null;
  try {
    return await fs.readText(path);
  } catch {
    return null;
  }
}

export async function planChanges(fs: FsApi, dir: string, files: FileEntry[], previous: string[]): Promise<Change[]> {
  const changes: Change[] = [];
  const now = new Set(files.map((file) => file.path));
  for (const file of files) {
    const before = await existing(fs, joinPath(dir, file.path));
    const size = byteLength(file.content);
    changes.push({ path: file.path, size, kind: before === null ? "new" : before === file.content ? "same" : "changed" });
  }
  for (const path of previous) {
    if (now.has(path)) continue;
    if (await fs.exists(joinPath(dir, path))) changes.push({ path, size: 0, kind: "removed" });
  }
  return changes;
}

export async function writeBundle(fs: FsApi, destination: Destination, files: FileEntry[], removed: string[]): Promise<void> {
  const { dir, root } = destination;
  if (!inside(root, dir)) throw new InstallError("AI Maker only writes inside its own folders.");
  await fs.mkdir(dir, { recursive: true });
  for (const file of files) {
    const path = joinPath(dir, file.path);
    if (!inside(dir, path)) throw new InstallError(`${file.path} is outside the folder.`);
    await fs.mkdir(parentOf(path), { recursive: true });
    await fs.writeText(path, file.content);
  }
  for (const relative of removed) {
    const path = joinPath(dir, relative);
    if (!inside(dir, path)) continue;
    if (await fs.exists(path)) await fs.remove(path, { recursive: false });
  }
}

export async function deleteFolder(fs: FsApi, root: string, dir: string): Promise<void> {
  if (!inside(root, dir)) throw new InstallError("AI Maker only deletes folders it made.");
  if (await fs.exists(dir)) await fs.remove(dir, { recursive: true });
}

function fieldsOf(value: unknown): { [key: string]: unknown } {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? (value as { [key: string]: unknown }) : {};
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export async function installExtension(engine: EngineApi, dir: string): Promise<string | null> {
  let reply: unknown;
  try {
    reply = await engine.call("ac_extensions_install", { path: dir });
  } catch (error) {
    throw new InstallError(`Ardia couldn't install the extension: ${messageOf(error)}`);
  }
  const fields = fieldsOf(reply);
  if (typeof fields.error === "string" && fields.error) throw new InstallError(`Ardia couldn't install the extension: ${fields.error}`);
  const id = fields.id ?? fieldsOf(fields.extension).id;
  return typeof id === "string" && /^[a-p]{32}$/.test(id) ? id : null;
}

export async function findExtension(engine: EngineApi, dir: string): Promise<string | null> {
  try {
    const listed = fieldsOf(await engine.call("ac_extensions_list", {})).extensions;
    if (!Array.isArray(listed)) return null;
    const wanted = dir.replace(/[\\/]+$/, "");
    const match = listed.map(fieldsOf).find((item) => typeof item.path === "string" && item.path.replace(/[\\/]+$/, "") === wanted);
    return match && typeof match.id === "string" && /^[a-p]{32}$/.test(match.id) ? match.id : null;
  } catch {
    return null;
  }
}

export async function reloadExtension(engine: EngineApi, id: string, dir: string): Promise<boolean> {
  try {
    await engine.call("ac_extensions_reload", { id, path: dir });
    return true;
  } catch {
    return false;
  }
}

export async function uninstallExtension(engine: EngineApi, id: string): Promise<void> {
  try {
    await engine.call("ac_extensions_uninstall", { id });
  } catch (error) {
    const message = messageOf(error);
    if (!/no such extension|not installed|isn't installed/i.test(message)) throw new InstallError(`Ardia couldn't remove the extension: ${message}`);
  }
}

export type BoostRow = { site: string; enabled: boolean; css: string; js: string; jsEnabled: boolean };

function missingMethod(error: unknown): boolean {
  return /isn't a known control method|unknown method|not a known/i.test(messageOf(error));
}

const OLD_BUILD = "This version of Ardia can't change Boosts from plugins yet. Update Ardia and try again.";

export function boostRow(value: unknown): BoostRow | null {
  const fields = fieldsOf(value);
  const row = fieldsOf(fields.boost ?? value);
  if (typeof row.site !== "string") return null;
  return {
    site: row.site,
    enabled: row.enabled !== false,
    css: typeof row.css === "string" ? row.css : "",
    js: typeof row.js === "string" ? row.js : "",
    jsEnabled: row.jsEnabled === true,
  };
}

export async function readBoost(browser: BrowserApi, site: string): Promise<BoostRow | null> {
  try {
    return boostRow(await browser.call("boosts.get", { site }));
  } catch (error) {
    if (missingMethod(error)) return null;
    throw new InstallError(`Ardia couldn't read this site's Boost: ${messageOf(error)}`);
  }
}

export async function applyBoost(browser: BrowserApi, site: string, css: string, js: string, jsEnabled: boolean): Promise<BoostRow | null> {
  try {
    return boostRow(await browser.call("boosts.set", { site, css, js, jsEnabled: jsEnabled && js.trim() !== "", enabled: true }));
  } catch (error) {
    if (missingMethod(error)) throw new InstallError(OLD_BUILD);
    throw new InstallError(`Ardia couldn't apply the Boost: ${messageOf(error)}`);
  }
}

export async function restoreBoost(browser: BrowserApi, site: string, previous: PreviousBoost | undefined): Promise<void> {
  try {
    if (previous) await browser.call("boosts.set", { site, css: previous.css, js: previous.js, jsEnabled: previous.jsEnabled, enabled: previous.enabled });
    else await browser.call("boosts.set", { site, css: "", js: "", jsEnabled: false });
  } catch (error) {
    if (missingMethod(error)) throw new InstallError(OLD_BUILD);
    throw new InstallError(`Ardia couldn't undo the Boost: ${messageOf(error)}`);
  }
}
