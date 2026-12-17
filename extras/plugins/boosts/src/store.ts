import { emptyBoost, siteOf } from "./boost.ts";
import type { Boost, Look } from "./boost.ts";

export type Kv = {
  get(key: string): unknown;
  set(key: string, value: unknown): void;
  remove(key: string): void;
  keys(): string[];
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function readBoost(value: unknown): Boost | null {
  if (typeof value === "string") {
    try {
      value = JSON.parse(value);
    } catch {
      return null;
    }
  }
  if (!isRecord(value)) return null;
  if (typeof value.site !== "string" || typeof value.enabled !== "boolean" ||
      typeof value.css !== "string" || typeof value.js !== "string" ||
      typeof value.jsEnabled !== "boolean" || (value.jsWorld !== "ISOLATED" && value.jsWorld !== "MAIN") ||
      !Array.isArray(value.zaps) || !value.zaps.every((zap) => typeof zap === "string") ||
      typeof value.updatedAt !== "number" || !Number.isFinite(value.updatedAt) || !isRecord(value.look)) return null;
  if (value.site.includes("*") || siteOf(`http://${value.site}`) !== value.site) return null;
  const look: Look = emptyBoost(value.site, value.updatedAt).look;
  for (const field of ["font", "accent", "background", "text"] as const) {
    if (!Object.hasOwn(value.look, field)) continue;
    const setting = value.look[field];
    if (setting !== null && typeof setting !== "string") return null;
    look[field] = setting;
  }
  if (Object.hasOwn(value.look, "invert")) {
    if (typeof value.look.invert !== "boolean") return null;
    look.invert = value.look.invert;
  }
  return {
    site: value.site, enabled: value.enabled, css: value.css, js: value.js,
    jsEnabled: value.jsEnabled, jsWorld: value.jsWorld,
    zaps: value.zaps.filter((zap: string) => zap.length <= 1024 && !/[{};<\r\n]|\/\*|\*\/|\\(?![0-9a-f])/i.test(zap)),
    look, updatedAt: value.updatedAt,
  };
}

export class BoostStore {
  private kv: Kv;
  private now: () => number;

  constructor(kv: Kv, now: () => number) {
    this.kv = kv;
    this.now = now;
  }

  all(): Boost[] {
    const boosts: Boost[] = [];
    for (const key of this.kv.keys().filter((key) => key.startsWith("boost:")).sort()) {
      const boost = this.get(key.slice("boost:".length));
      if (boost) boosts.push(boost);
    }
    return boosts;
  }

  get(site: string): Boost | null {
    const boost = readBoost(this.kv.get(`boost:${site}`));
    return boost?.site === site ? boost : null;
  }

  put(boost: Boost): void {
    this.kv.set(`boost:${boost.site}`, { ...boost, updatedAt: this.now() });
  }

  remove(site: string): void {
    this.kv.remove(`boost:${site}`);
  }

  globalOn(): boolean {
    const on = this.kv.get("settings:globalOn");
    return typeof on === "boolean" ? on : true;
  }

  setGlobalOn(on: boolean): void {
    this.kv.set("settings:globalOn", on);
  }

  exportJson(): string {
    return JSON.stringify(this.all(), null, 2);
  }

  importJson(text: string): { added: number; replaced: number; skipped: number } {
    let entries: unknown;
    try {
      entries = JSON.parse(text);
    } catch {
      return { added: 0, replaced: 0, skipped: 0 };
    }
    const report = { added: 0, replaced: 0, skipped: 0 };
    if (!Array.isArray(entries)) return report;
    for (const entry of entries) {
      const boost = readBoost(entry);
      if (boost) {
        if (this.get(boost.site)) report.replaced++;
        else report.added++;
        this.kv.set(`boost:${boost.site}`, { ...boost, jsEnabled: false });
      } else {
        report.skipped++;
      }
    }
    return report;
  }
}
