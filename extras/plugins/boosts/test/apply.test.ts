import { test } from "node:test";
import assert from "node:assert/strict";

import { Applier } from "../src/apply.ts";
import type { ScriptsApi } from "../src/apply.ts";
import { compileCss, emptyBoost, matchesFor, scriptIdFor, styleIdFor } from "../src/boost.ts";

function setup() {
  const calls: unknown[][] = [];
  const styles = new Set<string>();
  const scripts = new Set<string>();
  const api: ScriptsApi = {
    registerStyle(spec) { calls.push(["registerStyle", spec]); styles.add(spec.id); },
    updateStyle(id, css) { calls.push(["updateStyle", id, css]); },
    unregisterStyle(id) { calls.push(["unregisterStyle", id]); return styles.delete(id); },
    registerScript(spec) { calls.push(["registerScript", spec]); scripts.add(spec.id); },
    unregisterScript(id) { calls.push(["unregisterScript", id]); return scripts.delete(id); },
    list() { return { scripts: [...scripts].map((id) => ({ id })), styles: [...styles].map((id) => ({ id })) }; },
  };
  return { calls, styles, scripts, api, applier: new Applier(api) };
}

function populated(site = "example.com") {
  return { ...emptyBoost(site, 0), css: "h1{color:red}", js: "document.title = 'Boost'", jsEnabled: true };
}

test("turning on a site registers compiled CSS and opted-in JS with site matches", () => {
  const { applier, calls } = setup();
  const boost = populated();
  boost.zaps = ["#ad"];
  assert.deepEqual(applier.sync([boost], true), { applied: [boost.site], removed: [], errors: [] });
  assert.deepEqual(calls, [
    ["registerStyle", { id: styleIdFor(boost.site), matches: matchesFor(boost.site), css: compileCss(boost) }],
    ["registerScript", { id: scriptIdFor(boost.site), matches: matchesFor(boost.site), code: boost.js, runAt: "document_idle", world: "ISOLATED" }],
  ]);
});

test("CSS edits update existing styles and unchanged scripts are not registered again", () => {
  const { applier, calls } = setup();
  const boost = populated();
  applier.applyOne(boost, true);
  calls.length = 0;
  applier.applyOne({ ...boost, css: "h1{color:blue}" }, true);
  assert.deepEqual(calls, [["updateStyle", styleIdFor(boost.site), "h1{color:blue}\n"]]);
});

test("script code or world changes unregister before registering again", () => {
  const { applier, calls } = setup();
  let boost = populated();
  applier.applyOne(boost, true);
  for (const patch of [{ js: "document.title = 'Edited'" }, { jsWorld: "MAIN" as const }]) {
    boost = { ...boost, ...patch };
    calls.length = 0;
    applier.applyOne(boost, true);
    assert.deepEqual(calls.filter((call) => String(call[0]).includes("Script")), [
      ["unregisterScript", scriptIdFor(boost.site)],
      ["registerScript", { id: scriptIdFor(boost.site), matches: matchesFor(boost.site), code: boost.js, runAt: "document_idle", world: boost.jsWorld }],
    ]);
  }
});

test("turning off a site unregisters both ids", () => {
  const { applier, calls, styles, scripts } = setup();
  const boost = populated();
  applier.applyOne(boost, true);
  calls.length = 0;
  assert.deepEqual(applier.applyOne({ ...boost, enabled: false }, true), { applied: [], removed: [boost.site], errors: [] });
  assert.deepEqual(calls, [["unregisterStyle", styleIdFor(boost.site)], ["unregisterScript", scriptIdFor(boost.site)]]);
  assert.equal(styles.size + scripts.size, 0);
});

test("global off removes every boost id including orphans but never other ids", () => {
  const { applier, styles, scripts, calls } = setup();
  const boost = populated();
  applier.sync([boost], true);
  styles.add("boost-s-old");
  scripts.add("boost-j-old");
  styles.add("other-style");
  scripts.add("other-script");
  calls.length = 0;
  assert.equal(applier.sync([boost], false).errors.length, 0);
  assert.deepEqual([...styles], ["other-style"]);
  assert.deepEqual([...scripts], ["other-script"]);
  assert.ok(calls.every((call) => String(call[1]).startsWith("boost-")));
});

