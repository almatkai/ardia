import { test } from "node:test";
import assert from "node:assert/strict";

import { HISTORY_KEY, History, MAX_HISTORY, bundleFile, normalizeEntries } from "../src/history.ts";
import type { Entry } from "../src/history.ts";
import { memoryFiles, memoryKv } from "./fakes.ts";

const entry = (id: string, updatedAt: number, patch: Partial<Entry> = {}): Entry => ({
  id,
  target: "extension",
  name: `Thing ${id}`,
  summary: "",
  providerName: "Claude Code",
  createdAt: updatedAt,
  updatedAt,
  location: `/home/me/Ardia Extensions/${id}`,
  files: [{ path: "manifest.json", size: 10 }],
  installed: true,
  extensionId: null,
  previousBoost: undefined,
  ...patch,
});

const bundle = { name: "x", summary: "", files: [{ path: "manifest.json", content: "{}" }] };

test("entries are stored newest first with their bundles beside them", async () => {
  const kv = memoryKv();
  const files = memoryFiles();
  const history = new History(kv, files);
  await history.put(entry("aaa", 1), bundle);
  await history.put(entry("bbb", 3), bundle);
  await history.put(entry("aaa", 5, { name: "Renamed" }), bundle);
  assert.deepEqual(history.entries.map((each) => each.id), ["aaa", "bbb"]);
  assert.equal(history.get("aaa")?.name, "Renamed");
  assert.deepEqual(await history.bundle("aaa"), bundle);
  const reloaded = new History(kv, files);
  assert.deepEqual((await reloaded.load()).map((each) => each.id), ["aaa", "bbb"]);
  assert.equal(reloaded.byLocation("/home/me/Ardia Extensions/bbb")?.id, "bbb");
});

test("removing an entry drops its bundle too", async () => {
  const kv = memoryKv();
  const files = memoryFiles();
  const history = new History(kv, files);
  await history.put(entry("aaa", 1), bundle);
  await history.remove("aaa");
  assert.deepEqual(history.entries, []);
  assert.equal(files.data.has(bundleFile("aaa")), false);
  assert.deepEqual(kv.data.get(HISTORY_KEY), []);
  assert.equal(await history.bundle("aaa"), null);
});

test("history keeps the newest 50 and deletes the bundles it drops", async () => {
  const kv = memoryKv();
  const files = memoryFiles();
  const history = new History(kv, files);
  for (let index = 0; index < MAX_HISTORY + 3; index++) await history.put(entry(`e${index}`, index), bundle);
  assert.equal(history.entries.length, MAX_HISTORY);
  assert.equal(history.entries[0].id, `e${MAX_HISTORY + 2}`);
  assert.equal(history.get("e0"), null);
  assert.equal(files.data.has(bundleFile("e0")), false);
  assert.equal(files.data.has(bundleFile("e3")), true);
});

test("stored entries are checked before use", () => {
  const entries = normalizeEntries([
    entry("good", 1, { extensionId: "abcdefghijklmnopabcdefghijklmnop", previousBoost: null }),
    { ...entry("bad", 1), target: "virus" },
    { ...entry("../x", 1) },
    { ...entry("nolocation", 1), location: "" },
    { ...entry("good", 2) },
    { ...entry("weird", 1), extensionId: "not-an-id", previousBoost: { css: "a", js: 3, jsEnabled: "yes" } },
    null,
  ]);
  assert.deepEqual(entries.map((each) => each.id), ["good", "weird"]);
  assert.equal(entries[0].extensionId, "abcdefghijklmnopabcdefghijklmnop");
  assert.equal(entries[0].previousBoost, null);
  assert.equal(entries[1].extensionId, null);
  assert.deepEqual(entries[1].previousBoost, { css: "a", js: "", jsEnabled: false, enabled: true });
  assert.deepEqual(normalizeEntries("nope"), []);
});

test("a damaged bundle file reads as missing", async () => {
  const files = memoryFiles();
  const history = new History(memoryKv(), files);
  files.data.set(bundleFile("aaa"), "{nope");
  assert.equal(await history.bundle("aaa"), null);
  files.data.set(bundleFile("bbb"), JSON.stringify({ name: 1, files: [{ path: "a", content: "b" }, { path: 2 }] }));
  assert.deepEqual(await history.bundle("bbb"), { name: "", summary: "", files: [{ path: "a", content: "b" }] });
});
