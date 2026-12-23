import { test } from "node:test";
import assert from "node:assert/strict";

import {
  applyBoost,
  deleteFolder,
  extensionDestination,
  findExtension,
  installExtension,
  planChanges,
  pluginDestination,
  readBoost,
  restoreBoost,
  uninstallExtension,
  writeBundle,
} from "../src/install.ts";
import { validateBundle } from "../src/validate.ts";
import type { Entry } from "../src/history.ts";
import { fakeBrowser, fakeEngine, memoryFs } from "./fakes.ts";

const ROOT = "/home/me/Ardia Extensions";
const PLUGINS = "/home/me/.config/ardia/plugins";

const extension = (name = "Copy Title") =>
  validateBundle(
    {
      name,
      summary: "",
      files: [
        { path: "manifest.json", content: JSON.stringify({ manifest_version: 3, name, version: "1.0.0", background: { service_worker: "bg.js" } }) },
        { path: "bg.js", content: "1" },
      ],
    },
    "extension",
  );

const plugin = (id = "tab-notes") =>
  validateBundle(
    {
      name: "Tab Notes",
      summary: "",
      files: [
        { path: "plugin.json", content: JSON.stringify({ manifest: 3, id, name: "Tab Notes", main: "src/main.ts" }) },
        { path: "src/main.ts", content: "export {};" },
      ],
    },
    "plugin",
  );

const entryAt = (location: string, files: string[]): Entry => ({
  id: "e1",
  target: "extension",
  name: "x",
  summary: "",
  providerName: "",
  createdAt: 0,
  updatedAt: 0,
  location,
  files: files.map((path) => ({ path, size: 1 })),
  installed: true,
  extensionId: null,
  previousBoost: undefined,
});

