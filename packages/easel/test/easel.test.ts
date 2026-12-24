import assert from "node:assert/strict";
import { test } from "node:test";
import { languageFor } from "../src/language.ts";
import { UNTITLED, cleanName, copyName, editedAgo, nextUntitled } from "../src/names.ts";
import { boardSearch, routeOf } from "../src/route.ts";
import { Saver, type Snapshot } from "../src/save.ts";
import { Shelf } from "../src/shelf.ts";

const element = (id: string, version = 1, more = {}) => ({ id, version, versionNonce: version, type: "rectangle", ...more });
const shot = (elements: unknown[], state = {}, files = {}) => ({ elements, state, files }) as unknown as Snapshot;
type Call = { ids: string[]; files: string[]; drawn: boolean };

function saver(loaded: Snapshot, answer: () => Promise<boolean> = async () => true) {
  const calls: Call[] = [];
  const seen = { saved: 0, gone: 0, failed: 0 };
  const made = new Saver(
    "board-one",
    loaded,
    async (scene, files, drawn) => {
      calls.push({ ids: scene.elements.map((one) => one.id), files: files.map((file) => file.id), drawn });
      return answer();
    },
    { onSaved: () => void seen.saved++, onGone: () => void seen.gone++, onFailed: () => void seen.failed++ },
  );
  return { made, calls, seen };
}

test("addresses open the list, a new easel or one easel", () => {
  assert.deepEqual(routeOf("", ""), { kind: "home" });
  assert.deepEqual(routeOf("?new", ""), { kind: "new" });
  assert.deepEqual(routeOf("", "#addLibrary=https%3A%2F%2Fx"), { kind: "new" });
  assert.deepEqual(routeOf(boardSearch("a1b2c3d4-0000"), "#addLibrary=x"), { kind: "board", id: "a1b2c3d4-0000" });
  assert.deepEqual(routeOf("?id=../../x", ""), { kind: "home" });
});

test("names stay unique, short and never empty", () => {
  assert.equal(nextUntitled([]), UNTITLED);
  assert.equal(nextUntitled([UNTITLED, `${UNTITLED} 2`]), `${UNTITLED} 3`);
  assert.equal(copyName("Trip", ["Trip", "Trip copy"]), "Trip copy 2");
  assert.equal(cleanName("  a \n b "), "a b");
  assert.equal(cleanName("  "), UNTITLED);
  assert.equal(cleanName("x".repeat(500)).length, 120);
});

test("edit times read as people say them", () => {
  const now = Date.UTC(2026, 11, 23, 12);
  assert.equal(editedAgo(now, now, "en"), "Just now");
  assert.equal(editedAgo(now - 5 * 60_000, now, "en"), "5 minutes ago");
  assert.equal(editedAgo(now - 86_400_000, now, "en"), "yesterday");
});

test("the language follows the system and falls back to English", () => {
  const known = ["en", "ru-RU", "zh-CN", "zh-TW"];
  assert.equal(languageFor(["ru"], known), "ru-RU");
  assert.equal(languageFor(["zh-TW"], known), "zh-TW");
  assert.equal(languageFor(["xx", "en-GB"], known), "en");
  assert.equal(languageFor([], known), "en");
});

test("a scroll is saved without counting as an edit", async () => {
  const { made, calls, seen } = saver(shot([element("a")]));
  made.note(shot([element("a")], { scrollX: 40 }));
  await made.flush();
  assert.deepEqual(calls, [{ ids: ["a"], files: [], drawn: false }]);
  assert.equal(seen.saved, 0);
  made.note(shot([element("a")], { scrollX: 40 }));
  await made.flush();
  assert.equal(calls.length, 1);
});

test("a picture is written once and only while it is on the easel", async () => {
  const { made, calls } = saver(shot([]));
  const files = { p: { id: "p" }, unused: { id: "unused" } };
  made.note(shot([element("a", 1, { type: "image", fileId: "p" })], {}, files));
  await made.flush();
  made.note(shot([element("a", 2, { type: "image", fileId: "p" })], {}, files));
  await made.flush();
  assert.deepEqual(calls.map((call) => call.files), [["p"], []]);
});

test("an empty scene never replaces a drawn one", async () => {
  const { made, calls } = saver(shot([element("a")]));
  made.note(shot([]));
  await made.flush();
  assert.equal(calls.length, 0);
});

test("a change from another tab isn't written back", async () => {
  const { made, calls } = saver(shot([element("a")]));
  const theirs = shot([element("a", 2)]);
  made.adopted(theirs.elements, []);
  made.note(theirs);
  await made.flush();
  assert.equal(calls.length, 0);
});

test("a failed save is kept and tried again", async () => {
  let works = false;
  const { made, calls, seen } = saver(shot([]), async () => {
    if (!works) throw new Error("full");
    return true;
  });
  made.note(shot([element("a")]));
  await made.flush();
  assert.equal(seen.failed, 1);
  works = true;
  await made.flush();
  assert.equal(calls.length, 2);
  assert.equal(seen.saved, 1);
});

test("a deleted easel is reported instead of coming back", async () => {
  const { made, seen } = saver(shot([]), async () => false);
  made.note(shot([element("a")]));
  await made.flush();
  assert.deepEqual(seen, { saved: 0, gone: 1, failed: 0 });
});

test("the app hears the list once per change and a deletion reaches the other tabs", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let easels = ["b", "a"].map((id, at) => ({ id, name: id.toUpperCase(), createdAt: at, updatedAt: 2, thumbnail: null }));
  const told: unknown[] = [];
  const channel: ConstructorParameters<typeof Shelf>[0] = { postMessage: (note) => void told.push(note), onmessage: null };
  const shelf = new Shelf(channel, {
    list: async () => easels,
    remove: async (id) => void (easels = easels.filter((easel) => easel.id !== id)),
  });
  const heard: string[] = [];
  const settle = async () => {
    t.mock.timers.tick(60);
    await new Promise(setImmediate);
  };
  shelf.watch((list) => heard.push(list));
  await settle();
  const both = JSON.stringify([
    { id: "a", name: "A" },
    { id: "b", name: "B" },
  ]);
  assert.deepEqual(heard, [both]);
  channel.onmessage?.({} as MessageEvent);
  await settle();
  assert.deepEqual(heard, [both]);
  assert.deepEqual(JSON.parse(await shelf.remove("a")), [{ id: "b", name: "B" }]);
  assert.deepEqual(told, [{ kind: "deleted", board: "a" }, { kind: "listed" }]);
  channel.onmessage?.({} as MessageEvent);
  channel.onmessage?.({} as MessageEvent);
  await settle();
  assert.equal(heard.length, 2);
});
