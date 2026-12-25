import { test } from "node:test";
import assert from "node:assert/strict";

import { followStamp } from "../src/follow.ts";
import type { AgentView, Turn } from "../src/agent/agent.ts";

const you = (text: string): Turn => ({ role: "you", text, steps: [], resultId: null, note: null });
const reply = (text: string, steps = 0): Turn => ({
  role: "agent",
  text,
  steps: Array.from({ length: steps }, (_, n) => ({ id: `s${n}`, label: "Read the page", detail: "", state: "done" as const })),
  resultId: null,
  note: null,
});
const view = (turns: Turn[], extra: Partial<AgentView> = {}): AgentView => ({
  ready: true,
  conversation: "c1",
  conversations: [],
  turns,
  pending: null,
  busy: false,
  problem: null,
  provider: null,
  ...extra,
});

test("the chat follows a new message, step, question, problem and finished answer", () => {
  const asked = followStamp(view([you("hi")]));
  const working = followStamp(view([you("hi"), reply("")], { busy: true }));
  const stepped = followStamp(view([you("hi"), reply("", 1)], { busy: true }));
  const carded = followStamp(view([you("hi"), reply("", 1)], { busy: true, pending: { requestId: "r1", card: {} as never } }));
  const failed = followStamp(view([you("hi"), reply("", 1)], { problem: { text: "x", fix: "" } as never }));
  const done = followStamp(view([you("hi"), reply("Here it is.", 1)]));
  const stamps = [asked, working, stepped, carded, failed, done];
  assert.equal(new Set(stamps).size, stamps.length, String(stamps));
});

test("the chat holds still while an answer streams, so it can be read", () => {
  const start = followStamp(view([you("hi"), reply("Here", 1)], { busy: true }));
  const more = followStamp(view([you("hi"), reply("Here it is, and more words", 1)], { busy: true }));
  assert.equal(more, start);
});

test("the chat follows a newer question after an earlier one", () => {
  const first = followStamp(view([you("hi"), reply("", 1)], { busy: true, pending: { requestId: "r1", card: {} as never } }));
  const second = followStamp(view([you("hi"), reply("", 1)], { busy: true, pending: { requestId: "r2", card: {} as never } }));
  assert.notEqual(second, first);
});
