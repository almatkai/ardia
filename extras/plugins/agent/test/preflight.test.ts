import { test } from "node:test";
import assert from "node:assert/strict";

import { agentWorld, ARDIA_MOCK } from "./agent-world.ts";

async function problemOf(content: object, options: Parameters<typeof agentWorld>[1] = {}) {
  const world = await agentWorld(content, options);
  await world.agent.send("hello");
  return { problem: world.agent.view.problem, world };
}

test("no Claude Code says how to install it", async () => {
  const { problem, world } = await problemOf({ steps: [] }, { claude: ["/nonexistent/claude-code"] });
  assert.equal(problem?.kind, "no-claude");
  assert.match(problem!.fix, /npm install -g @anthropic-ai\/claude-code/);
  assert.equal(world.mock.runs().length, 0);
});

test("no ardia says to install Command Line", async () => {
  const { problem } = await problemOf({ steps: [] }, { ardia: ["/nonexistent/ardia"] });
  assert.equal(problem?.kind, "no-ardia");
  assert.equal(problem!.fix, "Install Command Line in Settings › Plugins.");
});

test("control turned off says where to turn it on", async () => {
  const { problem, world } = await problemOf({ steps: [] }, { ardia: ["/bin/sh", ARDIA_MOCK, "off"] });
  assert.equal(problem?.kind, "cli-control-off");
  assert.equal(problem!.fix, "Turn on Let programs control Ardia in Settings › Plugins › Command Line.");
  assert.equal(world.mock.runs().length, 0);
});

test("any other ardia failure shows what it said", async () => {
  const { problem } = await problemOf({ steps: [] }, { ardia: ["/bin/sh", ARDIA_MOCK, "broken"] });
  assert.equal(problem?.kind, "failed");
  assert.match(problem!.text, /protocol mismatch/);
});

test("an MCP server that didn't connect is its own problem", async () => {
  const { problem } = await problemOf({ ardia: "failed", steps: [{ say: "x" }] });
  assert.equal(problem?.kind, "mcp-failed");
  assert.match(problem!.fix, /Command Line/);
});

test("a signed-out Claude Code says to sign in", async () => {
  const { problem } = await problemOf({ steps: [], end: { type: "result", subtype: "error_during_execution", is_error: true, result: "Not logged in · Please run /login", session_id: "x" } });
  assert.equal(problem?.kind, "signed-out");
  assert.equal(problem!.fix, "Run claude once in Terminal to sign in.");
});
