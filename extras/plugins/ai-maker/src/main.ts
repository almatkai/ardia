import { command, notify } from "ardia/chrome";
import { active } from "ardia/tabs";
import { maker, startRuntime } from "./runtime.ts";
import { siteOf } from "./targets.ts";
import type { Target } from "./targets.ts";

startRuntime();

function say(title: string, body: string): void {
  notify(title, body).catch(() => {});
}

const OPEN = "Open AI Maker in the right dock rail to describe it.";

const TARGET_COMMANDS: Record<string, Target> = {
  "ai-maker.make-extension": "extension",
  "ai-maker.boost-site": "boost",
  "ai-maker.make-plugin": "plugin",
};

export function runCommand(id: string): void {
  if (id === "ai-maker.stop") {
    if (maker.stop()) say("AI Maker stopped", "The request was cancelled.");
    else say("AI Maker", "Nothing is running.");
    return;
  }
  const target = TARGET_COMMANDS[id];
  if (!target) return;
  if (target === "boost") {
    const site = siteOf(active()?.url ?? "");
    if (!site) {
      say("AI Maker", "Open a website first. Boosts work on websites.");
      return;
    }
    maker.setTarget("boost");
    say(`Boost ${site} with AI`, OPEN);
    return;
  }
  maker.setTarget(target);
  say(target === "extension" ? "Make an extension" : "Make a plugin", OPEN);
}

command.on((event: { command: string }) => runCommand(event.command));
