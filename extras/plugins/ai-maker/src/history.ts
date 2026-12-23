import type { Bundle } from "./protocol.ts";
import { isTarget } from "./targets.ts";
import type { Target } from "./targets.ts";

export type PreviousBoost = { css: string; js: string; jsEnabled: boolean; enabled: boolean } | null;

export type Entry = {
  id: string;
  target: Target;
  name: string;
  summary: string;
  providerName: string;
  createdAt: number;
  updatedAt: number;
  location: string;
  files: { path: string; size: number }[];
  installed: boolean;
  extensionId: string | null;
  previousBoost: PreviousBoost | undefined;
};

export type Kv = {
  get: (key: string) => Promise<unknown>;
  set: (key: string, value: unknown) => Promise<unknown>;
};

export type Files = {
  readFile: (name: string) => Promise<string | null>;
  writeFile: (name: string, text: string) => Promise<unknown>;
  removeFile: (name: string) => Promise<unknown>;
};

export const HISTORY_KEY = "history";
export const MAX_HISTORY = 50;

function text(value: unknown, limit: number): string {
  return typeof value === "string" ? value.slice(0, limit) : "";
}

function stamp(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

function previousOf(value: unknown): PreviousBoost | undefined {
  if (value === null) return null;
  if (value === undefined || typeof value !== "object") return undefined;
  const fields = value as { [key: string]: unknown };
  return {
    css: text(fields.css, 4 * 1024 * 1024),
    js: text(fields.js, 4 * 1024 * 1024),
    jsEnabled: fields.jsEnabled === true,
    enabled: fields.enabled !== false,
  };
}

export function normalizeEntries(stored: unknown): Entry[] {
  if (!Array.isArray(stored)) return [];
  const out: Entry[] = [];
  const seen = new Set<string>();
  for (const item of stored) {
    if (item === null || typeof item !== "object") continue;
    const fields = item as { [key: string]: unknown };
    const id = text(fields.id, 40);
    if (!/^[a-z0-9]+$/.test(id) || seen.has(id) || !isTarget(fields.target)) continue;
    const location = text(fields.location, 4096);
    if (!location) continue;
    seen.add(id);
    const files = Array.isArray(fields.files)
      ? fields.files
          .filter((file): file is { path: string; size: number } => !!file && typeof file === "object" && typeof (file as { path?: unknown }).path === "string")
          .slice(0, 64)
          .map((file) => ({ path: file.path.slice(0, 200), size: stamp(file.size) }))
      : [];
    out.push({
      id,
      target: fields.target,
      name: text(fields.name, 80) || "Untitled",
      summary: text(fields.summary, 2000),
      providerName: text(fields.providerName, 60),
      createdAt: stamp(fields.createdAt),
      updatedAt: stamp(fields.updatedAt),
      location,
      files,
      installed: fields.installed === true,
      extensionId: typeof fields.extensionId === "string" && /^[a-p]{32}$/.test(fields.extensionId) ? fields.extensionId : null,
      previousBoost: previousOf(fields.previousBoost),
    });
    if (out.length >= MAX_HISTORY) break;
  }
  return out;
}

export function bundleFile(id: string): string {
  return `bundle-${id}.json`;
}

export class History {
  private kv: Kv;
  private files: Files;
  entries: Entry[] = [];
  loaded = false;

  constructor(kv: Kv, files: Files) {
    this.kv = kv;
    this.files = files;
  }

  async load(): Promise<Entry[]> {
    if (!this.loaded) {
      this.entries = normalizeEntries(await this.kv.get(HISTORY_KEY));
      this.loaded = true;
    }
    return this.entries;
  }

  get(id: string): Entry | null {
    return this.entries.find((entry) => entry.id === id) ?? null;
  }

  byLocation(location: string): Entry | null {
    return this.entries.find((entry) => entry.location === location) ?? null;
  }

  async put(entry: Entry, bundle: Bundle | null): Promise<void> {
    await this.load();
    if (bundle) await this.files.writeFile(bundleFile(entry.id), JSON.stringify(bundle));
    const rest = this.entries.filter((each) => each.id !== entry.id);
    const next = [entry, ...rest].sort((a, b) => b.updatedAt - a.updatedAt);
    const kept = next.slice(0, MAX_HISTORY);
    const dropped = next.slice(MAX_HISTORY);
    await this.kv.set(HISTORY_KEY, kept);
    this.entries = kept;
    for (const old of dropped) await this.files.removeFile(bundleFile(old.id)).catch(() => {});
  }

  async remove(id: string): Promise<void> {
    await this.load();
    const kept = this.entries.filter((entry) => entry.id !== id);
    await this.kv.set(HISTORY_KEY, kept);
    this.entries = kept;
    await this.files.removeFile(bundleFile(id)).catch(() => {});
  }

  async bundle(id: string): Promise<Bundle | null> {
    const raw = await this.files.readFile(bundleFile(id)).catch(() => null);
    if (!raw) return null;
    try {
      const value = JSON.parse(raw) as Bundle;
      if (!value || !Array.isArray(value.files)) return null;
      return {
        name: typeof value.name === "string" ? value.name : "",
        summary: typeof value.summary === "string" ? value.summary : "",
        files: value.files.filter((file) => file && typeof file.path === "string" && typeof file.content === "string"),
      };
    } catch {
      return null;
    }
  }
}
