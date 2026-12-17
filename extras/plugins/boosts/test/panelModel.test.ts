import assert from "node:assert/strict";
import test from "node:test";
import { emptyBoost } from "../src/boost.ts";
import { boostRows, initialPanel, reducePanel } from "../src/panelModel.ts";

test("opening a new site creates a clean draft with JavaScript off", () => {
  const state = reducePanel(initialPanel, { kind: "open", site: "example.com", existing: null, now: 42 });
  assert.deepEqual(state.draft, emptyBoost("example.com", 42));
  assert.equal(state.dirty, false);
  assert.equal(state.error, null);
});

test("All Boosts filters by site case-insensitively and sorts recent edits first without mutating input", () => {
  const boosts = [emptyBoost("old.example", 1), emptyBoost("other.test", 9), emptyBoost("new.example", 5)];
  const rows = boostRows(boosts, " EXAMPLE ");
  assert.deepEqual(rows.items.map((boost) => boost.site), ["new.example", "old.example"]);
  assert.equal(rows.total, 2);
  assert.deepEqual(boosts.map((boost) => boost.updatedAt), [1, 9, 5]);
  assert.deepEqual(boostRows([], ""), { items: [], total: 0 });
  assert.deepEqual(boostRows(boosts, "absent"), { items: [], total: 0 });
});

test("the 200 row cap is applied after search and sorting", () => {
  const boosts = Array.from({ length: 250 }, (_, i) => emptyBoost(`site${i}.example`, i));
  const rows = boostRows(boosts, "");
  assert.equal(rows.total, 250);
  assert.equal(rows.items.length, 200);
  assert.equal(rows.items[0].site, "site249.example");
  assert.equal(rows.items.at(-1)?.site, "site50.example");
  assert.equal(boostRows(boosts, "site0.").items[0].site, "site0.example");
});

test("switching views preserves unsaved drafts and selecting a row opens that site without following tab updates", () => {
  const opened = reducePanel(initialPanel, { kind: "open", site: "active.example", existing: null, now: 1 });
  const dirty = reducePanel(opened, { kind: "edit", patch: { css: "unsaved" } });
  const all = reducePanel(dirty, { kind: "view", view: "all" });
  assert.equal(all.view, "all");
  assert.equal(all.draft, dirty.draft);
  assert.equal(all.dirty, true);
  assert.equal(reducePanel(all, { kind: "view", view: "editor" }).draft, dirty.draft);
  const boost = emptyBoost("selected.example", 2);
  const selected = reducePanel(all, { kind: "select", boost });
  assert.equal(selected.view, "editor");
  assert.equal(selected.draft, boost);
  assert.equal(selected.followActive, false);
  assert.equal(selected.dirty, false);
  assert.equal(reducePanel(selected, { kind: "open", site: "active.example", existing: null, now: 3 }).followActive, true);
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
