import { fileURLToPath } from "node:url";

import { Maker, PROVIDERS_KEY, SELECTED_KEY } from "../src/maker.ts";
import { Agent, ARDIA_COMMAND_KEY } from "../src/agent/agent.ts";
import { fakeHost } from "./fakes.ts";
import { scenario } from "./agent-fixtures.ts";
import type { Scenario } from "./agent-fixtures.ts";

export const ARDIA_MOCK = fileURLToPath(new URL("../mock/ardia-mock.sh", import.meta.url));

export async function agentWorld(content: Scenario, options: { claude?: string[]; ardia?: string[]; kind?: string } = {}) {
  const mock = scenario(content);
  const world = fakeHost();
  world.tab.current = { url: "https://x.com/home", title: "Home / X" };
  await world.kv.set(PROVIDERS_KEY, [{ id: "c", kind: options.kind ?? "claude", name: "Claude Code", model: "", baseUrl: "", command: options.claude ?? mock.command }]);
  await world.kv.set(SELECTED_KEY, "c");
  await world.kv.set(ARDIA_COMMAND_KEY, options.ardia ?? ["/bin/sh", ARDIA_MOCK, "ok"]);
  const maker = new Maker(world.host);
  const agent = new Agent(world.host, maker);
  await maker.start();
  await agent.start();
  return { ...world, mock, maker, agent };
}
