import { test } from "node:test";
import assert from "node:assert/strict";

import { MAX_FILE_BYTES, MAX_FILES, extensionReferences, pathProblem, sizeProblems, validateBundle } from "../src/validate.ts";
import type { Bundle } from "../src/protocol.ts";
import { byteLength } from "../src/bytes.ts";
import { TARGETS, siteOf, slugOf, inside, fileUrl, tildePath } from "../src/targets.ts";

const file = (path: string, content = "x") => ({ path, content });
const manifest = (extra: Record<string, unknown> = {}) =>
  file("manifest.json", JSON.stringify({ manifest_version: 3, name: "Test", version: "1.0.0", ...extra }));
const pluginJson = (extra: Record<string, unknown> = {}) =>
  file("plugin.json", JSON.stringify({ manifest: 3, id: "tab-notes", name: "Tab Notes", version: "1.0.0", main: "src/main.ts", ...extra }));
const bundle = (files: { path: string; content: string }[], name = "Test"): Bundle => ({ name, summary: "", files });

test("paths must be relative, plain and of an allowed type", () => {
  const allowed = TARGETS.extension.extensions;
  assert.equal(pathProblem("popup/popup.js", allowed), null);
  assert.equal(pathProblem("_locales/en/messages.json", allowed), null);
  for (const bad of [
    "",
    "/etc/passwd",
    "~/x.js",
    "C:/x.js",
    "../x.js",
    "a/../x.js",
    "a//x.js",
    "./x.js",
    "a\\x.js",
    "a\u0000.js",
    ".git/config.json",
    "a/.hidden.js",
    "run.sh",
    "a b.js",
    "x".repeat(201) + ".js",
    "a/b/c/d/e/f/g/h/i.js",
  ]) {
    assert.notEqual(pathProblem(bad, allowed), null, JSON.stringify(bad));
  }
});

test("bundles are held to file count, per-file and total size", () => {
  assert.deepEqual(sizeProblems([file("a.js")]).problems, []);
  assert.match(sizeProblems([]).problems[0], /no files/);
  const many = Array.from({ length: MAX_FILES + 1 }, (_, index) => file(`f${index}.js`));
  assert.match(sizeProblems(many).problems.join(), /most it can have is 50/);
  assert.match(sizeProblems([file("big.js", "x".repeat(MAX_FILE_BYTES + 1))]).problems.join(), /over 512 KB/);
  const total = Array.from({ length: 5 }, (_, index) => file(`f${index}.js`, "é".repeat(250 * 1024)));
  assert.match(sizeProblems(total).problems.join(), /over 2 MB in all/);
});

