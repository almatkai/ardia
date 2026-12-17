import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import test from "node:test";
import { emptyBoost, scriptIdFor, styleIdFor } from "../src/boost.ts";
import { cdpModule } from "./fakeCdp.ts";

const modules = {
  "ardia/cdp": cdpModule,
  "ardia/storage": `
    const values = new Map();
    export const keys = async () => [...values.keys()];
    export const get = async (key) => values.get(key);
    export const set = async (key, value) => { values.set(key, value); };
    export const remove = async (key) => values.delete(key);
  `,
  "ardia/scripts": `
    export const styles = new Map();
    export const scripts = new Map();
    export const refusals = new Set();
    export const list = () => ({ styles: [...styles.keys()].map(id => ({ id })), scripts: [...scripts.keys()].map(id => ({ id })) });
    export const registerStyle = (spec) => { if (refusals.has(spec.id)) throw new Error('style refused'); styles.set(spec.id, spec); };
    export const updateStyle = (id, css) => { styles.set(id, { ...styles.get(id), css }); };
    export const unregisterStyle = (id) => styles.delete(id);
    export const registerScript = (spec) => { scripts.set(spec.id, spec); };
    export const unregisterScript = (id) => scripts.delete(id);
  `,
  "ardia/chrome": `
    export const notifications = [];
    export const handlers = [];
    export const command = { on: (handler) => handlers.push(handler) };
    export const notify = async (title, body) => { notifications.push({ title, body }); };
  `,
  "ardia/tabs": `
    let tab = { id: 'active-tab', url: "https://example.com/" };
    export const active = () => tab;
    export const navigate = (url) => { tab = url === null ? null : { id: 'active-tab', url }; };
  `,
};

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (Object.hasOwn(modules, specifier)) {
      return { url: `data:text/javascript,${encodeURIComponent(modules[specifier as keyof typeof modules])}`, shortCircuit: true };
    }
    return nextResolve(specifier, context);
  },
});

const { runCommand, store, ready, refresh, manageBoost } = await import("../src/main.ts");
const { styles, scripts, refusals } = await import("ardia/scripts");
const cdp = await import("ardia/cdp");
const drain = () => new Promise<void>((resolve) => setImmediate(resolve));
const pickAd = () => {
  const session = cdp.calls.findLast((call: { method: string }) => call.method === "attach").session;
  cdp.binding(session, { kind: "pick", path: [{ tag: "div", id: "ad", classes: [], nth: 1 }], counts: [1] });
};
const { notifications, handlers } = await import("ardia/chrome");
const { navigate } = await import("ardia/tabs");
await ready;

test("commands use the active site, persist toggles and apply/remove its CSS", async () => {
  const loaded = await store;
  loaded.put({ ...emptyBoost("example.com", 1), css: "h1 { color: red; }" });
  await refresh();
  assert.ok(styles.has(styleIdFor("example.com")));
  await runCommand("boosts.toggleSite");
  assert.equal(loaded.get("example.com")?.enabled, false);
  assert.equal(styles.size, 0);
  await runCommand("boosts.toggleSite");
  assert.equal(loaded.get("example.com")?.enabled, true);
  assert.ok(styles.has(styleIdFor("example.com")));
});

test("All Boosts On/Off and Delete use refresh to remove both registrations, even away from the active site", async () => {
  const loaded = await store;
  const site = "managed.example";
  loaded.put({ ...emptyBoost(site, 1), css: "body{color:red}", js: "trusted()", jsEnabled: true });
  await refresh();
  assert.ok(styles.has(styleIdFor(site)));
  assert.ok(scripts.has(scriptIdFor(site)));
  assert.deepEqual((await manageBoost(site, "toggle")).errors, []);
  assert.equal(loaded.get(site)?.enabled, false);
  assert.equal(styles.has(styleIdFor(site)), false);
  assert.equal(scripts.has(scriptIdFor(site)), false);
  await manageBoost(site, "toggle");
  assert.ok(styles.has(styleIdFor(site)));
  assert.ok(scripts.has(scriptIdFor(site)));
  assert.deepEqual((await manageBoost(site, "delete")).errors, []);
  assert.equal(loaded.get(site), null);
  assert.equal(styles.has(styleIdFor(site)), false);
  assert.equal(scripts.has(scriptIdFor(site)), false);
  const before = loaded.all();
  await manageBoost("absent.example", "toggle");
  assert.deepEqual(loaded.all(), before);
});

