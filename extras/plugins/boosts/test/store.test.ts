import { test } from "node:test";
import assert from "node:assert/strict";

import { emptyBoost } from "../src/boost.ts";
import { BoostStore } from "../src/store.ts";
import type { Kv } from "../src/store.ts";

function setup(now: () => number = () => 123): { kv: Kv; store: BoostStore } {
  const entries = new Map<string, unknown>();
  const kv: Kv = {
    get: (key) => entries.get(key),
    set: (key, value) => { entries.set(key, structuredClone(value)); },
    remove: (key) => { entries.delete(key); },
    keys: () => [...entries.keys()],
  };
  return { kv, store: new BoostStore(kv, now) };
}

test("put persists a boost under its site and remove clears it", () => {
  const { kv, store } = setup();
  const boost = { ...emptyBoost("example.com", 123), css: "h1 { color: red; }", js: "alert(1)", zaps: ["#ad"] };
  store.put(boost);
  assert.deepEqual(store.get("example.com"), boost);
  assert.deepEqual(new BoostStore(kv, () => 456).all(), [boost]);
  assert.ok(kv.keys().includes("boost:example.com"));
  store.remove("example.com");
  assert.equal(store.get("example.com"), null);
  assert.deepEqual(store.all(), []);
  assert.ok(!kv.keys().includes("boost:example.com"));
});

test("put timestamps edits with the injected clock without changing the caller", () => {
  const { store } = setup(() => 456);
  const boost = emptyBoost("example.com", 123);
  store.put(boost);
  assert.equal(store.get("example.com")?.updatedAt, 456);
  assert.equal(boost.updatedAt, 123);
});

test("corrupt and incomplete records are skipped without throwing", () => {
  const { kv, store } = setup();
  const boost = emptyBoost("example.com", 123);
  store.put(boost);
  kv.set("boost:x", 42);
  kv.set("boost:broken", "{broken");
  kv.set("boost:missing", { site: "missing" });
  kv.set("settings:other", "ignored");
  assert.deepEqual(store.all(), [boost]);
  assert.equal(store.get("x"), null);
  assert.equal(store.get("missing"), null);
});

test("every required field is validated on read", () => {
  const { kv, store } = setup();
  const boost = emptyBoost("example.com", 123);
  for (const patch of [
    { site: 1 }, { enabled: "yes" }, { css: 1 }, { js: null }, { jsEnabled: 1 },
    { jsWorld: "OTHER" }, { zaps: [1] }, { look: null }, { look: { font: 4 } },
    { look: { invert: "yes" } }, { updatedAt: "123" }, { updatedAt: Infinity },
  ]) {
    kv.set("boost:example.com", { ...boost, ...patch });
    assert.equal(store.get("example.com"), null);
    assert.deepEqual(store.all(), []);
  }
  const { css, ...missingCss } = boost;
  kv.set("boost:example.com", missingCss);
  assert.equal(store.get("example.com"), null);
});

test("missing look fields use empty boost defaults", () => {
  const { kv, store } = setup();
  kv.set("boost:example.com", { ...emptyBoost("example.com", 123), look: { font: "Inter" } });
  assert.deepEqual(store.get("example.com")?.look, { font: "Inter", accent: null, background: null, text: null, invert: false });
});

test("global switch defaults on and persists off", () => {
  const { kv, store } = setup();
  assert.equal(store.globalOn(), true);
  store.setGlobalOn(false);
  assert.equal(kv.get("settings:globalOn"), false);
  assert.equal(new BoostStore(kv, () => 0).globalOn(), false);
  store.setGlobalOn(true);
  assert.equal(store.globalOn(), true);
});

test("export and import preserve boosts and their timestamps", () => {
  const { store } = setup();
  store.put(emptyBoost("example.com", 0));
  store.put({ ...emptyBoost("github.com", 0), enabled: false, jsEnabled: true, jsWorld: "MAIN" });
  const target = setup(() => 999).store;
  assert.deepEqual(target.importJson(store.exportJson()), { added: 2, skipped: 0 });
  assert.deepEqual(target.all(), store.all());
});

test("import tolerates invalid JSON and counts invalid entries", () => {
  const { store } = setup();
  assert.deepEqual(store.importJson("garbage"), { added: 0, skipped: 0 });
  assert.deepEqual(store.importJson("null"), { added: 0, skipped: 0 });
  assert.deepEqual(store.importJson(JSON.stringify([emptyBoost("example.com", 12), 42, { site: "broken" }])), { added: 1, skipped: 2 });
  assert.equal(store.get("example.com")?.updatedAt, 12);
});
