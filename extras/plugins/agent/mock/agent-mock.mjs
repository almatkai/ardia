import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline";

const [scenarioPath, ...argv] = process.argv.slice(2);
const scenario = JSON.parse(readFileSync(scenarioPath, "utf8"));
const runsPath = `${scenarioPath}.argv.json`;
const logPath = `${scenarioPath}.log`;

if (argv.includes("--version")) {
  process.stdout.write("2.1.353 (Claude Code)\n");
  process.exit(0);
}

const runs = existsSync(runsPath) ? JSON.parse(readFileSync(runsPath, "utf8")) : [];
runs.push(argv);
writeFileSync(runsPath, JSON.stringify(runs));

const valueAfter = (flag) => {
  const at = argv.indexOf(flag);
  return at >= 0 ? argv[at + 1] : null;
};
const resumed = valueAfter("--resume");
const session = resumed ?? valueAfter("--session-id") ?? "no-session";
const turn = Array.isArray(scenario.runs) ? scenario.runs[Math.min(runs.length - 1, scenario.runs.length - 1)] : scenario;
const steps = Array.isArray(turn.steps) ? turn.steps : [];

const log = (line) => appendFileSync(logPath, `${line}\n`);
const say = (value) => process.stdout.write(`${JSON.stringify(value)}\n`);

if (resumed && turn.resumeFails) {
  process.stderr.write(`${turn.resumeFails}\n`);
  process.exit(1);
}

const input = createInterface({ input: process.stdin });
const waiting = [];
const queued = [];
let closed = false;

input.on("line", (line) => {
  let message;
  try {
    message = JSON.parse(line);
  } catch {
    return;
  }
  if (waiting.length) waiting.shift()(message);
  else queued.push(message);
});
input.on("close", () => {
  closed = true;
  while (waiting.length) waiting.shift()(null);
});

const next = () =>
  new Promise((resolve) => {
    if (queued.length) resolve(queued.shift());
    else if (closed) resolve(null);
    else waiting.push(resolve);
  });

const first = await next();
const userText = first?.message?.content?.[0]?.text ?? "";
log(`user ${JSON.stringify(userText)}`);

say({
  type: "system",
  subtype: "init",
  session_id: session,
  tools: ["mcp__ardia__browser_act"],
  mcp_servers: [{ name: "ardia", status: turn.ardia ?? "connected" }],
});

let last = "";
let count = 0;
for (const step of steps) {
  if (step.hang) {
    await new Promise(() => {});
  }
  if (typeof step.say === "string") {
    last = step.say;
    say({ type: "assistant", message: { role: "assistant", content: [{ type: "text", text: step.say }] }, session_id: session });
    continue;
  }
  if (step.call) {
    count += 1;
    const toolUseId = `toolu_${count}`;
    const requestId = `req_${count}`;
    const tool = step.tool ?? "mcp__ardia__browser_act";
    say({ type: "assistant", message: { role: "assistant", content: [{ type: "tool_use", id: toolUseId, name: tool, input: step.call }] }, session_id: session });
    say({ type: "control_request", request_id: requestId, request: { subtype: "can_use_tool", tool_name: tool, input: step.call, tool_use_id: toolUseId } });
    let reply = null;
    while (true) {
      reply = await next();
      if (reply === null) process.exit(0);
      if (reply.type === "control_response" && reply.response?.request_id === requestId) break;
    }
    const answer = reply.response.response ?? {};
    if (answer.behavior === "allow") {
      log("allow");
      say({ type: "user", message: { role: "user", content: [{ type: "tool_result", tool_use_id: toolUseId, content: [{ type: "text", text: step.result ?? "" }] }] }, session_id: session });
    } else {
      log(`deny ${answer.message ?? ""}`);
      say({ type: "user", message: { role: "user", content: [{ type: "tool_result", tool_use_id: toolUseId, content: answer.message ?? "Denied.", is_error: true }] }, session_id: session });
    }
  }
}

say(
  turn.end ?? { type: "result", subtype: "success", is_error: false, result: last, session_id: session },
);

while ((await next()) !== null) {}
process.exit(0);
