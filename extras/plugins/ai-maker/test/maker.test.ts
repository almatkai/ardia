import { test } from "node:test";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";

import { Maker, PROVIDERS_KEY } from "../src/maker.ts";
import type { ProviderDraft } from "../src/maker.ts";
import { LEASE_MS } from "../src/session.ts";
import { ProcessHub } from "../src/cli.ts";
import { fakeHost, fakeNet, until } from "./fakes.ts";

const MOCK = fileURLToPath(new URL("../mock/ai-maker-mock.sh", import.meta.url));
const ROOT = "/home/me/Ardia Extensions";
const KEY = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz";

function draft(maker: Maker, patch: Partial<ProviderDraft>): ProviderDraft {
  return { ...maker.draftFor(patch.kind ?? "custom-cli"), ...patch };
}

async function withMock(target: "extension" | "boost" | "plugin" = "extension") {
  const rig = fakeHost();
  const maker = new Maker(rig.host);
  await maker.start();
  assert.ok(await maker.saveProvider(draft(maker, { kind: "custom-cli", name: "Mock", commandLine: ["sh", MOCK] })));
  maker.setTarget(target);
  return { ...rig, maker };
}

test("an extension is made, shown with its permissions, installed only on Install, refined and removed", async () => {
  const { maker, fs, engine } = await withMock("extension");
  await maker.make("a button that copies the title", false);
  const result = maker.view.result;
  assert.equal(maker.view.error, null);
  assert.ok(result);
  assert.equal(result.checked.bundle.name, "Mock Copy Title");
  assert.deepEqual(result.checked.access, ["Permissions: activeTab, scripting"]);
  assert.equal(result.destination, `${ROOT}/mock-copy-title`);
  assert.deepEqual(result.changes.map((change) => `${change.path}:${change.kind}`), ["manifest.json:new", "background.js:new"]);
  assert.equal(engine.calls.length, 0);
  assert.equal(fs.files.size, 0);

  await maker.commit();
  assert.equal(maker.view.error, null);
  assert.match(maker.view.notice ?? "", /Installed Mock Copy Title from ~\/Ardia Extensions\/mock-copy-title\./);
  assert.ok(fs.files.has(`${ROOT}/mock-copy-title/manifest.json`));
  assert.deepEqual(engine.calls[0], { service: "ac_extensions_install", args: { path: `${ROOT}/mock-copy-title` } });
  const entry = maker.view.history[0];
  assert.equal(entry.installed, true);
  assert.match(entry.extensionId ?? "", /^[a-p]{32}$/);

  await maker.refine("make it blue");
  assert.equal(maker.view.result?.entryId, entry.id);
  assert.deepEqual(maker.view.result?.changes.map((change) => change.kind), ["same", "same"]);

  await maker.openFolder();
  await maker.removeEntry(entry.id);
  assert.equal(maker.view.error, null);
  assert.deepEqual(engine.calls.at(-1), { service: "ac_extensions_uninstall", args: { id: entry.extensionId } });
  assert.equal(await fs.exists(`${ROOT}/mock-copy-title`), false);
  assert.deepEqual(maker.view.history, []);
  assert.equal(maker.view.result, null);
});

test("a Boost goes to the active site with JavaScript off, can turn it on, and removing it restores the old Boost", async () => {
  const { maker, browser } = await withMock("boost");
  browser.boosts.set("example.com", { site: "example.com", enabled: true, css: "body{}", js: "", jsEnabled: false });
  await maker.make("make headings red", false);
  const result = maker.view.result;
  assert.ok(result);
  assert.equal(result.site, "example.com");
  assert.equal(result.jsEnabled, false);
  assert.deepEqual(result.changes.map((change) => `${change.path}:${change.kind}`), ["boost.css:changed", "boost.js:new"]);
  assert.ok(result.checked.warnings.some((line) => /stays off/.test(line)));

  await maker.commit();
  assert.match(maker.view.notice ?? "", /JavaScript is off until you turn on Run JavaScript/);
  assert.equal(browser.boosts.get("example.com")?.jsEnabled, false);
  assert.match(browser.boosts.get("example.com")?.css ?? "", /color: red/);

  await maker.setJavaScript(true);
  assert.equal(browser.boosts.get("example.com")?.jsEnabled, true);

  await maker.removeEntry(maker.view.history[0].id);
  assert.deepEqual(browser.boosts.get("example.com"), { site: "example.com", enabled: true, css: "body{}", js: "", jsEnabled: false });
});

