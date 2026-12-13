import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import test from "node:test";
import { emptyBoost, styleIdFor } from "../src/boost.ts";

const modules = {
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
    export const list = () => ({ styles: [...styles.keys()].map(id => ({ id })), scripts: [...scripts.keys()].map(id => ({ id })) });
    export const registerStyle = (spec) => { styles.set(spec.id, spec); };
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
    let tab = { url: "https://example.com/" };
    export const active = () => tab;
    export const navigate = (url) => { tab = url === null ? null : { url }; };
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

const { runCommand, store, ready, refresh } = await import("../src/main.ts");
const { styles } = await import("ardia/scripts");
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

test("edit points to the contributed dock and Zap uses the coming-soon stub", async () => {
  navigate("https://www.example.com/other");
  await runCommand("boosts.edit");
  assert.match(notifications.at(-1)?.body, /Open Boost in the right dock rail to edit example.com/);
  await runCommand("boosts.zap");
  assert.match(notifications.at(-1)?.body, /coming soon/);
  assert.equal(handlers.length, 1);
  handlers[0]({ command: "boosts.zap" });
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.match(notifications.at(-1)?.body, /coming soon/);
});
