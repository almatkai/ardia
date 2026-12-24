import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { until } from "./fakes.ts";
import { agentWorld } from "./agent-world.ts";

const feed = readFileSync(new URL("./fixtures/snapshot-feed.txt", import.meta.url), "utf8");
const ANSWER = "Done";

const EXTENSION = {
  name: "Hide Reposts",
  summary: "Hides reposts on x.com.",
  target: "extension",
  files: [
    { path: "manifest.json", content: JSON.stringify({ manifest_version: 3, name: "Hide Reposts", version: "1.0.0", content_scripts: [{ matches: ["https://x.com/*"], css: ["hide.css"] }] }) },
    { path: "hide.css", content: "article[aria-label$=\"reposted\"] { display: none !important; }\n" },
  ],
};

test("a read step runs without asking and shows as a done step", async () => {
  const world = await agentWorld({ steps: [{ call: { command: "read", args: [] }, result: "Home / X\n  https://x.com/home\nShipping today." }, { say: ANSWER }] });
  await world.agent.send("what's here?");
  const view = world.agent.view;
  const agentTurn = view.turns.at(-1)!;
  assert.equal(view.turns.length, 2);
  assert.equal(view.turns[0]!.role, "you");
  assert.equal(agentTurn.role, "agent");
  assert.equal(agentTurn.text, ANSWER);
  assert.equal(agentTurn.steps.length, 1);
  assert.equal(agentTurn.steps[0]!.label, "Read x.com/home");
  assert.equal(agentTurn.steps[0]!.state, "done");
  assert.ok(agentTurn.steps[0]!.detail.startsWith("ardia browse read\n\nHome / X"));
  assert.equal(view.pending, null);
  assert.equal(view.busy, false);
  assert.equal(view.problem, null);
  assert.deepEqual(world.mock.log().slice(1), ["allow"]);
});

test("an irreversible click waits for the owner and Yes lets it run", async () => {
  const world = await agentWorld({ steps: [{ call: { command: "snapshot", args: ["-i"] }, result: feed }, { call: { command: "click", args: ["@e4"] }, result: "clicked" }, { say: "Replied." }] });
  const sent = world.agent.send("reply to Ada");
  await until(() => world.agent.view.pending !== null);
  const pending = world.agent.view.pending!;
  assert.equal(pending.card.target, "button “Reply”");
  assert.equal(pending.card.site, "x.com");
  assert.equal(world.agent.view.turns.at(-1)!.steps.at(-1)!.label, "Clicked “Reply”");
  world.agent.answer(true);
  await sent;
  assert.deepEqual(world.mock.log().slice(1), ["allow", "allow"]);
  assert.equal(world.agent.view.turns.at(-1)!.steps.at(-1)!.state, "done");
  assert.equal(world.agent.view.pending, null);
});

test("No denies the click and the agent hears why", async () => {
  const world = await agentWorld({ steps: [{ call: { command: "snapshot", args: ["-i"] }, result: feed }, { call: { command: "click", args: ["@e3"] }, result: "clicked" }, { say: "OK, I won't." }] });
  const sent = world.agent.send("post it");
  await until(() => world.agent.view.pending !== null);
  world.agent.answer(false);
  await sent;
  const log = world.mock.log();
  assert.equal(log[1], "allow");
  assert.match(log[2]!, /^deny .*The owner said no/);
  assert.equal(world.agent.view.turns.at(-1)!.steps.at(-1)!.state, "denied");
});

test("a refused call is denied without asking", async () => {
  const world = await agentWorld({ steps: [{ call: { command: "eval", args: ["document.cookie"] }, result: "x" }, { say: "Can't." }] });
  await world.agent.send("read cookies");
  assert.match(world.mock.log()[1]!, /^deny eval isn't allowed/);
  assert.equal(world.agent.view.turns.at(-1)!.steps[0]!.state, "denied");
  assert.equal(world.agent.view.pending, null);
});

test("stop while a card waits ends the turn and keeps the chat", async () => {
  const world = await agentWorld({ runs: [{ steps: [{ call: { command: "snapshot", args: ["-i"] }, result: feed }, { call: { command: "click", args: ["@e4"] }, result: "clicked" }, { say: "x" }] }, { steps: [{ say: "Back." }] }] });
  const sent = world.agent.send("reply");
  await until(() => world.agent.view.pending !== null);
  assert.equal(world.agent.stop(), true);
  await sent;
  const view = world.agent.view;
  assert.equal(view.pending, null);
  assert.equal(view.busy, false);
  assert.equal(view.turns.at(-1)!.steps.at(-1)!.state, "denied");
  await world.agent.send("are you there?");
  const runs = world.mock.runs();
  assert.equal(runs.length, 2);
  const first = runs[0]!;
  const second = runs[1]!;
  const session = first[first.indexOf("--session-id") + 1];
  assert.ok(session);
  assert.equal(second[second.indexOf("--resume") + 1], session);
  assert.equal(world.agent.view.turns.at(-1)!.text, "Back.");
});

test("the first turn names the session and later turns resume it", async () => {
  const world = await agentWorld({ steps: [{ say: "Hi." }] });
  await world.agent.send("one");
  await world.agent.send("two");
  const [first, second] = world.mock.runs();
  assert.ok(first!.includes("--session-id"));
  assert.ok(!first!.includes("--resume"));
  assert.equal(second![second!.indexOf("--resume") + 1], first![first!.indexOf("--session-id") + 1]);
  assert.match(first![first!.indexOf("--session-id") + 1]!, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  assert.ok(first!.includes("--setting-sources="));
  assert.equal(world.agent.view.turns.length, 4);
});

test("the context line goes first in the message", async () => {
  const world = await agentWorld({ steps: [{ say: "Hi." }] });
  await world.agent.send("what's this?");
  const sent = JSON.parse(world.mock.log()[0]!.slice("user ".length)) as string;
  assert.equal(sent, "On https://x.com/home · Home / X\n\nwhat's this?");
  world.tab.current = null;
  await world.agent.send("and now?");
  assert.equal(JSON.parse(world.mock.log().at(-1)!.slice("user ".length)), "and now?");
});

test("a bundle in the final answer becomes a result card", async () => {
  const world = await agentWorld({ steps: [{ say: `Here it is.\n\n\`\`\`json\n${JSON.stringify(EXTENSION)}\n\`\`\`` }] });
  await world.agent.send("make an extension that hides reposts");
  const result = world.maker.view.result;
  assert.ok(result);
  assert.equal(result.checked.target, "extension");
  assert.equal(result.checked.bundle.name, "Hide Reposts");
  const turn = world.agent.view.turns.at(-1)!;
  assert.ok(turn.resultId);
  assert.equal(result.madeBy, turn.resultId);
  assert.equal(turn.text, "Here it is.");
});

test("another provider answers once and says it can't act", async () => {
  const world = await agentWorld({}, { kind: "custom-cli", claude: ["/bin/sh", "-c", "printf 'It is a feed.'", "sh"] });
  await world.agent.send("what's this?");
  const turn = world.agent.view.turns.at(-1)!;
  assert.equal(turn.text, "It is a feed.");
  assert.equal(turn.note, "This provider can't act in the browser or remember the chat yet.");
});
