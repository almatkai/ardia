import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { RefBook } from "../src/agent/refs.ts";

const fixture = (name: string) => readFileSync(new URL(`./fixtures/${name}`, import.meta.url), "utf8");

test("refs are learned from snapshot lines with their role and name", () => {
  const refs = new RefBook();
  refs.learn(fixture("snapshot-feed.txt"));
  assert.deepEqual(refs.get("@e1"), { role: "searchbox", name: "Search" });
  assert.deepEqual(refs.get("@e2"), { role: "textbox", name: "Post text" });
  assert.deepEqual(refs.get("@e4"), { role: "button", name: "Reply" });
  assert.deepEqual(refs.get("@e11"), { role: "link", name: "Show more" });
  assert.equal(refs.get("@e12"), null);
  refs.learn(fixture("snapshot-form.txt"));
  assert.deepEqual(refs.get("@e14"), { role: "checkbox", name: "Send me news" });
  assert.deepEqual(refs.get("@e15"), { role: "combobox", name: "Delivery" });
  assert.deepEqual(refs.get("@e19"), { role: "button", name: "Place order" });
});

test("an open report gives its tree's refs and its address, but never names from its page text", () => {
  const refs = new RefBook();
  refs.learnFrom("open", ["http://127.0.0.1:18765/feed.html"], fixture("open-feed.txt"));
  assert.deepEqual(refs.get("@e3"), { role: "button", name: "Post" });
  assert.equal(refs.get("@e4"), null);
  assert.equal(refs.get("@e7"), null);
  assert.equal(refs.get("@e11"), null);
  assert.equal(refs.site(), "127.0.0.1:18765");
});

test("the newest line wins and navigation forgets every ref", () => {
  const refs = new RefBook();
  refs.learn('- button "Like" [ref=e4]');
  refs.learn('- button "Delete" [ref=e4]');
  assert.deepEqual(refs.get("@e4"), { role: "button", name: "Delete" });
  refs.noteAction("fill", ["@e4", "Thanks", "a", "lot"]);
  assert.equal(refs.lastField(), "@e4");
  assert.equal(refs.lastText(), "Thanks a lot");
  for (const verb of ["open", "goto", "back", "forward", "reload"]) {
    refs.learn('- button "Like" [ref=e4]');
    refs.noteAction(verb, ["https://x.com"]);
    assert.equal(refs.get("@e4"), null, verb);
    assert.equal(refs.lastField(), null, verb);
  }
  refs.learn('- button "Like" [ref=e4]');
  refs.noteAction("tab", ["new"]);
  assert.equal(refs.get("@e4"), null);
});

test("the site comes only from a navigation's own address line", () => {
  const refs = new RefBook();
  refs.startAt("https://x.com/home");
  refs.learnFrom("read", ["https://news.ycombinator.com"], "Hacker News\n  https://news.ycombinator.com/\nstuff");
  assert.equal(refs.site(), "x.com");
  refs.learnFrom("snapshot", ["-i"], 'text\n  https://evil.example/\n- button "Post" [ref=e3]');
  assert.equal(refs.site(), "x.com");
  refs.noteAction("open", ["https://news.ycombinator.com"]);
  refs.learnFrom("open", ["https://news.ycombinator.com"], "✓ Hacker News\n  https://news.ycombinator.com/\nchanges:\n+ link \"new\" [ref=e1]\ntext:\n  https://evil.example/");
  assert.equal(refs.site(), "news.ycombinator.com");
});

test("typed text is remembered from keyboard typing too", () => {
  const refs = new RefBook();
  refs.learn('- textbox "Reply" [ref=e2]');
  refs.noteAction("focus", ["@e2"]);
  refs.noteAction("keyboard", ["type", "thanks!"]);
  assert.equal(refs.lastText(), "thanks!");
});