test("a Boost needs a website", async () => {
  const { maker, tab } = await withMock("boost");
  tab.current = { url: "ardia://settings", title: "Settings" };
  await maker.make("x", false);
  assert.match(maker.view.error ?? "", /Open a website first/);
  assert.equal(maker.view.busy, null);
});

test("a plugin saves to the plugins folder, stays off, and a second one with the same id is blocked", async () => {
  const { maker, fs } = await withMock("plugin");
  await maker.make("show the tab title", true);
  assert.equal(maker.view.result?.checked.pluginId, "mock-tab-title");
  assert.ok(maker.view.result?.checked.access[0].startsWith("What it gets: Tabs; Browser chrome"));
  await maker.commit();
  assert.match(maker.view.notice ?? "", /Saved to ~\/\.config\/ardia\/plugins\/mock-tab-title\. Turn it on in Settings › Plugins/);
  assert.ok(fs.files.has("/home/me/.config/ardia/plugins/mock-tab-title/src/panel.tsx"));
  maker.clearResult();
  await maker.make("again", false);
  assert.match(maker.view.result?.blocked ?? "", /already exists/);
  await maker.commit();
  assert.equal(maker.view.history.length, 1);
});

test("Stop kills a running command and the panel closing stops it too", async () => {
  const rig = fakeHost();
  const maker = new Maker(rig.host);
  await maker.start();
  await maker.saveProvider(draft(maker, { kind: "custom-cli", name: "Slow", commandLine: ["sh", "-c", "sleep 30"] }));
  const pending = maker.make("anything", false);
  await until(() => rig.node.spawned.length === 1);
  assert.match(maker.view.busy ?? "", /Asking Slow/);
  assert.equal(maker.stop(), true);
  await pending;
  assert.equal(maker.view.busy, null);
  assert.equal(maker.view.notice, "Stopped.");
  assert.equal(maker.view.error, null);
  assert.equal(maker.stop(), false);

  const lease = maker.attach(() => {});
  maker.beat(lease);
  const second = maker.make("anything", false);
  await until(() => rig.node.spawned.length === 2 && [...rig.timers.live.values()].some((timer) => timer.ms === 2000));
  rig.timers.fire((ms) => ms === 2000);
  assert.ok(maker.view.busy);
  rig.time.advance(LEASE_MS + 1);
  rig.timers.fire((ms) => ms === 2000);
  await second;
  assert.equal(maker.view.notice, "Stopped because the AI Maker panel closed.");
});

test("a failing command reports its exit, and a missing one says how to install it", async () => {
  const rig = fakeHost();
  const maker = new Maker(rig.host);
  await maker.start();
  await maker.saveProvider(draft(maker, { kind: "custom-cli", name: "Broken", commandLine: ["sh", "-c", "echo 'please log in' >&2; exit 3"] }));
  await maker.make("x", false);
  assert.match(maker.view.error ?? "", /^Broken exited with code 3:\nplease log in/);
  await maker.saveProvider(draft(maker, { kind: "custom-cli", name: "Gone", commandLine: ["ai-maker-no-such-program"] }));
  await maker.select(maker.view.providers[1].id);
  await maker.make("x", false);
  assert.match(maker.view.error ?? "", /ai-maker-no-such-program isn't installed or isn't on your login PATH/);
});

