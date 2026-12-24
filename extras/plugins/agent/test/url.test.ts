import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { siteOf } from "../src/targets.ts";
import { baseUrlProblem } from "../src/providers.ts";
import { RefBook, siteOfUrl } from "../src/agent/refs.ts";
import { parseUrl } from "../src/url.ts";

function withoutUrlGlobal(run: () => void) {
  const saved = globalThis.URL;
  Reflect.deleteProperty(globalThis, "URL");
  try {
    run();
  } finally {
    globalThis.URL = saved;
  }
}

test("pages are read without the URL global the plugin runtime lacks", () => {
  withoutUrlGlobal(() => {
    assert.equal(siteOf("http://127.0.0.1:18765/feed.html"), "127.0.0.1:18765");
    assert.equal(siteOf("https://www.Example.com/x"), "example.com");
    assert.equal(siteOf("https://bücher.de/"), "xn--bcher-kva.de");
    assert.equal(siteOfUrl("https://x.com/home"), "x.com");
    assert.equal(baseUrlProblem("http://localhost:11434/v1", true), null);
    const refs = new RefBook();
    refs.learnFrom("open", ["https://x.com/home"], "✓ Home\n  https://x.com/home\n- button \"Post\" [ref=e1]");
    assert.equal(refs.site(), "x.com");
    assert.equal(refs.page(), "x.com/home");
  });
});

test("parseUrl splits a URL the way the URL global does", () => {
  for (const raw of [
    "http://127.0.0.1:18765/feed.html",
    "https://www.Example.com/x?y=1#z",
    "https://example.com:443/",
    "http://example.com:80",
    "https://example.com:8443/a/b/",
    "http://user:pw@example.com/",
    "HTTPS://MAIL.Google.com./inbox",
    "http://[::1]:3000/v1",
    "http://localhost:11434/v1",
    "file:///Users/me/a.html",
    "https://bücher.de/",
    "https://Bücher.de/",
    "https://münchen.example.com/x",
    "https://пример.рф/",
    "https://例え.テスト/",
  ]) {
    const want = new URL(raw);
    const got = parseUrl(raw);
    assert.ok(got, raw);
    assert.deepEqual(
      { protocol: got.protocol, username: got.username, password: got.password, hostname: got.hostname, port: got.port, host: got.host, pathname: got.pathname },
      { protocol: want.protocol, username: want.username, password: want.password, hostname: want.hostname, port: want.port, host: want.host, pathname: want.pathname },
      raw,
    );
  }
});

test("parseUrl refuses what isn't a URL", () => {
  for (const raw of ["", "example.com", "http://", "http://exa mple.com/", "http://example.com:99999/", "http://example.com:12a/", "://x"]) {
    assert.equal(parseUrl(raw), null, raw);
  }
});

test("no plugin source reaches for the URL global", () => {
  const root = join(import.meta.dirname, "..", "src");
  const files = readdirSync(root, { recursive: true, encoding: "utf8" }).filter((path) => /\.tsx?$/.test(path));
  const users = files.filter((path) => /\bnew URL\(|\bURL\.(?!\w*Problem)/.test(readFileSync(join(root, path), "utf8")));
  assert.deepEqual(users, []);
});
