import { test } from "node:test";
import assert from "node:assert/strict";

import { PLUGIN_REFERENCE, PROTOCOL, combinedPrompt, systemPrompt, userPrompt } from "../src/prompts.ts";
import { parseBundle } from "../src/protocol.ts";

test("every system prompt names its target and carries the output protocol", () => {
  for (const target of ["extension", "boost", "plugin"] as const) {
    const system = systemPrompt(target);
    assert.ok(system.startsWith(`AI Maker target: ${target}\n`));
    assert.ok(system.includes(PROTOCOL));
    assert.ok(system.includes("```json"));
  }
  assert.match(systemPrompt("extension"), /manifest_version": 3/);
  assert.match(systemPrompt("extension"), /No remote code/);
  assert.match(systemPrompt("boost"), /boost\.css, boost\.js, or both/);
  assert.ok(systemPrompt("plugin").includes(PLUGIN_REFERENCE));
  assert.ok(!systemPrompt("extension").includes(PLUGIN_REFERENCE));
});

test("the plugin reference covers the manifest, host modules and views", () => {
  for (const needle of ['"manifest": 3', "ardia/tabs", "ardia/storage", "ardia/net", "ardia/process", "ardia/fs", "ardia/chrome", "cx.useState", "TextInput", "500 ms"]) {
    assert.ok(PLUGIN_REFERENCE.includes(needle), needle);
  }
  assert.ok(PLUGIN_REFERENCE.length < 12_000);
});

test("a new request says what to make, with the tab only when asked", () => {
  const plain = userPrompt({ target: "extension", description: "copy\u0007 the title", tab: null, previous: null, boost: null, pluginId: null });
  assert.match(plain, /^Make a Chrome extension\./);
  assert.match(plain, /What the user wants:\ncopy +the title/);
  assert.doesNotMatch(plain, /looking at/);
  const withTab = userPrompt({ target: "plugin", description: "x", tab: { url: "https://a.example/", title: "A\nB" }, previous: null, boost: null, pluginId: null });
  assert.match(withTab, /looking at https:\/\/a\.example\/ \(A B\)/);
});

test("a Boost request carries the site and its current Boost in safe fences", () => {
  const prompt = userPrompt({
    target: "boost",
    description: "hide ads",
    tab: { url: "https://www.example.com/a", title: "Example" },
    previous: null,
    boost: { site: "example.com", css: "a { color: red }\n```\n", js: "" },
    pluginId: null,
  });
  assert.match(prompt, /^Make a Boost for example\.com\./);
  assert.match(prompt, /already has this Boost/);
  assert.match(prompt, /````css\na \{ color: red \}\n```\n\n````/);
  assert.doesNotMatch(prompt, /boost\.js:/);
});

test("refining sends the whole current bundle and asks for every file back", () => {
  const previous = { name: "Tab Notes", summary: "Notes.", files: [{ path: "plugin.json", content: "{}" }] };
  const prompt = userPrompt({ target: "plugin", description: "make it blue", tab: null, previous, boost: null, pluginId: "tab-notes" });
  assert.match(prompt, /Keep the plugin id tab-notes\./);
  assert.match(prompt, /current version you made/);
  assert.match(prompt, /every file, changed or not:\nmake it blue/);
  const fenced = prompt.slice(prompt.indexOf("```json"));
  assert.deepEqual(parseBundle(fenced), previous);
});

test("command-line tools without a system prompt flag get both parts", () => {
  assert.equal(combinedPrompt("S", "U"), "S\n\n---\n\nU");
});