test("a new extension gets a free folder in ~/Ardia Extensions", async () => {
  const fs = memoryFs();
  assert.deepEqual(await extensionDestination(fs, extension(), null), { dir: `${ROOT}/copy-title`, root: ROOT });
  await fs.mkdir(`${ROOT}/copy-title`, { recursive: true });
  await fs.mkdir(`${ROOT}/copy-title-2`, { recursive: true });
  assert.equal((await extensionDestination(fs, extension(), null)).dir, `${ROOT}/copy-title-3`);
  assert.equal((await extensionDestination(fs, extension(), entryAt(`${ROOT}/copy-title`, []))).dir, `${ROOT}/copy-title`);
  await assert.rejects(extensionDestination(fs, extension(), entryAt("/etc", [])), /isn't in Ardia Extensions/);
  await assert.rejects(extensionDestination(memoryFs({ ...fs.paths(), homeDir: null }), extension(), null), /home folder/);
});

test("a plugin goes to the plugins folder under its id and never over someone else's", async () => {
  const fs = memoryFs();
  assert.deepEqual(await pluginDestination(fs, plugin(), null), { dir: `${PLUGINS}/tab-notes`, root: PLUGINS });
  await fs.mkdir(`${PLUGINS}/tab-notes`, { recursive: true });
  await assert.rejects(pluginDestination(fs, plugin(), null), /already exists/);
  assert.equal((await pluginDestination(fs, plugin(), { ...entryAt(`${PLUGINS}/tab-notes`, []), target: "plugin" })).dir, `${PLUGINS}/tab-notes`);
  await assert.rejects(pluginDestination(fs, plugin("other"), { ...entryAt(`${PLUGINS}/tab-notes`, []), target: "plugin" }), /must stay tab-notes/);
  await fs.mkdir("/data/Plugins/fresh", { recursive: true });
  await assert.rejects(pluginDestination(fs, plugin("fresh"), null), /installed plugin already uses the id fresh/);
});

test("changes compare with what is on disk and only remove files AI Maker wrote", async () => {
  const fs = memoryFs();
  const dir = `${ROOT}/copy-title`;
  await fs.mkdir(dir, { recursive: true });
  await fs.writeText(`${dir}/bg.js`, "1");
  await fs.writeText(`${dir}/old.js`, "gone");
  await fs.writeText(`${dir}/mine.txt`, "the user's own file");
  const changes = await planChanges(fs, dir, [{ path: "manifest.json", content: "{}" }, { path: "bg.js", content: "1" }, { path: "pop.js", content: "é" }], ["bg.js", "old.js", "never-there.js"]);
  assert.deepEqual(changes, [
    { path: "manifest.json", size: 2, kind: "new" },
    { path: "bg.js", size: 1, kind: "same" },
    { path: "pop.js", size: 2, kind: "new" },
    { path: "old.js", size: 0, kind: "removed" },
  ]);
  await fs.writeText(`${dir}/bg.js`, "2");
  assert.equal((await planChanges(fs, dir, [{ path: "bg.js", content: "1" }], []))[0].kind, "changed");
});

test("writing makes folders, writes every file and deletes only the removed ones", async () => {
  const fs = memoryFs();
  const destination = { dir: `${ROOT}/x`, root: ROOT };
  await fs.mkdir(destination.dir, { recursive: true });
  await fs.writeText(`${destination.dir}/old.js`, "gone");
  await fs.writeText(`${destination.dir}/keep.txt`, "mine");
  await writeBundle(fs, destination, [{ path: "manifest.json", content: "{}" }, { path: "popup/popup.js", content: "p" }], ["old.js"]);
  assert.equal(fs.files.get(`${ROOT}/x/popup/popup.js`), "p");
  assert.equal(fs.files.has(`${ROOT}/x/old.js`), false);
  assert.equal(fs.files.get(`${ROOT}/x/keep.txt`), "mine");
  await assert.rejects(writeBundle(fs, { dir: "/etc", root: ROOT }, [], []), /only writes inside its own folders/);
  await assert.rejects(deleteFolder(fs, ROOT, ROOT), /only deletes folders it made/);
  await deleteFolder(fs, ROOT, `${ROOT}/x`);
  assert.equal(await fs.exists(`${ROOT}/x`), false);
  assert.ok(fs.log.includes(`remove ${ROOT}/x -r`));
});

test("extensions install from their absolute folder and report engine errors", async () => {
  const engine = fakeEngine();
  const id = await installExtension(engine, `${ROOT}/x`);
  assert.match(id ?? "", /^[a-p]{32}$/);
  assert.deepEqual(engine.calls[0], { service: "ac_extensions_install", args: { path: `${ROOT}/x` } });
  assert.equal(await findExtension(engine, `${ROOT}/x/`), id);
  assert.equal(await findExtension(engine, `${ROOT}/y`), null);
  await uninstallExtension(engine, id ?? "");
  await uninstallExtension(engine, id ?? "");
  engine.fail = "Manifest is not valid JSON.";
  await assert.rejects(installExtension(engine, `${ROOT}/x`), /couldn't install the extension: Manifest is not valid JSON\./);
  await assert.rejects(uninstallExtension(engine, "a".repeat(32)), /couldn't remove the extension/);
  assert.equal(await installExtension({ call: async () => ({ ok: true }) }, "/x"), null);
});

test("Boosts read, apply with JavaScript off unless asked, and restore what was there", async () => {
  const browser = fakeBrowser();
  assert.equal(await readBoost(browser, "example.com"), null);
  await applyBoost(browser, "example.com", "h1{}", "alert(1)", false);
  assert.deepEqual(browser.calls.at(-1), { method: "boosts.set", params: { site: "example.com", css: "h1{}", js: "alert(1)", jsEnabled: false, enabled: true } });
  await applyBoost(browser, "example.com", "h1{}", "", true);
  assert.equal(browser.calls.at(-1)?.params.jsEnabled, false);
  assert.deepEqual(await readBoost(browser, "example.com"), { site: "example.com", enabled: true, css: "h1{}", js: "", jsEnabled: false });
  await restoreBoost(browser, "example.com", { css: "old", js: "", jsEnabled: false, enabled: false });
  assert.deepEqual(browser.boosts.get("example.com"), { site: "example.com", enabled: false, css: "old", js: "", jsEnabled: false });
  browser.boosts.set("example.com", { site: "example.com", enabled: true, css: "ai", js: "ai()", jsEnabled: true });
  await restoreBoost(browser, "example.com", null);
  assert.deepEqual(browser.calls.at(-1), { method: "boosts.set", params: { site: "example.com", css: "", js: "", jsEnabled: false } });
  assert.deepEqual(browser.boosts.get("example.com"), { site: "example.com", enabled: true, css: "", js: "", jsEnabled: false });
  browser.missing = true;
  assert.equal(await readBoost(browser, "example.com"), null);
  await assert.rejects(applyBoost(browser, "example.com", "a", "", false), /can't change Boosts from plugins yet/);
});