test("API keys live only in the keychain, show masked, and never leak into errors", async () => {
  const net = fakeNet((url) => ({ status: 401, body: JSON.stringify({ error: { message: `bad key ${KEY}` } }), ...(url.includes("/models") ? { status: 200, body: "{}" } : {}) }));
  const rig = fakeHost({ net: net.net });
  const maker = new Maker(rig.host);
  await maker.start();
  assert.equal(await maker.saveProvider(draft(maker, { kind: "anthropic", key: null })), false);
  assert.match(maker.view.error ?? "", /needs an API key/);
  assert.ok(await maker.saveProvider(draft(maker, { kind: "anthropic", key: KEY })));
  const provider = maker.view.providers[0];
  assert.equal(rig.secrets.data.get(`key-${provider.id}`), KEY);
  assert.ok(!JSON.stringify(rig.kv.data.get(PROVIDERS_KEY)).includes(KEY));
  assert.match(maker.view.keyHints[provider.id], /^Key saved \(sk-ant-•+wxyz\)$/);

  await maker.testProvider(provider.id);
  assert.equal(maker.view.status[provider.id].state, "ok");
  assert.equal(net.requests[0].url, "https://api.anthropic.com/v1/models?limit=1");

  await maker.make("x", false);
  assert.equal(net.requests[1].url, "https://api.anthropic.com/v1/messages");
  assert.equal(net.requests[1].init.headers["x-api-key"], KEY);
  assert.match(maker.view.error ?? "", /refused the key \(401\): bad key \[key\]/);
  assert.ok(!(maker.view.error ?? "").includes(KEY));

  const edited = maker.draftOf(provider.id);
  assert.ok(edited);
  assert.ok(await maker.saveProvider({ ...edited, removeKey: false, key: null, model: "claude-opus-5" }));
  assert.equal(rig.secrets.data.get(`key-${provider.id}`), KEY);
  await maker.removeProvider(provider.id);
  assert.equal(rig.secrets.data.has(`key-${provider.id}`), false);
  assert.deepEqual(maker.view.providers, []);
});

test("Find Installed Tools adds only the command-line tools that answer --version", async () => {
  const hub = new ProcessHub({
    spawn: async (command) => {
      if (command !== "claude" && command !== "codex") throw new Error(`${command} wasn't found on PATH`);
      const id = command === "claude" ? 1 : 2;
      queueMicrotask(() => {
        hub.output({ id, stream: "stdout", data: `${command} 1.2.3\n` });
        hub.exit({ id, code: 0, signal: null });
      });
      return { id };
    },
    write: async () => {},
    closeStdin: () => true,
    kill: async () => {},
  });
  const rig = fakeHost({ processes: hub });
  const maker = new Maker(rig.host);
  await maker.start();
  await maker.detect();
  assert.deepEqual(maker.view.providers.map((provider) => provider.kind), ["claude", "codex"]);
  assert.match(maker.view.notice ?? "", /Added Claude Code, OpenAI Codex \(ChatGPT\)\./);
  assert.equal(maker.view.selected, maker.view.providers[0].id);
  assert.equal(maker.view.status[maker.view.providers[0].id].text, "Found claude 1.2.3");
});

test("custom servers need https for keys and a model name", async () => {
  const rig = fakeHost();
  const maker = new Maker(rig.host);
  await maker.start();
  assert.equal(await maker.saveProvider(draft(maker, { kind: "custom-api", baseUrl: "http://10.1.1.1/v1", model: "m", key: "secret-value-1234" })), false);
  assert.match(maker.view.error ?? "", /Use https/);
  assert.equal(await maker.saveProvider(draft(maker, { kind: "custom-api", model: "" })), false);
  assert.match(maker.view.error ?? "", /model name/);
  assert.ok(await maker.saveProvider(draft(maker, { kind: "custom-api", model: "llama3.1" })));
  assert.equal(await maker.saveProvider(draft(maker, { kind: "custom-cli", commandLine: [] })), false);
});
