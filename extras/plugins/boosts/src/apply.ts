import { compileCss, isActive, matchesFor, scriptIdFor, styleIdFor } from "./boost.ts";
import type { Boost } from "./boost.ts";

type StyleSpec = { id: string; matches: string[]; css: string };
type ScriptSpec = { id: string; matches: string[]; code: string; runAt: "document_idle"; world: "ISOLATED" | "MAIN" };
type Listing = { scripts: { id: string }[]; styles: { id: string }[] };

export type ScriptsApi = {
  registerStyle(spec: StyleSpec): void;
  updateStyle(id: string, css: string): void;
  unregisterStyle(id: string): boolean;
  registerScript(spec: ScriptSpec): void;
  unregisterScript(id: string): boolean;
  list(): Listing;
};

export type SyncReport = {
  applied: string[];
  removed: string[];
  errors: { site: string; message: string }[];
};

function report(): SyncReport {
  return { applied: [], removed: [], errors: [] };
}

function attempt(result: SyncReport, site: string, action: () => void): void {
  try {
    action();
  } catch (error) {
    result.errors.push({ site, message: error instanceof Error ? error.message : String(error) });
  }
}

function record(sites: string[], site: string): void {
  if (!sites.includes(site)) sites.push(site);
}

export class Applier {
  private api: ScriptsApi;
  private scripts = new Map<string, string>();

  constructor(api: ScriptsApi) {
    this.api = api;
  }

  sync(boosts: Boost[], globalOn: boolean): SyncReport {
    const result = report();
    attempt(result, "", () => {
      const listing = this.api.list();
      const styleOwners = new Set(boosts.map((boost) => styleIdFor(boost.site)));
      const scriptOwners = new Set(boosts.map((boost) => scriptIdFor(boost.site)));
      for (const { id } of listing.styles) {
        if (!id.startsWith("boost-") || styleOwners.has(id)) continue;
        attempt(result, id, () => {
          if (this.api.unregisterStyle(id)) record(result.removed, id);
        });
      }
      for (const { id } of listing.scripts) {
        if (!id.startsWith("boost-") || scriptOwners.has(id)) continue;
        attempt(result, id, () => {
          this.api.unregisterScript(id);
          this.scripts.delete(id);
          record(result.removed, id);
        });
      }
      for (const boost of boosts) this.applyListed(boost, globalOn, listing, result);
    });
    return result;
  }

  applyOne(boost: Boost, globalOn: boolean): SyncReport {
    const result = report();
    attempt(result, boost.site, () => this.applyListed(boost, globalOn, this.api.list(), result));
    return result;
  }

  private applyListed(boost: Boost, globalOn: boolean, listing: Listing, result: SyncReport): void {
    const styleId = styleIdFor(boost.site);
    const scriptId = scriptIdFor(boost.site);
    const active = isActive(boost, globalOn);
    attempt(result, boost.site, () => {
      const css = active ? compileCss(boost) : "";
      const exists = listing.styles.some(({ id }) => id === styleId);
      if (css) {
        if (exists) this.api.updateStyle(styleId, css);
        else this.api.registerStyle({ id: styleId, matches: matchesFor(boost.site), css });
        record(result.applied, boost.site);
      } else if (exists && this.api.unregisterStyle(styleId)) {
        record(result.removed, boost.site);
      }
    });
    attempt(result, boost.site, () => {
      const exists = listing.scripts.some(({ id }) => id === scriptId);
      if (active && boost.jsEnabled && boost.js) {
        const spec: ScriptSpec = { id: scriptId, matches: matchesFor(boost.site), code: boost.js, runAt: "document_idle", world: boost.jsWorld };
        const signature = JSON.stringify(spec);
        if (!exists || this.scripts.get(scriptId) !== signature) {
          if (exists) this.api.unregisterScript(scriptId);
          this.scripts.delete(scriptId);
          this.api.registerScript(spec);
          this.scripts.set(scriptId, signature);
        }
        record(result.applied, boost.site);
      } else {
        if (exists && this.api.unregisterScript(scriptId)) record(result.removed, boost.site);
        this.scripts.delete(scriptId);
      }
    });
  }
}
