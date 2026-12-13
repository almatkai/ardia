import assert from "node:assert/strict";
import test from "node:test";
import { emptyBoost } from "../src/boost.ts";
import { BoostStore } from "../src/store.ts";
import { BoostFiles, MAX_TRANSFER_BYTES } from "../src/transfer.ts";

function setup() {
  const values = new Map<string, unknown>();
  const store = new BoostStore({
    get: (key) => values.get(key), set: (key, value) => { values.set(key, value); },
    remove: (key) => { values.delete(key); }, keys: () => [...values.keys()],
  }, () => 1);
  const files = new Map<string, string>();
  const notifications: string[] = [];
  let applied = 0;
  const fs = {
    paths: () => ({ homeDir: "/fake/home" }),
    exists: async (path: string) => files.has(path),
    stat: async (path: string) => {
      if (!files.has(path)) throw new Error("unreadable file");
      return { size: new TextEncoder().encode(files.get(path)!).length };
    },
    readText: async (path: string) => {
      if (!files.has(path)) throw new Error("unreadable file");
      return files.get(path)!;
    },
    writeText: async (path: string, text: string) => {
      assert.equal(files.has(path), false);
      files.set(path, text);
    },
  };
  const transfers = new BoostFiles(fs, async (_title, body) => { notifications.push(body); });
  const apply = async () => { applied++; return { applied: [], removed: [], errors: [] }; };
  return { store, files, fs, notifications, transfers, apply, applied: () => applied };
}

test("export chooses dated Downloads paths without overwriting and remembers the full path for import", async () => {
  const { store, files, notifications, transfers } = setup();
  const base = "/fake/home/Downloads/ardia-boosts-2026-12-13";
  store.put({ ...emptyBoost("example.com", 1), js: "kept()", jsEnabled: true });
  files.set(`${base}.json`, "existing");
  const paths = await Promise.all([transfers.export(store, "2026-12-13"), transfers.export(store, "2026-12-13")]);
  assert.deepEqual(paths, [`${base}-2.json`, `${base}-3.json`]);
  assert.equal(files.get(`${base}.json`), "existing");
  assert.equal(files.get(paths[0]), store.exportJson());
  assert.deepEqual(notifications, paths);
  assert.equal(transfers.lastExportPath, paths[1]);
});

test("import reads before changing the store, applies once and returns counts plus the JS safety message", async () => {
  const { store, files, transfers, apply, applied } = setup();
  store.put({ ...emptyBoost("example.com", 1), jsEnabled: true });
  files.set("/fake/import.json", JSON.stringify([
    { ...emptyBoost("example.com", 2), jsEnabled: true, js: "kept()" }, emptyBoost("new.example", 2), { site: "bad" },
  ]));
  assert.equal(await transfers.import(store, "/fake/import.json", apply),
    "Imported 1, replaced 1, skipped 1. JavaScript is off for imported boosts.");
  assert.equal(applied(), 1);
  assert.equal(store.get("example.com")?.jsEnabled, false);
  assert.equal(store.get("example.com")?.js, "kept()");
});

test("missing and unreadable files leave the store and registrations unchanged", async () => {
  const { store, files, fs, transfers, apply, applied } = setup();
  store.put(emptyBoost("example.com", 1));
  const before = store.exportJson();
  await assert.rejects(transfers.import(store, "/fake/missing.json", apply), /unreadable/);
  files.set("/fake/denied.json", "[]");
  fs.readText = async () => { throw new Error("permission denied"); };
  await assert.rejects(transfers.import(store, "/fake/denied.json", apply), /permission denied/);
  assert.equal(store.exportJson(), before);
  assert.equal(applied(), 0);
});

test("transfer byte budgets reject oversized exports before writes and oversized imports before mutation", async () => {
  const { store, files, transfers, apply, applied } = setup();
  store.put({ ...emptyBoost("example.com", 1), css: "é".repeat(MAX_TRANSFER_BYTES / 2) });
  await assert.rejects(transfers.export(store, "2026-12-13"), /8 MiB/);
  assert.equal(files.size, 0);
  assert.equal(transfers.lastExportPath, "");
  const before = store.exportJson();
  files.set("/fake/large.json", " ".repeat(MAX_TRANSFER_BYTES + 1));
  await assert.rejects(transfers.import(store, "/fake/large.json", apply), /8 MiB/);
  assert.equal(store.exportJson(), before);
  assert.equal(applied(), 0);
});

test("failed exports do not change the last path and a later export can succeed", async () => {
  const { store, fs, transfers } = setup();
  const write = fs.writeText;
  fs.writeText = async () => { throw new Error("disk full"); };
  await assert.rejects(transfers.export(store, "2026-12-13"), /disk full/);
  assert.equal(transfers.lastExportPath, "");
  fs.writeText = write;
  assert.match(await transfers.export(store, "2026-12-13"), /Downloads\/ardia-boosts-2026-12-13.json$/);
});

test("import reports application errors after preserving the imported data", async () => {
  const { store, files, transfers } = setup();
  files.set("/fake/import.json", JSON.stringify([{ ...emptyBoost("example.com", 1), jsEnabled: true }]));
  let reloaded = false;
  await assert.rejects(transfers.import(store, "/fake/import.json", async () => {
    assert.equal(reloaded, true);
    return { applied: [], removed: [], errors: [{ site: "example.com", message: "style refused" }] };
  }, () => {
    assert.equal(store.get("example.com")?.jsEnabled, false);
    reloaded = true;
  }), /style refused/);
  assert.ok(store.get("example.com"));
});
