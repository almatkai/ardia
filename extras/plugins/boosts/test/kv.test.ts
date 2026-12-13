import { test } from "node:test";
import assert from "node:assert/strict";

import { loadKv } from "../src/kv.ts";

function setup() {
  const entries = new Map<string, unknown>([["boost:example.com", { css: "h1{color:red}" }], ["settings:globalOn", false]]);
  const reads: string[] = [];
  const storage = {
    async keys() { reads.push("keys"); return [...entries.keys()]; },
    async get(key: string) { reads.push(key); return entries.get(key); },
    async set(key: string, value: unknown) { entries.set(key, value); },
    async remove(key: string) { return entries.delete(key); },
  };
  return { entries, reads, storage };
}

function drain() {
  return new Promise<void>((resolve) => setImmediate(resolve));
}

test("loadKv reads every existing key once and serves subsequent reads from memory", async () => {
  const { storage, reads } = setup();
  const kv = await loadKv(storage);
  assert.deepEqual(kv.keys(), ["boost:example.com", "settings:globalOn"]);
  assert.deepEqual(kv.get("boost:example.com"), { css: "h1{color:red}" });
  assert.equal(kv.get("settings:globalOn"), false);
  assert.equal(kv.get("missing"), undefined);
  assert.deepEqual(reads, ["keys", "boost:example.com", "settings:globalOn"]);
});

test("set and remove change the cache immediately and write through asynchronously", async () => {
  const { storage, entries } = setup();
  const kv = await loadKv(storage);
  kv.set("new", 42);
  assert.equal(kv.get("new"), 42);
  assert.ok(kv.keys().includes("new"));
  kv.remove("boost:example.com");
  assert.equal(kv.get("boost:example.com"), undefined);
  assert.ok(!kv.keys().includes("boost:example.com"));
  await drain();
  assert.equal(entries.get("new"), 42);
  assert.ok(!entries.has("boost:example.com"));
});

test("rejected writes report errors without throwing or losing cache edits", async () => {
  const { storage } = setup();
  const errors: unknown[] = [];
  const failure = new Error("storage full");
  storage.set = async () => { throw failure; };
  storage.remove = async () => { throw failure; };
  const kv = await loadKv(storage, (error) => { errors.push(error); });
  assert.doesNotThrow(() => kv.set("new", 42));
  assert.doesNotThrow(() => kv.remove("settings:globalOn"));
  await drain();
  assert.deepEqual(errors, [failure, failure]);
  assert.equal(kv.get("new"), 42);
  assert.equal(kv.get("settings:globalOn"), undefined);
});

test("writes stay ordered and a rejection does not block later persistence", async () => {
  const { storage, entries } = setup();
  let release: () => void = () => {};
  const blocked = new Promise<void>((resolve) => { release = resolve; });
  storage.set = async (key, value) => {
    if (value === 1) await blocked;
    if (value === "fail") throw new Error("failed write");
    entries.set(key, value);
  };
  const kv = await loadKv(storage);
  kv.set("new", 1);
  kv.set("new", 2);
  kv.set("new", "fail");
  kv.remove("new");
  assert.equal(kv.get("new"), undefined);
  await drain();
  release();
  await drain();
  assert.ok(!entries.has("new"));
});

test("startup read failures reject rather than returning an incomplete cache", async () => {
  const { storage } = setup();
  storage.get = async () => { throw new Error("cannot read"); };
  await assert.rejects(loadKv(storage), /cannot read/);
});
