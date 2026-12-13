import { command, notify } from "ardia/chrome";
import { active } from "ardia/tabs";
import { emptyBoost, siteOf } from "./boost.ts";
import type { Boost } from "./boost.ts";
import { startZap } from "./zap.ts";
import * as storage from "ardia/storage";
import * as scripts from "ardia/scripts";
import { Applier } from "./apply.ts";
import type { ScriptsApi, SyncReport } from "./apply.ts";
import { loadKv } from "./kv.ts";
import { BoostStore } from "./store.ts";

const applier = new Applier({ ...scripts, list: () => scripts.list() as ReturnType<ScriptsApi["list"]> });
export const store: Promise<BoostStore> = loadKv(storage).then((kv) => new BoostStore(kv, Date.now));

export async function refresh(): Promise<SyncReport> {
  const loaded = await store;
  return applier.sync(loaded.all(), loaded.globalOn());
}

export async function manageBoost(site: string, action: "toggle" | "delete"): Promise<SyncReport> {
  const loaded = await store;
  if (action === "delete") loaded.remove(site);
  else {
    const boost = loaded.get(site);
    if (boost) loaded.put({ ...boost, enabled: !boost.enabled });
  }
  return refresh();
}

export const ready = refresh();
void ready.catch(() => {});

export type ZapResult = { boost: Boost; selector: string };
export let zapResult: Promise<ZapResult | null> = Promise.resolve(null);

async function saveZap(site: string, selector: string): Promise<ZapResult> {
  const loaded = await store;
  const existing = loaded.get(site) ?? emptyBoost(site, Date.now());
  const boost = { ...existing, zaps: [...new Set([...existing.zaps, selector])] };
  loaded.put(boost);
  const report = await refresh();
  if (report.errors.length) {
    await notify("Boost could not be applied", report.errors.map((error) => error.message).join("\n"));
  } else if (!boost.enabled || !loaded.globalOn()) {
    await notify("Zap saved", !boost.enabled
      ? "This site's boost is off. Turn it on in Boost to hide the element. JavaScript settings were not changed."
      : "All Boosts are off. Turn Boosts on to hide the element. JavaScript settings were not changed.");
  }
  return { boost, selector };
}

export async function runCommand(id: string): Promise<void> {
  if (id === "boosts.zap") {
    const tab = active();
    const site = siteOf(tab?.url ?? "");
    if (site === null || !tab) {
      await notify("Boosts", "Boosts work on websites only.");
      return;
    }
    let complete: (result: ZapResult | null) => void = () => {};
    zapResult = new Promise((resolve) => { complete = resolve; });
    try {
      await startZap(tab.id, (selector) => {
        void saveZap(site, selector).then(complete, (error: unknown) => {
          complete(null);
          void notify("Boosts", String(error)).catch(() => {});
        });
      }, {
        onCancelled: () => complete(null),
        onFallback: () => notify("Zap compatibility mode", "An isolated picker is unavailable. The picker will run in the page world; press Esc to cancel."),
      });
    } catch (error) {
      complete(null);
      throw error;
    }
    return;
  }
  if (id === "boosts.edit") {
    const site = siteOf(active()?.url ?? "");
    await notify("Boost This Site", site
      ? `Open Boost in the right dock rail to edit ${site}.`
      : "Boosts work on websites only.");
    return;
  }
  if (id !== "boosts.toggleSite" && id !== "boosts.toggleAll") return;
  const site = id === "boosts.toggleSite" ? siteOf(active()?.url ?? "") : null;
  if (id === "boosts.toggleSite" && site === null) {
    await notify("Boosts", "Boosts work on websites only.");
    return;
  }
  const loaded = await store;
  if (site !== null) {
    const boost = loaded.get(site) ?? emptyBoost(site, Date.now());
    loaded.put({ ...boost, enabled: !boost.enabled });
  } else {
    loaded.setGlobalOn(!loaded.globalOn());
  }
  const report = await refresh();
  if (report.errors.length) {
    await notify("Boost could not be applied", report.errors.map((error) => error.message).join("\n"));
  } else if (site === null) {
    await notify(loaded.globalOn() ? "Boosts on" : "Boosts off", "");
  }
}

command.on((event: { command: string }) => {
  void runCommand(event.command).catch((error: unknown) => {
    void notify("Boosts", String(error)).catch(() => {});
  });
});
