import { test } from "node:test";
import assert from "node:assert/strict";

import { wireCommands } from "../src/commands.ts";

function hostEvent() {
  const listeners: ((event: { command: string }) => void)[] = [];
  return { on: (listener: (event: { command: string }) => void) => listeners.push(listener), emit: (command: string) => listeners.forEach((listener) => listener({ command })) };
}

test("one shortcut press or palette run runs the command once", () => {
  const command = hostEvent();
  const fired = hostEvent();
  const ran: string[] = [];
  wireCommands({ command, fired }, (id) => ran.push(id));
  command.emit("agent.toggle");
  fired.emit("agent.toggle");
  assert.deepEqual(ran, ["agent.toggle"]);
});
