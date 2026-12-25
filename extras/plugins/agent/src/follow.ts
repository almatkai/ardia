import type { AgentView } from "./agent/agent.ts";

export function followStamp(view: AgentView): number {
  const steps = view.turns.reduce((count, turn) => count + turn.steps.length, 0);
  const key = `${view.turns.length}|${steps}|${view.pending?.requestId ?? ""}|${view.problem ? 1 : 0}|${view.busy ? 1 : 0}`;
  let hash = 5381;
  for (let index = 0; index < key.length; index += 1) hash = ((hash * 33) ^ key.charCodeAt(index)) >>> 0;
  return hash;
}
