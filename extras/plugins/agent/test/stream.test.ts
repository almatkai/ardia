import { test } from "node:test";
import assert from "node:assert/strict";

import { allowReply, denyReply, parseLine, userMessage } from "../src/agent/stream.ts";

test("parseLine reads every event the agent needs", () => {
  assert.deepEqual(
    parseLine(JSON.stringify({ type: "system", subtype: "init", session_id: "s1", mcp_servers: [{ name: "ardia", status: "connected" }] })),
    [{ kind: "init", sessionId: "s1", ardia: "connected" }],
  );
  assert.deepEqual(
    parseLine(JSON.stringify({ type: "system", subtype: "init", session_id: "s1", mcp_servers: [{ name: "ardia", status: "failed" }] })),
    [{ kind: "init", sessionId: "s1", ardia: "failed" }],
  );
  assert.deepEqual(parseLine(JSON.stringify({ type: "system", subtype: "init", session_id: "s1", mcp_servers: [] })), [
    { kind: "init", sessionId: "s1", ardia: "missing" },
  ]);
  assert.deepEqual(
    parseLine(
      JSON.stringify({
        type: "assistant",
        message: {
          content: [
            { type: "text", text: "Reading it." },
            { type: "tool_use", id: "toolu_1", name: "mcp__ardia__browser_act", input: { command: "read", args: [] } },
          ],
        },
      }),
    ),
    [
      { kind: "text", text: "Reading it." },
      { kind: "tool", id: "toolu_1", name: "mcp__ardia__browser_act", input: { command: "read", args: [] } },
    ],
  );
  assert.deepEqual(
    parseLine(JSON.stringify({ type: "user", message: { content: [{ type: "tool_result", tool_use_id: "toolu_1", content: [{ type: "text", text: "page" }, { type: "text", text: "text" }] }] } })),
    [{ kind: "toolResult", id: "toolu_1", text: "page\ntext", isError: false }],
  );
  assert.deepEqual(
    parseLine(JSON.stringify({ type: "user", message: { content: [{ type: "tool_result", tool_use_id: "toolu_2", content: "no", is_error: true }] } })),
    [{ kind: "toolResult", id: "toolu_2", text: "no", isError: true }],
  );
  assert.deepEqual(
    parseLine(JSON.stringify({ type: "control_request", request_id: "r1", request: { subtype: "can_use_tool", tool_name: "mcp__ardia__browser_act", input: { command: "click", args: ["@e1"] } } })),
    [{ kind: "ask", requestId: "r1", toolName: "mcp__ardia__browser_act", input: { command: "click", args: ["@e1"] } }],
  );
  assert.deepEqual(parseLine(JSON.stringify({ type: "result", subtype: "success", is_error: false, result: "Done", session_id: "s1" })), [
    { kind: "result", ok: true, text: "Done", sessionId: "s1" },
  ]);
  assert.deepEqual(parseLine(JSON.stringify({ type: "result", subtype: "error_during_execution", is_error: true, errors: ["Not logged in"], session_id: "s1" })), [
    { kind: "result", ok: false, text: "Not logged in", sessionId: "s1" },
  ]);
  assert.deepEqual(parseLine("not json {"), [{ kind: "noise" }]);
  assert.deepEqual(parseLine(JSON.stringify({ type: "stream_event" })), [{ kind: "noise" }]);
  assert.deepEqual(parseLine(JSON.stringify({ type: "control_request", request_id: "r2", request: { subtype: "hook_callback" } })), [{ kind: "noise" }]);
});

test("replies and messages are one JSON line each", () => {
  const user = userMessage("hi\nthere");
  assert.ok(user.endsWith("\n"));
  assert.equal(user.indexOf("\n"), user.length - 1);
  assert.deepEqual(JSON.parse(user), {
    type: "user",
    message: { role: "user", content: [{ type: "text", text: "hi\nthere" }] },
    parent_tool_use_id: null,
    session_id: "",
  });
  assert.deepEqual(JSON.parse(allowReply("r1", { command: "read" })), {
    type: "control_response",
    response: { subtype: "success", request_id: "r1", response: { behavior: "allow", updatedInput: { command: "read" } } },
  });
  assert.deepEqual(JSON.parse(denyReply("r2", "The owner declined.")), {
    type: "control_response",
    response: { subtype: "success", request_id: "r2", response: { behavior: "deny", message: "The owner declined." } },
  });
});
