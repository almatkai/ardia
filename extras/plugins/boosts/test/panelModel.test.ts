import assert from "node:assert/strict";
import test from "node:test";
import { emptyBoost } from "../src/boost.ts";
import { initialPanel, reducePanel } from "../src/panelModel.ts";

test("opening a new site creates a clean draft with JavaScript off", () => {
  const state = reducePanel(initialPanel, { kind: "open", site: "example.com", existing: null, now: 42 });
  assert.deepEqual(state.draft, emptyBoost("example.com", 42));
  assert.equal(state.dirty, false);
  assert.equal(state.error, null);
});

test("opening an existing site uses its saved boost and clears previous errors", () => {
  const boost = { ...emptyBoost("example.com", 1), css: "body { color: red; }" };
  const state = reducePanel({ ...initialPanel, error: "old" }, { kind: "open", site: boost.site, existing: boost, now: 42 });
  assert.deepEqual(state.draft, boost);
  assert.equal(state.error, null);
  assert.equal(state.dirty, false);
});

test("editing marks a draft dirty without changing the saved boost", () => {
  const boost = emptyBoost("example.com", 1);
  const state = reducePanel(initialPanel, { kind: "open", site: boost.site, existing: boost, now: 42 });
  const edited = reducePanel(state, { kind: "edit", patch: { css: "a\nb", jsEnabled: true } });
  assert.equal(edited.dirty, true);
  assert.equal(edited.draft?.css, "a\nb");
  assert.equal(edited.draft?.jsEnabled, true);
  assert.equal(boost.css, "");
});

test("failed saves keep the text, dirty flag and selected tab; saved clears error and dirty", () => {
  const opened = reducePanel(initialPanel, { kind: "open", site: "example.com", existing: null, now: 42 });
  const edited = reducePanel(opened, { kind: "edit", patch: { css: "invalid text" } });
  const selected = reducePanel(edited, { kind: "tab", tab: "js" });
  const failed = reducePanel(selected, { kind: "failed", message: "source too large" });
  assert.equal(failed.draft, edited.draft);
  assert.equal(failed.dirty, true);
  assert.equal(failed.error, "source too large");
  assert.equal(failed.tab, "js");
  const saved = reducePanel(failed, { kind: "saved" });
  assert.equal(saved.draft, edited.draft);
  assert.equal(saved.dirty, false);
  assert.equal(saved.error, null);
});

test("non-web pages clear drafts and edits cannot create a draft", () => {
  const state = reducePanel(initialPanel, { kind: "open", site: null, existing: emptyBoost("example.com", 1), now: 42 });
  assert.equal(state.site, null);
  assert.equal(state.draft, null);
  assert.equal(reducePanel(state, { kind: "edit", patch: { css: "x" } }), state);
});

test("a saved zap refreshes clean panels while merging into dirty drafts without losing edits or pending removals", () => {
  const boost = { ...emptyBoost("example.com", 1), zaps: ["#old", "#ad"] };
  const opened = reducePanel(initialPanel, { kind: "open", site: boost.site, existing: null, now: 42 });
  const action = { kind: "zapped" as const, boost, selector: "#ad" };
  assert.deepEqual(reducePanel(opened, action).draft, boost);
  assert.equal(reducePanel(opened, action).dirty, false);
  const dirty = reducePanel(opened, { kind: "edit", patch: { css: "unsaved", zaps: ["#draft"] } });
  const updated = reducePanel(dirty, action);
  assert.equal(updated.draft?.css, "unsaved");
  assert.deepEqual(updated.draft?.zaps, ["#draft", "#ad"]);
  assert.equal(updated.dirty, true);
  assert.deepEqual(reducePanel(updated, action).draft?.zaps, ["#draft", "#ad"]);
  assert.equal(reducePanel(initialPanel, action), initialPanel);
});

test("changing sites discards the previous site's draft and preserves the selected editor tab", () => {
  const state = reducePanel({ ...initialPanel, tab: "look", dirty: true }, { kind: "open", site: "other.com", existing: null, now: 42 });
  assert.equal(state.draft?.site, "other.com");
  assert.equal(state.tab, "look");
  assert.equal(state.dirty, false);
});