test("sync removes orphan boost registrations without touching other code", () => {
  const { applier, styles, scripts } = setup();
  styles.add("boost-s-old");
  scripts.add("boost-j-old");
  styles.add("other-style");
  scripts.add("other-script");
  const boost = populated();
  const report = applier.sync([boost], true);
  assert.deepEqual(report.errors, []);
  assert.deepEqual([...styles], ["other-style", styleIdFor(boost.site)]);
  assert.deepEqual([...scripts], ["other-script", scriptIdFor(boost.site)]);
});

test("one rejected site reports the host error and does not block the next site", () => {
  const { applier, api, styles, scripts } = setup();
  const bad = populated("bad.example");
  const good = populated("good.example");
  const registerStyle = api.registerStyle;
  api.registerStyle = (spec) => {
    if (spec.id === styleIdFor(bad.site)) throw new Error("css exceeds host limit");
    registerStyle(spec);
  };
  const report = applier.sync([bad, good], true);
  assert.deepEqual(report.errors, [{ site: bad.site, message: "css exceeds host limit" }]);
  assert.ok(report.applied.includes(good.site));
  assert.ok(styles.has(styleIdFor(good.site)));
  assert.ok(scripts.has(scriptIdFor(good.site)));
  assert.equal(bad.css, "h1{color:red}");
});

test("JS stays unregistered until opted in and is removed when opted out", () => {
  const { applier, calls, scripts } = setup();
  const boost = populated();
  applier.applyOne({ ...boost, jsEnabled: false }, true);
  assert.ok(!calls.some((call) => call[0] === "registerScript"));
  applier.applyOne(boost, true);
  applier.applyOne({ ...boost, jsEnabled: false }, true);
  assert.equal(scripts.size, 0);
});

test("empty CSS and JS remove their existing registrations", () => {
  const { applier, styles, scripts } = setup();
  const boost = populated();
  applier.applyOne(boost, true);
  applier.applyOne({ ...boost, css: "", js: "" }, true);
  assert.equal(styles.size + scripts.size, 0);
});

test("preexisting ids use style update and explicit script replacement", () => {
  const { applier, styles, scripts, calls } = setup();
  const boost = populated();
  styles.add(styleIdFor(boost.site));
  scripts.add(scriptIdFor(boost.site));
  applier.applyOne(boost, true);
  assert.deepEqual(calls.map((call) => call[0]), ["updateStyle", "unregisterScript", "registerScript"]);
});

test("failed script replacement is reported and can be retried", () => {
  const { applier, api, scripts } = setup();
  const boost = populated();
  applier.applyOne(boost, true);
  const registerScript = api.registerScript;
  api.registerScript = () => { throw new Error("script too large"); };
  const edited = { ...boost, js: "document.title = 'Edited'" };
  assert.deepEqual(applier.applyOne(edited, true).errors, [{ site: boost.site, message: "script too large" }]);
  assert.equal(scripts.size, 0);
  api.registerScript = registerScript;
  assert.deepEqual(applier.applyOne(edited, true).errors, []);
  assert.ok(scripts.has(scriptIdFor(boost.site)));
});

test("a removal failure does not block the other id or other boosts", () => {
  const { applier, api, scripts } = setup();
  const a = populated();
  const b = populated("other.example");
  applier.sync([a, b], true);
  const unregisterStyle = api.unregisterStyle;
  api.unregisterStyle = (id) => {
    if (id === styleIdFor(a.site)) throw "cannot remove style";
    return unregisterStyle(id);
  };
  const result = applier.sync([a, b], false);
  assert.deepEqual(result.errors, [{ site: a.site, message: "cannot remove style" }]);
  assert.equal(scripts.size, 0);
  assert.ok(result.removed.includes(b.site));
});

test("applyOne preserves other sites and sync recovers externally removed registrations", () => {
  const { applier, styles, scripts } = setup();
  const a = populated();
  const b = populated("other.example");
  applier.sync([a, b], true);
  applier.applyOne({ ...a, enabled: false }, true);
  assert.ok(styles.has(styleIdFor(b.site)));
  assert.ok(scripts.has(scriptIdFor(b.site)));
  scripts.clear();
  styles.clear();
  applier.sync([b], true);
  assert.ok(styles.has(styleIdFor(b.site)));
  assert.ok(scripts.has(scriptIdFor(b.site)));
});
