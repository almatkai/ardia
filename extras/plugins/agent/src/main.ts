import { command, notify, toggleDock } from "ardia/chrome";
import { fired } from "ardia/shortcuts";
import { agent, maker, startRuntime } from "./runtime.ts";

startRuntime();

export const PANEL = "agent.panel";

function say(title: string, body: string): void {
  notify(title, body).catch(() => {});
}

export function runCommand(id: string): void {
  if (id === "agent.toggle") {
    toggleDock(PANEL).catch(() => {});
    return;
  }
  if (id === "agent.stop") {
    const stopped = agent.stop() || maker.stop();
    if (stopped) say("Agent stopped", "The request was cancelled.");
    else say("Agent", "Nothing is running.");
  }
}

command.on((event: { command: string }) => runCommand(event.command));
fired.on((event: { command: string }) => runCommand(event.command));