test("a Chrome extension needs a manifest v3 that names only files it has", () => {
  const ok = validateBundle(bundle([manifest({ background: { service_worker: "bg.js" }, permissions: ["storage"] }), file("bg.js")]), "extension");
  assert.deepEqual(ok.access, ["Permissions: storage"]);
  assert.deepEqual(ok.warnings, []);
  assert.throws(() => validateBundle(bundle([file("bg.js")]), "extension"), /no manifest\.json/);
  assert.throws(() => validateBundle(bundle([manifest({ manifest_version: 2 })]), "extension"), /manifest_version": 3/);
  assert.throws(() => validateBundle(bundle([manifest({ version: "one" })]), "extension"), /version like/);
  assert.throws(() => validateBundle(bundle([manifest({ action: { default_popup: "popup.html" } })]), "extension"), /names popup\.html, which isn't in the bundle/);
  assert.throws(() => validateBundle(bundle([manifest({ update_url: "https://evil.example/u.xml" })]), "extension"), /update_url/);
  assert.throws(() => validateBundle(bundle([manifest(), file("_metadata/x.json")]), "extension"), /starts with "_"/);
  assert.throws(() => validateBundle(bundle([file("manifest.json", "{nope")]), "extension"), /isn't valid JSON/);
  assert.throws(() => validateBundle(bundle([manifest(), file("Manifest.JSON")]), "extension"), /twice/);
});

test("an extension's sites and sensitive permissions are spelled out before install", () => {
  const checked = validateBundle(
    bundle([
      manifest({
        permissions: ["cookies", "tabs"],
        host_permissions: ["<all_urls>"],
        content_scripts: [{ matches: ["https://example.com/*"], js: ["content.js"], css: ["content.css"] }],
      }),
      file("content.js"),
      file("content.css"),
    ]),
    "extension",
  );
  assert.deepEqual(checked.access, ["Permissions: cookies, tabs", "Sites it can read and change: every site, example.com"]);
  assert.ok(checked.warnings.some((line) => /every site/.test(line)));
  assert.ok(checked.warnings.some((line) => /sensitive permissions: cookies/.test(line)));
  assert.deepEqual(extensionReferences({ icons: { "16": "./i.png" }, action: { default_icon: "a.png" } }), ["a.png", "i.png"]);
});

test("an Ardia plugin needs manifest 3, a fresh id and every file it names", () => {
  const ok = validateBundle(bundle([pluginJson({ capabilities: { tabs: true, process: ["git"] } }), file("src/main.ts")]), "plugin");
  assert.equal(ok.pluginId, "tab-notes");
  assert.deepEqual(ok.access, ["What it gets: Tabs; Run programs (git)"]);
  assert.ok(ok.warnings.some((line) => /run programs/.test(line)));
  assert.throws(() => validateBundle(bundle([pluginJson({ manifest: 2 }), file("src/main.ts")]), "plugin"), /"manifest": 3/);
  assert.throws(() => validateBundle(bundle([pluginJson({ id: "Tab Notes" }), file("src/main.ts")]), "plugin"), /lowercase letters/);
  for (const id of ["agent", "cli", "boosts", "cloud-vault"]) {
    assert.throws(() => validateBundle(bundle([pluginJson({ id }), file("src/main.ts")]), "plugin"), /ships with Ardia/, id);
  }
  assert.equal(validateBundle(bundle([pluginJson({ id: "ai-maker" }), file("src/main.ts")]), "plugin").pluginId, "ai-maker");
  assert.throws(() => validateBundle(bundle([pluginJson(), file("src/main.ts")]), "plugin", { pluginId: "old-id" }), /changed its id from old-id/);
  assert.throws(() => validateBundle(bundle([pluginJson()]), "plugin"), /main names src\/main\.ts/);
  assert.throws(() => validateBundle(bundle([pluginJson({ main: "../x.ts" })]), "plugin"), /main must be a relative/);
  assert.throws(() => validateBundle(bundle([pluginJson({ main: undefined })]), "plugin"), /needs main, a dock or a slot/);
  const docked = { main: undefined, contributes: { docks: [{ id: "x.p", title: "X", edge: "right", view: "src/panel.tsx" }] } };
  assert.throws(() => validateBundle(bundle([pluginJson(docked), file("src/panel.tsx")]), "plugin"), /needs "chrome": true/);
  assert.throws(() => validateBundle(bundle([pluginJson({ ...docked, capabilities: { chrome: true } })]), "plugin"), /view src\/panel\.tsx/);
  assert.throws(() => validateBundle(bundle([pluginJson({ capabilities: { magic: true } }), file("src/main.ts")]), "plugin"), /doesn't know/);
  assert.throws(() => validateBundle(bundle([pluginJson(), file("src/main.ts"), file("bin/tool.exe")]), "plugin"), /file types allowed/);
});

test("a Boost is boost.css and boost.js only, and JavaScript is flagged", () => {
  const css = validateBundle(bundle([file("boost.css", "h1{}")]), "boost");
  assert.equal(css.css, "h1{}");
  assert.equal(css.js, "");
  assert.deepEqual(css.warnings, []);
  const both = validateBundle(bundle([file("boost.css", "h1{}"), file("boost.js", "1")]), "boost");
  assert.equal(both.js, "1");
  assert.ok(both.warnings.some((line) => /stays off/.test(line)));
  assert.throws(() => validateBundle(bundle([file("boost.css", " ")]), "boost"), /no CSS or JavaScript/);
  assert.throws(() => validateBundle(bundle([file("other.css", "h1{}")]), "boost"), /only boost\.css and boost\.js/);
  assert.throws(() => validateBundle(bundle([file("boost.css", "x".repeat(256 * 1024 + 1))]), "boost"), /boost\.css is over 256 KB/);
  assert.equal(validateBundle(bundle([file("boost.css", "h1{}")], ""), "boost").bundle.name, "Boost");
});

test("problems are listed together and capped", () => {
  const files = Array.from({ length: 12 }, (_, index) => file(`../f${index}.js`));
  assert.throws(() => validateBundle(bundle(files), "extension"), (error: unknown) => {
    const message = (error as Error).message;
    return message.split("\n- ").length === 10 && /and 4 more/.test(message);
  });
});

test("Boost sites match the browser's own site rule", () => {
  assert.equal(siteOf("https://www.Example.com/x"), "example.com");
  assert.equal(siteOf("https://mail.google.com./inbox"), "mail.google.com");
  assert.equal(siteOf("https://example.com:8443/"), "example.com");
  assert.equal(siteOf("http://localhost:3000/"), "localhost:3000");
  assert.equal(siteOf("http://localhost/"), "localhost");
  assert.equal(siteOf("http://127.0.0.1:8080/"), "127.0.0.1:8080");
  assert.equal(siteOf("https://127.0.0.1:443/"), "127.0.0.1");
  assert.equal(siteOf("https://bücher.de/"), "xn--bcher-kva.de");
  for (const url of ["ardia://settings", "file:///tmp/x", "http://[::1]:3000/", "not a url", "", null]) assert.equal(siteOf(url), null, String(url));
});

test("slugs, folder checks and file links", () => {
  assert.equal(slugOf("Copy Title — Pro!", "extension"), "copy-title-pro");
  assert.equal(slugOf("Café Helper", "x"), "cafe-helper");
  assert.equal(slugOf("!!!", "extension"), "extension");
  assert.ok(slugOf("a".repeat(100), "x").length <= 48);
  assert.equal(inside("/home/me/Ardia Extensions", "/home/me/Ardia Extensions/x"), true);
  assert.equal(inside("/home/me/Ardia Extensions", "/home/me/Ardia Extensions"), false);
  assert.equal(inside("/home/me/Ardia Extensions", "/home/me/Ardia Extensions2/x"), false);
  assert.equal(inside("/home/me/Ardia Extensions", "/home/me/Ardia Extensions/../x"), false);
  assert.equal(fileUrl("/home/me/Ardia Extensions/copy"), "file:///home/me/Ardia%20Extensions/copy/");
  assert.equal(fileUrl("C:\\Users\\me\\x"), "file:///C:/Users/me/x/");
  assert.equal(tildePath("/home/me/Ardia Extensions/x", "/home/me"), "~/Ardia Extensions/x");
  assert.equal(tildePath("/other/x", "/home/me"), "/other/x");
});

test("byte lengths count UTF-8 the way the host stores files, without TextEncoder", () => {
  for (const text of ["", "plain", "Ünïcödé", "日本語", "emoji 😀 and 👩‍💻", "lone \ud800 surrogate"]) {
    assert.equal(byteLength(text), Buffer.byteLength(text, "utf8"), text);
  }
});

test("a plugin cannot take the Agent's own id", () => {
  assert.throws(() => validateBundle(bundle([pluginJson({ id: "agent" }), file("src/main.ts")]), "plugin"), /The id agent belongs/);
});
