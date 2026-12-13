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

export const ready = refresh();
void ready.catch(() => {});