test("the global command unregisters boosts and reports its on/off state", async () => {
  await runCommand("boosts.toggleAll");
  assert.equal((await store).globalOn(), false);
  assert.equal(styles.size, 0);
  assert.equal(notifications.at(-1)?.title, "Boosts off");
  await runCommand("boosts.toggleAll");
  assert.equal((await store).globalOn(), true);
  assert.equal(notifications.at(-1)?.title, "Boosts on");
});

test("internal pages and absent active tabs cannot create boosts", async () => {
  const before = (await store).all();
  for (const url of ["ardia://settings", null]) {
    navigate(url);
    await runCommand("boosts.toggleSite");
    assert.equal(notifications.at(-1)?.body, "Boosts work on websites only.");
    await runCommand("boosts.edit");
    assert.equal(notifications.at(-1)?.body, "Boosts work on websites only.");
  }
  assert.deepEqual((await store).all(), before);
});

test("edit points to the dock and Zap creates, saves and immediately applies a site's CSS without JS", async () => {
  navigate("https://new.example/other");
  await runCommand("boosts.edit");
  assert.match(notifications.at(-1)?.body, /Open Boost in the right dock rail to edit new.example/);
  await runCommand("boosts.zap");
  pickAd();
  await drain();
  const boost = (await store).get("new.example");
  assert.deepEqual(boost?.zaps, ["#ad"]);
  assert.equal(boost?.jsEnabled, false);
  assert.match(styles.get(styleIdFor("new.example"))?.css, /#ad \{ display: none !important; \}/);
  assert.equal(scripts.size, 0);
  assert.equal(handlers.length, 1);
  handlers[0]({ command: "boosts.zap" });
  await drain();
  pickAd();
  await drain();
  assert.deepEqual((await store).get("new.example")?.zaps, ["#ad"]);
});

test("Zap on an off boost saves but never reactivates its CSS or opted-in JavaScript", async () => {
  const loaded = await store;
  navigate("https://off.example/");
  loaded.put({ ...emptyBoost("off.example", 1), enabled: false, jsEnabled: true, js: "danger()" });
  await runCommand("boosts.zap");
  pickAd();
  await drain();
  const boost = loaded.get("off.example");
  assert.equal(boost?.enabled, false);
  assert.equal(boost?.jsEnabled, true);
  assert.deepEqual(boost?.zaps, ["#ad"]);
  assert.equal(styles.has(styleIdFor("off.example")), false);
  assert.equal(scripts.size, 0);
  assert.match(notifications.at(-1)?.body, /off/);
});

test("Zap reports apply failures while keeping the saved selector", async () => {
  navigate("https://refused.example/");
  refusals.add(styleIdFor("refused.example"));
  await runCommand("boosts.zap");
  pickAd();
  await drain();
  assert.deepEqual((await store).get("refused.example")?.zaps, ["#ad"]);
  assert.equal(notifications.at(-1)?.title, "Boost could not be applied");
  assert.equal(notifications.at(-1)?.body, "style refused");
  refusals.clear();
});

test("Zap respects global off and rejects non-web tabs", async () => {
  const loaded = await store;
  loaded.setGlobalOn(false);
  navigate("https://global-off.example/");
  await runCommand("boosts.zap");
  pickAd();
  await drain();
  assert.match(notifications.at(-1)?.body, /off/);
  assert.equal(styles.has(styleIdFor("global-off.example")), false);
  loaded.setGlobalOn(true);
  for (const url of ["ardia://settings", null]) {
    navigate(url);
    const before = cdp.calls.length;
    await runCommand("boosts.zap");
    assert.equal(notifications.at(-1)?.body, "Boosts work on websites only.");
    assert.equal(cdp.calls.length, before);
  }
});
