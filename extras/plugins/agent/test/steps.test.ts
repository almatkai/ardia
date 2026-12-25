import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { RefBook } from "../src/agent/refs.ts";
import { stepLabel, contextLine } from "../src/agent/steps.ts";

const refs = new RefBook();
refs.learnFrom("open", ["http://127.0.0.1:18765/feed.html"], readFileSync(new URL("./fixtures/open-feed.txt", import.meta.url), "utf8"));

test("steps read like what the agent did", () => {
  assert.equal(stepLabel("read", ["https://x.com/home"], refs), "Read x.com/home");
  assert.equal(stepLabel("read", [], refs), "Read 127.0.0.1:18765/feed.html");
  assert.equal(stepLabel("open", ["https://www.example.com/"], refs), "Opened example.com");
  assert.equal(stepLabel("goto", ["https://example.com/a?b=1"], refs), "Opened example.com/a");
  assert.equal(stepLabel("click", ["@e3"], refs), "Clicked “Post”");
  assert.equal(stepLabel("click", [".x"], refs), "Clicked .x");
  assert.equal(stepLabel("fill", ["@e1", "cats"], refs), "Typed into “Search”");
  assert.equal(stepLabel("type", ["@e2", "hi"], refs), "Typed into “Post text”");
  assert.equal(stepLabel("press", ["Enter"], refs), "Pressed Enter");
  assert.equal(stepLabel("screenshot", [], refs), "Took a screenshot");
  assert.equal(stepLabel("snapshot", ["-i"], refs), "Looked at 127.0.0.1:18765/feed.html");
  assert.equal(stepLabel("here", [], refs), "Looked at your tab");
  assert.equal(stepLabel("tab list", [], refs), "Listed tabs");
  assert.equal(stepLabel("scroll", ["down"], refs), "Scrolled");
  assert.equal(stepLabel("frobnicate", ["x"], refs), "ardia browse frobnicate");
});

test("the context line names the tab or says it's private", () => {
  assert.equal(contextLine({ url: "https://x.com/home", title: "Home / X", private: false }), "On https://x.com/home · Home / X");
  assert.equal(contextLine({ url: "https://x.com/home", title: "", private: false }), "On https://x.com/home");
  assert.equal(contextLine({ url: "https://x.com", title: "X", private: true }), "The active tab is in a private window. You can't see it or act in it.");
  assert.equal(contextLine(null), null);
  assert.equal(contextLine({ url: "ardia://newtab", title: "New Tab", private: false }), null);
});
