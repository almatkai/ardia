import type { Kv } from "./store.ts";

export type AsyncStorage = {
  get(key: string): Promise<unknown>;
  set(key: string, value: unknown): Promise<void>;
  remove(key: string): Promise<boolean>;
  keys(): Promise<string[]>;
};

export async function loadKv(storage: AsyncStorage, onError: (error: unknown) => void = () => {}): Promise<Kv> {
  const entries = new Map<string, unknown>();
  for (const key of await storage.keys()) entries.set(key, await storage.get(key));
  let pending = Promise.resolve();
  const write = (action: () => Promise<unknown>) => {
    pending = pending.then(action).then(() => {}, (error) => {
      try {
        onError(error);
      } catch {}
    });
  };
  return {
    get: (key) => entries.get(key),
    keys: () => [...entries.keys()],
    set(key, value) {
      entries.set(key, value);
      write(() => storage.set(key, value));
    },
    remove(key) {
      entries.delete(key);
      write(() => storage.remove(key));
    },
  };
}
