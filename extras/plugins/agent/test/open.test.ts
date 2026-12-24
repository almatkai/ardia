import { test } from "node:test";
import assert from "node:assert/strict";

import { Cancel, Cancelled } from "../src/session.ts";
import { parseLine, allowReply, denyReply, userMessage } from "../src/agent/stream.ts";
import type { AgentEvent } from "../src/agent/stream.ts";
import { launchArgs } from "../src/agent/launch.ts";
import { nodeProcesses, until } from "./fakes.ts";
import { scenario } from "./agent-fixtures.ts";

const SESSION = "6f1c1f3e-2b7a-4c1e-9a55-0d6a8f0b7c11";

async function start(steps: unknown[], answer: (event: Extract<AgentEvent, { kind: "ask" }>) => string) {
  const mock = scenario({ steps });
  const { processes } = nodeProcesses();
  const events: AgentEvent[] = [];
  const cancel = new Cancel();
  let session: Awaited<ReturnType<typeof processes.open>> | null = null;
  session = await processes.open(
    {
      command: mock.command[0]!,
      args: [...mock.command.slice(1), ...launchArgs({ session: SESSION, resume: false, model: "", dataDir: "/data", system: "S", ardia: ["ardia"] })],
      stdin: null,
    },
    cancel,
    (line) => {
      for (const event of parseLine(line)) {
        events.push(event);
        if (event.kind === "ask") void session?.write(answer(event));
        if (event.kind === "result") session?.closeStdin();
      }
    },
  );
  return { mock, session, events, cancel };
}

test("open delivers lines split across chunks and keeps stdin open", async () => {
  const run = await start([{ call: { command: "read", args: [] }, result: "Home / X\n".repeat(2000) }, { say: "Done" }], (ask) => allowReply(ask.requestId, ask.input));
  await run.session.write(userMessage("what's here?"));
  const result = await run.session.done;
  assert.equal(result.code, 0);
  const kinds = run.events.map((event) => event.kind).filter((kind) => kind !== "noise");
  assert.deepEqual(kinds, ["init", "tool", "ask", "toolResult", "text", "result"]);
  const tool = run.events.find((event) => event.kind === "toolResult");
  assert.ok(tool && tool.kind === "toolResult" && tool.text.length === "Home / X\n".repeat(2000).length && !tool.isError);
  assert.deepEqual(run.mock.log(), [`user ${JSON.stringify("what's here?")}`, "allow"]);
});

test("a denied call reaches the model as an error", async () => {
  const run = await start([{ call: { command: "click", args: ["@e1"] }, result: "clicked" }, { say: "OK" }], (ask) => denyReply(ask.requestId, "The owner declined."));
  await run.session.write(userMessage("click it"));
  await run.session.done;
  const tool = run.events.find((event) => event.kind === "toolResult");
  assert.ok(tool && tool.kind === "toolResult" && tool.isError && tool.text.includes("The owner declined."));
  assert.deepEqual(run.mock.log(), [`user ${JSON.stringify("click it")}`, "deny The owner declined."]);
});

test("cancel kills a hung agent", async () => {
  const run = await start([{ hang: true }], (ask) => allowReply(ask.requestId, ask.input));
  await run.session.write(userMessage("wait"));
  await until(() => run.events.some((event) => event.kind === "init"));
  const began = Date.now();
  run.cancel.cancel();
  await assert.rejects(run.session.done, Cancelled);
  assert.ok(Date.now() - began < 2000);
});
