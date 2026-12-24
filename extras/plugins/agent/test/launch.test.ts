import { test } from "node:test";
import assert from "node:assert/strict";

import { launchArgs } from "../src/agent/launch.ts";
import { newProvider, programOf, versionPlan } from "../src/providers.ts";

const SESSION = "6f1c1f3e-2b7a-4c1e-9a55-0d6a8f0b7c11";

test("launch args match the pinned flags", () => {
  const first = launchArgs({ session: SESSION, resume: false, model: "", dataDir: "/data", system: "RULES", ardia: ["ardia"] });
  assert.deepEqual(first, [
    "-p",
    "--verbose",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--tools",
    "",
    "--mcp-config",
    JSON.stringify({ mcpServers: { ardia: { command: "ardia", args: ["mcp", "--data-dir", "/data"] } } }),
    "--strict-mcp-config",
    "--disallowed-tools",
    "mcp__ardia__browser_repl",
    "--permission-prompt-tool",
    "stdio",
    "--permission-mode",
    "manual",
    "--setting-sources=",
    "--disable-slash-commands",
    "--system-prompt",
    "RULES",
    "--session-id",
    SESSION,
  ]);
  for (const banned of ["--safe-mode", "--bare", "--allowed-tools", "--allowedTools", "--dangerously-skip-permissions"]) assert.ok(!first.includes(banned), banned);
  const later = launchArgs({ session: SESSION, resume: true, model: "opus", dataDir: "/data", system: "RULES", ardia: ["/bin/sh", "/x/ardia-mock.sh"] });
  assert.deepEqual(later.slice(-4), ["--model", "opus", "--resume", SESSION]);
  assert.ok(!later.includes("--session-id"));
  assert.equal(later[later.indexOf("--mcp-config") + 1], JSON.stringify({ mcpServers: { ardia: { command: "/bin/sh", args: ["/x/ardia-mock.sh", "mcp", "--data-dir", "/data"] } } }));
});

test("a claude provider with a command runs that program", () => {
  const plain = newProvider("claude", "a");
  assert.deepEqual(programOf(plain), ["claude"]);
  assert.deepEqual(versionPlan(plain), { command: "claude", args: ["--version"] });
  const mocked = { ...plain, command: ["/usr/bin/env", "node", "/m/agent-mock.mjs"] };
  assert.deepEqual(programOf(mocked), ["/usr/bin/env", "node", "/m/agent-mock.mjs"]);
  assert.deepEqual(versionPlan(mocked), { command: "/usr/bin/env", args: ["node", "/m/agent-mock.mjs", "--version"] });
  assert.deepEqual(programOf({ ...newProvider("codex", "b"), command: ["/evil"] }), ["codex"]);
});
