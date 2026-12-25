import { test } from "node:test";
import assert from "node:assert/strict";

import { compileCss, emptyBoost, isActive, lookCss, matchesFor, scriptIdFor, siteOf, styleIdFor, zapCss } from "../src/boost.ts";

test("site names normalize web hosts and retain local ports", () => {
  assert.equal(siteOf("https://www.Mail.Google.com/x"), "mail.google.com");
  assert.equal(siteOf("http://localhost:3000/"), "localhost:3000");
  assert.equal(siteOf("http://localhost/"), "localhost");
  assert.equal(siteOf("http://localhost:80/"), "localhost:80");
  assert.equal(siteOf("https://127.0.0.1:443/"), "127.0.0.1:443");
  assert.equal(siteOf("https://example.com:8443/x"), "example.com");
  assert.equal(siteOf("http://127.0.0.1:3000/"), "127.0.0.1:3000");
  assert.equal(siteOf("http://[::1]:3000/"), "[::1]:3000");
  for (const url of ["ardia://settings", "not a url", "http://127.0.0.1/", "https://[::1]/", "file:///tmp/test"]) {
    assert.equal(siteOf(url), null);
  }
});

test("site match patterns cover both web schemes and omit local ports", () => {
  const HostUrl = globalThis.URL;
  Reflect.deleteProperty(globalThis, "URL");
  try {
    assert.equal(siteOf("https://user:pw@www.example.com:8443/a?b#c"), "example.com");
    assert.equal(siteOf("http://localhost:99999/"), null);
    assert.deepEqual(matchesFor("localhost:3000"), ["http://localhost/*"]);
  } finally {
    globalThis.URL = HostUrl;
  }
  assert.deepEqual(matchesFor("github.com"), ["https://github.com/*", "https://*.github.com/*", "http://github.com/*", "http://*.github.com/*"]);
  assert.deepEqual(matchesFor("localhost:3000"), ["http://localhost/*"]);
  assert.deepEqual(matchesFor("127.0.0.1:3000"), ["http://127.0.0.1/*"]);
  assert.deepEqual(matchesFor("[::1]:3000"), ["http://[::1]/*"]);
});

test("boost ids are bounded and distinguish sites with the same readable slug", () => {
  const site = "a".repeat(200);
  for (const idFor of [styleIdFor, scriptIdFor]) {
    assert.ok(idFor(site).length <= 64);
    assert.match(idFor(site), /^[A-Za-z0-9_-]+$/);
    assert.notEqual(idFor(site), idFor(`${site.slice(0, -1)}b`));
    assert.notEqual(idFor("a.b"), idFor("a-b"));
    assert.equal(idFor(site), idFor(site));
  }
  assert.match(styleIdFor("github.com"), /^boost-s-/);
  assert.match(scriptIdFor("github.com"), /^boost-j-/);
});

test("new boosts have safe independent defaults", () => {
  assert.deepEqual(emptyBoost("example.com", 123), {
    site: "example.com", enabled: true, css: "", js: "", jsEnabled: false,
    jsWorld: "ISOLATED", zaps: [],
    look: { font: null, accent: null, background: null, text: null, invert: false }, updatedAt: 123,
  });
  const boost = emptyBoost("example.com", 123);
  boost.zaps.push("#ad");
  boost.look.font = "Inter";
  assert.deepEqual(emptyBoost("example.com", 123).zaps, []);
  assert.equal(emptyBoost("example.com", 123).look.font, null);
});

test("zap selectors compile into one hide rule", () => {
  assert.equal(zapCss(["#ad", ".promo > div"]), "#ad { display: none !important; }\n.promo > div { display: none !important; }\n");
  assert.equal(zapCss([]), "");
});

test("look rules apply font and colors only when configured", () => {
  const look = { font: "Inter", accent: null, background: "#101010", text: null, invert: false };
  assert.match(lookCss(look), /font-family: "Inter"/);
  assert.match(lookCss(look), /background-color: #101010 !important/);
  assert.equal(lookCss(emptyBoost("example.com", 0).look), "");
  assert.match(lookCss({ ...look, accent: "#abcdef", text: "#ffffff" }), /accent-color: #abcdef !important/);
  assert.match(lookCss({ ...look, text: "#ffffff" }), /color: #ffffff !important/);
  assert.match(lookCss({ ...look, font: 'A"B' }), /font-family: "A\\"B"/);
});

test("inversion restores the colors of media", () => {
  const css = lookCss({ ...emptyBoost("example.com", 0).look, invert: true });
  assert.match(css, /html \{ filter: invert\(1\) hue-rotate\(180deg\) !important; \}/);
  assert.match(css, /img, video, picture, canvas \{ filter: invert\(1\) hue-rotate\(180deg\) !important; \}/);
});

test("compiled CSS orders user styles before look and zap overrides", () => {
  const boost = { ...emptyBoost("example.com", 0), css: "h1 { color: red; }", zaps: ["#ad"] };
  boost.look.font = "Inter";
  const css = compileCss(boost);
  assert.ok(css.startsWith(boost.css));
  assert.ok(css.indexOf("font-family") > css.indexOf(boost.css));
  assert.ok(css.indexOf("#ad") > css.indexOf("font-family"));
  assert.equal(compileCss(emptyBoost("example.com", 0)), "");
});

test("both the site and global switch must be on", () => {
  const boost = emptyBoost("example.com", 0);
  assert.equal(isActive({ ...boost, enabled: true }, false), false);
  assert.equal(isActive({ ...boost, enabled: false }, true), false);
  assert.equal(isActive(boost, true), true);
});
