import { test } from "node:test";
import assert from "node:assert/strict";

import { Conversations, CONVERSATIONS_KEY, MAX_CONVERSATIONS } from "../src/agent/conversations.ts";
import type { Summary } from "../src/agent/conversations.ts";
import { Agent } from "../src/agent/agent.ts";
import type { Turn } from "../src/agent/agent.ts";
import { memoryFiles, memoryKv } from "./fakes.ts";
import { agentWorld } from "./agent-world.ts";

const turn = (role: "you" | "agent", text: string, detail = ""): Turn => ({
  role,
  text,
  steps: detail ? [{ id: "t1", label: "Read x.com", detail, state: "done" }] : [],
  resultId: null,
  note: null,
});

test("conversations are kept newest first with their turns in their own file", async () => {
  const kv = memoryKv();
  const files = memoryFiles();
  let now = 1000;
  const store = new Conversations(kv, files, () => now);
  const summary: Summary = { id: "a", session: "a", title: "x".repeat(80), updatedAt: 0, started: true };
  await store.save(summary, [turn("you", "hi"), turn("agent", "hello", "d".repeat(5000))]);
  now = 2000;
  await store.save({ id: "b", session: "b", title: "second", updatedAt: 0, started: false }, [turn("you", "two")]);
  const list = await store.list();
  assert.deepEqual(list.map((each) => each.id), ["b", "a"]);
  assert.equal(list[1]!.title.length, 60);
  assert.equal(list[1]!.updatedAt, 1000);
  const opened = await store.open("a");
  assert.ok(opened);
  assert.equal(opened.turns.length, 2);
  assert.equal(opened.turns[1]!.steps[0]!.detail.length, 2001);
  assert.equal(opened.summary.started, true);
  assert.equal(await store.open("zzz"), null);
});

test("the 51st conversation drops the oldest and its file", async () => {
  const kv = memoryKv();
  const files = memoryFiles();
  let now = 0;
  const store = new Conversations(kv, files, () => now);
  for (let index = 0; index <= MAX_CONVERSATIONS; index++) {
    now = index + 1;
    await store.save({ id: `c${index}`, session: `c${index}`, title: `chat ${index}`, updatedAt: 0, started: true }, [turn("you", `${index}`)]);
  }
  const list = await store.list();
  assert.equal(list.length, MAX_CONVERSATIONS);
  assert.ok(!list.some((each) => each.id === "c0"));
  assert.equal(files.data.has("chat-c0.json"), false);
  assert.equal(files.data.has(`chat-c${MAX_CONVERSATIONS}.json`), true);
});

test("forget removes the summary and the file", async () => {
  const kv = memoryKv();
  const files = memoryFiles();
  const store = new Conversations(kv, files, () => 5);
  await store.save({ id: "a", session: "a", title: "t", updatedAt: 0, started: true }, [turn("you", "hi")]);
  await store.remove("a");
  assert.deepEqual(await store.list(), []);
  assert.equal(files.data.has("chat-a.json"), false);
  await kv.set(CONVERSATIONS_KEY, [{ id: "../x", title: 1 }, null, { id: "ok", session: "ok", title: "fine", updatedAt: 3, started: true }]);
  assert.deepEqual((await store.list()).map((each) => each.id), ["ok"]);
});

test("a conversation is saved after each turn and reopens with the same transcript", async () => {
  const world = await agentWorld({ steps: [{ call: { command: "read", args: [] }, result: "page" }, { say: "It's a feed." }] });
  await world.agent.send("what's here?");
  const list = world.agent.view.conversations;
  assert.equal(list.length, 1);
  assert.equal(list[0]!.title, "what's here?");
  assert.equal(world.agent.view.conversation, list[0]!.id);
  world.agent.newConversation();
  assert.deepEqual(world.agent.view.turns, []);
  await world.agent.reopen(list[0]!.id);
  assert.equal(world.agent.view.turns.length, 2);
  assert.equal(world.agent.view.turns[1]!.text, "It's a feed.");
  assert.equal(world.agent.view.turns[1]!.steps[0]!.label, "Read x.com/home");
});

test("a reopened conversation resumes its session", async () => {
  const world = await agentWorld({ steps: [{ say: "Hi." }] });
  await world.agent.send("first");
  const id = world.agent.view.conversation!;
  const later = new Agent(world.host, world.maker);
  await later.start();
  assert.deepEqual(later.view.conversations.map((each) => each.id), [id]);
  await later.reopen(id);
  await later.send("again");
  const runs = world.mock.runs();
  assert.equal(runs.at(-1)![runs.at(-1)!.indexOf("--resume") + 1], id);
  assert.equal(later.view.turns.length, 4);
});

test("forget removes a conversation and clears it when it's open", async () => {
  const world = await agentWorld({ steps: [{ say: "Hi." }] });
  await world.agent.send("first");
  const id = world.agent.view.conversation!;
  await world.agent.forget(id);
  assert.deepEqual(world.agent.view.conversations, []);
  assert.equal(world.agent.view.conversation, null);
  assert.deepEqual(world.agent.view.turns, []);
});

test("a resume that fails because the session is gone starts a new session and says so", async () => {
  const world = await agentWorld({ runs: [{ steps: [{ say: "one" }] }, { resumeFails: "No conversation found with session ID: gone" }, { steps: [{ say: "fresh" }] }] });
  await world.agent.send("first");
  const id = world.agent.view.conversation!;
  await world.agent.send("second");
  const runs = world.mock.runs();
  assert.equal(runs.length, 3);
  assert.ok(runs[1]!.includes("--resume"));
  const fresh = runs[2]![runs[2]!.indexOf("--session-id") + 1];
  assert.ok(fresh && fresh !== id);
  const last = world.agent.view.turns.at(-1)!;
  assert.equal(last.text, "fresh");
  assert.equal(last.note, "The earlier chat couldn't be resumed, so this is a fresh session.");
  assert.equal(world.agent.view.problem, null);
  assert.equal(world.agent.view.conversation, id);
  assert.equal(world.agent.view.conversations[0]!.session, fresh);
});
