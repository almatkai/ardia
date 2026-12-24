import { test } from "node:test";
import assert from "node:assert/strict";

import {
  ANTHROPIC_VERSION,
  KINDS,
  KIND_ORDER,
  MAX_ARG_BYTES,
  apiAnswer,
  apiRequest,
  baseUrlProblem,
  cliAnswer,
  cliPlan,
  exitProblem,
  formatCommandLine,
  missingProblem,
  newId,
  newProvider,
  normalizeProviders,
  opencodeText,
  parseCommandLine,
  redact,
  secretName,
  sseEvents,
  testAnswer,
  testRequest,
  versionPlan,
} from "../src/providers.ts";
import type { Provider, ProviderKind } from "../src/providers.ts";
import { Cancel } from "../src/session.ts";
import { fakeNet } from "./fakes.ts";

const provider = (kind: ProviderKind, patch: Partial<Provider> = {}): Provider => ({ ...newProvider(kind, "p1"), ...patch });
const KEY = "sk-test-0123456789abcdef";
const sse = (events: unknown[]) => events.map((event) => `data: ${JSON.stringify(event)}\n\n`).join("") + "data: [DONE]\n\n";

test("Claude Code reads the request on stdin with tools, MCP and sessions off", () => {
  const plan = cliPlan(provider("claude", { model: "opus" }), "SYSTEM", "PROMPT", "/tmp/out.txt");
  assert.equal(plan.command, "claude");
  assert.deepEqual(plan.args, [
    "-p",
    "--output-format",
    "text",
    "--no-session-persistence",
    "--strict-mcp-config",
    "--disable-slash-commands",
    "--model",
    "opus",
    "--append-system-prompt",
    "SYSTEM",
    "--tools",
    "",
  ]);
  assert.equal(plan.stdin, "PROMPT");
  assert.equal(plan.outputFile, null);
  assert.ok(!cliPlan(provider("claude"), "S", "P", "/o").args.includes("--model"));
});

test("Codex runs read-only and ephemeral, takes stdin and writes its last message to a file", () => {
  const plan = cliPlan(provider("codex", { model: "gpt-5" }), "SYSTEM", "PROMPT", "/store/work/answer-1.txt");
  assert.deepEqual(plan.args, [
    "exec",
    "--skip-git-repo-check",
    "--ephemeral",
    "--sandbox",
    "read-only",
    "--color",
    "never",
    "-o",
    "/store/work/answer-1.txt",
    "-m",
    "gpt-5",
    "-",
  ]);
  assert.equal(plan.stdin, "SYSTEM\n\n---\n\nPROMPT");
  assert.equal(cliAnswer(plan, "stdout noise", "the file answer"), "the file answer");
  assert.equal(cliAnswer(plan, "stdout answer", "  "), "stdout answer");
});

test("Gemini CLI, OpenCode and custom commands take the request as their last argument", () => {
  assert.deepEqual(cliPlan(provider("gemini", { model: "gemini-2.5-pro" }), "S", "P", "/o").args, ["-m", "gemini-2.5-pro", "-p", "S\n\n---\n\nP"]);
  const open = cliPlan(provider("opencode"), "S", "P", "/o");
  assert.deepEqual(open.args, ["run", "--format", "json", "S\n\n---\n\nP"]);
  assert.equal(open.format, "opencode-json");
  const custom = cliPlan(provider("custom-cli", { command: ["/mock/ai.sh", "--fast"] }), "S", "P", "/o");
  assert.equal(custom.command, "/mock/ai.sh");
  assert.deepEqual(custom.args, ["--fast", "S\n\n---\n\nP"]);
  assert.equal(custom.stdin, null);
  assert.throws(() => cliPlan(provider("custom-cli"), "S", "P", "/o"), /Enter the command/);
  assert.throws(() => cliPlan(provider("gemini"), "S", "x".repeat(MAX_ARG_BYTES), "/o"), /too long to pass to Gemini CLI/);
  assert.doesNotThrow(() => cliPlan(provider("claude"), "S", "x".repeat(MAX_ARG_BYTES * 4), "/o"));
});

test("availability checks run --version on the right program", () => {
  assert.deepEqual(versionPlan(provider("claude")), { command: "claude", args: ["--version"] });
  assert.deepEqual(versionPlan(provider("opencode")), { command: "opencode", args: ["--version"] });
  assert.deepEqual(versionPlan(provider("custom-cli", { command: ["my-ai", "-x"] })), { command: "my-ai", args: ["--version"] });
  const missing = missingProblem(provider("codex"), "codex wasn't found on PATH");
  assert.match(missing, /codex isn't installed/);
  assert.match(missing, /codex login/);
  assert.equal(missingProblem(provider("codex"), "permission denied"), "permission denied");
});

test("OpenCode's JSON events become the answer text", () => {
  const stdout = [
    '{"type":"step_start","part":{"type":"step-start"}}',
    '{"type":"text","part":{"type":"text","text":"```json\\n{\\"a\\":1}"}}',
    '{"type":"text","part":{"type":"text","text":"\\n```"}}',
    '{"type":"step_finish"}',
  ].join("\n");
  assert.equal(opencodeText(stdout), '```json\n{"a":1}\n```');
  assert.throws(() => opencodeText('{"type":"error","error":{"message":"no model"}}'), /no model/);
});

test("exit problems explain the code, keep stderr short and hint at signing in", () => {
  assert.equal(exitProblem("Codex", { code: 0, signal: null }, "", true), null);
  assert.equal(exitProblem("Codex", { code: 0, signal: null }, "", false), "Codex exited with code 0 without an answer.");
  const auth = exitProblem("Claude Code", { code: 1, signal: null }, "Error: Invalid API key · Please run /login", true) ?? "";
  assert.match(auth, /^Claude Code exited with code 1:\nError: Invalid API key/);
  assert.match(auth, /sign in to Claude Code first/);
  assert.match(exitProblem("X", { code: null, signal: 9 }, "", false) ?? "", /stopped by signal 9/);
  assert.ok((exitProblem("X", { code: 2, signal: null }, "e".repeat(5000), false) ?? "").length < 1600);
});

test("Anthropic requests use x-api-key, the API version and stream; answers come from text deltas", () => {
  const request = apiRequest(provider("anthropic"), KEY, "SYS", "USER");
  assert.equal(request.url, "https://api.anthropic.com/v1/messages");
  assert.equal(request.headers["x-api-key"], KEY);
  assert.equal(request.headers["anthropic-version"], ANTHROPIC_VERSION);
  assert.equal(request.headers.authorization, undefined);
  const body = JSON.parse(request.body ?? "");
  assert.deepEqual(body, { model: "claude-sonnet-5-5", max_tokens: 32000, stream: true, system: "SYS", messages: [{ role: "user", content: "USER" }] });
  const stream = sse([
    { type: "message_start", message: {} },
    { type: "content_block_delta", delta: { type: "text_delta", text: "Hel" } },
    { type: "content_block_delta", delta: { type: "thinking_delta", thinking: "hmm" } },
    { type: "content_block_delta", delta: { type: "text_delta", text: "lo" } },
    { type: "message_delta", delta: { stop_reason: "end_turn" } },
  ]);
  assert.equal(apiAnswer(provider("anthropic"), 200, stream), "Hello");
  assert.throws(() => apiAnswer(provider("anthropic"), 200, sse([{ type: "content_block_delta", delta: { type: "text_delta", text: "x" } }, { type: "message_delta", delta: { stop_reason: "max_tokens" } }])), /cut off/);
  assert.throws(() => apiAnswer(provider("anthropic"), 200, sse([{ type: "error", error: { type: "overloaded_error", message: "Overloaded" } }])), /Overloaded/);
  assert.equal(apiAnswer(provider("anthropic"), 200, JSON.stringify({ content: [{ type: "text", text: "plain" }], stop_reason: "end_turn" })), "plain");
  assert.throws(() => apiAnswer(provider("anthropic"), 401, JSON.stringify({ type: "error", error: { message: "invalid x-api-key" } })), /refused the key \(401\): invalid x-api-key/);
  assert.throws(() => apiRequest(provider("anthropic"), null, "S", "U"), /Add an API key/);
});

test("OpenAI, OpenRouter and custom servers share Chat Completions with bearer keys", () => {
  const openai = apiRequest(provider("openai"), KEY, "SYS", "USER");
  assert.equal(openai.url, "https://api.openai.com/v1/chat/completions");
  assert.equal(openai.headers.authorization, `Bearer ${KEY}`);
  assert.deepEqual(JSON.parse(openai.body ?? ""), {
    model: "gpt-5",
    stream: true,
    messages: [
      { role: "system", content: "SYS" },
      { role: "user", content: "USER" },
    ],
  });
  assert.equal(apiRequest(provider("openrouter", { model: "anthropic/claude-sonnet-4.5" }), KEY, "S", "U").url, "https://openrouter.ai/api/v1/chat/completions");
  const local = apiRequest(provider("custom-api", { baseUrl: "http://localhost:11434/v1/", model: "llama3.1" }), null, "S", "U");
  assert.equal(local.url, "http://localhost:11434/v1/chat/completions");
  assert.equal(local.headers.authorization, undefined);
  assert.throws(() => apiRequest(provider("custom-api", { baseUrl: "http://10.0.0.5:1234/v1", model: "m" }), KEY, "S", "U"), /Use https to send a key/);
  assert.throws(() => apiRequest(provider("custom-api", { model: "" }), null, "S", "U"), /Enter a model name/);
  const stream = sse([{ choices: [{ delta: { role: "assistant" } }] }, { choices: [{ delta: { content: "Hi " } }] }, { choices: [{ delta: { content: "there" }, finish_reason: "stop" }] }]);
  assert.equal(apiAnswer(provider("openai"), 200, `: OPENROUTER PROCESSING\n\n${stream}`), "Hi there");
  assert.equal(apiAnswer(provider("custom-api"), 200, JSON.stringify({ choices: [{ message: { content: "whole" }, finish_reason: "stop" }] })), "whole");
  assert.throws(() => apiAnswer(provider("openai"), 200, sse([{ choices: [{ delta: { content: "x" }, finish_reason: "length" }] }])), /cut off/);
  assert.throws(() => apiAnswer(provider("openai"), 200, sse([{ choices: [{ delta: { refusal: "No." }, finish_reason: "stop" }] }])), /declined: No\./);
  assert.throws(() => apiAnswer(provider("openrouter"), 200, sse([{ error: { message: "Provider returned error" } }])), /Provider returned error/);
  assert.throws(() => apiAnswer(provider("openai"), 429, JSON.stringify({ error: { message: "Rate limit" } })), /rate limiting or out of credit \(429\): Rate limit/);
});

test("Gemini uses x-goog-api-key and streamGenerateContent, and skips thought parts", () => {
  const request = apiRequest(provider("gemini-api", { model: "models/gemini-2.5-pro" }), KEY, "SYS", "USER");
  assert.equal(request.url, "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-pro:streamGenerateContent?alt=sse");
  assert.equal(request.headers["x-goog-api-key"], KEY);
  assert.ok(!request.url.includes(KEY));
  assert.deepEqual(JSON.parse(request.body ?? ""), {
    systemInstruction: { parts: [{ text: "SYS" }] },
    contents: [{ role: "user", parts: [{ text: "USER" }] }],
  });
  const stream = sse([
    { candidates: [{ content: { parts: [{ text: "thinking", thought: true }, { text: "Ans" }] } }] },
    { candidates: [{ content: { parts: [{ text: "wer" }] }, finishReason: "STOP" }] },
  ]);
  assert.equal(apiAnswer(provider("gemini-api"), 200, stream), "Answer");
  assert.throws(() => apiAnswer(provider("gemini-api"), 200, sse([{ promptFeedback: { blockReason: "SAFETY" } }])), /blocked the request \(SAFETY\)/);
  assert.throws(() => apiAnswer(provider("gemini-api"), 200, sse([{ candidates: [{ finishReason: "MAX_TOKENS" }] }])), /cut off/);
  assert.throws(() => apiAnswer(provider("gemini-api"), 400, JSON.stringify({ error: { code: 400, message: "API key not valid", status: "INVALID_ARGUMENT" } })), /answered 400: API key not valid/);
});

test("connection tests list models or check the key without spending tokens", () => {
  assert.deepEqual(testRequest(provider("anthropic"), KEY), { url: "https://api.anthropic.com/v1/models?limit=1", method: "GET", headers: { "x-api-key": KEY, "anthropic-version": ANTHROPIC_VERSION } });
  assert.equal(testRequest(provider("openrouter"), KEY).url, "https://openrouter.ai/api/v1/key");
  assert.equal(testRequest(provider("openai"), KEY).url, "https://api.openai.com/v1/models");
  assert.equal(testRequest(provider("gemini-api"), KEY).headers["x-goog-api-key"], KEY);
  assert.deepEqual(testRequest(provider("custom-api", { baseUrl: "http://127.0.0.1:1234/v1" }), null).headers, {});
  assert.match(testAnswer(provider("openai"), 200, "{}"), /key works/);
  assert.throws(() => testAnswer(provider("openai"), 401, "{}"), /refused the key/);
});

test("requests go through the cancellable streaming fetch", async () => {
  const stream = sse([{ choices: [{ delta: { content: "ok" } }] }]);
  const { net, requests } = fakeNet(() => ({ status: 200, body: stream, chunks: [stream.slice(0, 10), stream.slice(10)] }));
  const seen: number[] = [];
  const reply = await net.request(apiRequest(provider("openai"), KEY, "S", "U"), 600_000, new Cancel(), (received) => seen.push(received));
  assert.equal(apiAnswer(provider("openai"), reply.status, reply.body), "ok");
  assert.equal(requests[0].init.stream, true);
  assert.equal(requests[0].init.timeoutMs, 600_000);
  assert.equal(requests[0].init.method, "POST");
  assert.deepEqual(seen, [10, stream.length]);
});

test("stopping closes an open stream and stopping before headers closes it when they come", async () => {
  const held = fakeNet(() => ({ status: 200, body: "", hold: true }));
  const cancel = new Cancel();
  const pending = held.net.request({ url: "https://api.openai.com/v1/chat/completions", method: "POST", headers: {} }, 1000, cancel);
  await new Promise((resolve) => setTimeout(resolve, 0));
  cancel.cancel("Stopped.");
  await assert.rejects(pending, /Stopped\./);
  assert.deepEqual(held.closed, [1]);

  let release: () => void = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  const closed: number[] = [];
  const { NetHub } = await import("../src/http.ts");
  const slow = new NetHub({
    fetch: async () => {
      await gate;
      return { id: 9, status: 200, headers: {} };
    },
    close: (id) => {
      closed.push(id);
      return true;
    },
  });
  const early = new Cancel();
  const waiting = slow.request({ url: "https://x.example/", method: "GET", headers: {} }, 1000, early);
  early.cancel("Stopped early.");
  await assert.rejects(waiting, /Stopped early\./);
  release();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(closed, [9]);
});

test("chunks that arrive before fetch resolves are replayed in order", async () => {
  const { NetHub } = await import("../src/http.ts");
  let hub: InstanceType<typeof NetHub> | null = null;
  hub = new NetHub({
    fetch: async () => {
      hub?.chunk({ id: 4, data: "a" });
      hub?.chunk({ id: 5, data: "other" });
      hub?.chunk({ id: 4, data: "b" });
      hub?.end({ id: 4, error: null });
      return { id: 4, status: 200, headers: {} };
    },
    close: () => true,
  });
  assert.deepEqual(await hub.request({ url: "https://x.example/", method: "GET", headers: {} }, 1000, new Cancel()), { status: 200, body: "ab" });
});

test("stored providers are cleaned, bounded and keyed by safe ids", () => {
  const stored = [
    { id: "pabc", kind: "claude", name: " Work\nClaude ", model: "opus", command: [] },
    { id: "pabc", kind: "openai", name: "dup" },
    { id: "../x", kind: "openai" },
    { id: "pdef", kind: "nope" },
    { id: "pghi", kind: "custom-cli", command: ["ai", 3, "", "--x"] },
    "junk",
  ];
  const providers = normalizeProviders(stored);
  assert.deepEqual(
    providers.map((each) => [each.id, each.kind, each.name]),
    [
      ["pabc", "claude", "Work Claude"],
      ["pghi", "custom-cli", "Custom command"],
    ],
  );
  assert.deepEqual(providers[1].command, ["ai", "--x"]);
  assert.deepEqual(normalizeProviders(null), []);
  assert.match(secretName({ id: newId() }), /^key-p[a-z0-9]{10}$/);
  assert.equal(newProvider("claude", "p2", [provider("claude")]).name, "Claude Code 2");
  for (const kind of KIND_ORDER) assert.ok(KINDS[kind].label);
});

test("custom commands parse like a shell line and format back", () => {
  assert.deepEqual(parseCommandLine(`my-ai --flag "two words" 'it''s' a\\ b ""`), ["my-ai", "--flag", "two words", "its", "a b", ""]);
  assert.throws(() => parseCommandLine('ai "open'), /unclosed quote/);
  assert.equal(formatCommandLine(["my-ai", "two words", "it's", ""]), `my-ai 'two words' 'it'\\''s' ''`);
  assert.deepEqual(parseCommandLine(formatCommandLine(["a", "b c", "d'e"])), ["a", "b c", "d'e"]);
});

test("base URLs must be http(s) and never carry credentials", () => {
  assert.equal(baseUrlProblem("http://localhost:1234/v1", true), null);
  assert.equal(baseUrlProblem("https://ai.example.com/v1", true), null);
  assert.equal(baseUrlProblem("http://192.168.1.5:1234/v1", false), null);
  assert.match(baseUrlProblem("http://192.168.1.5:1234/v1", true) ?? "", /Use https/);
  assert.match(baseUrlProblem("ftp://x", false) ?? "", /http:\/\/ or https:\/\//);
  assert.match(baseUrlProblem("https://user:pw@x.example", false) ?? "", /not in the address/);
  assert.match(baseUrlProblem("nope", false) ?? "", /Enter the server's address/);
});

test("keys are scrubbed from error text and SSE junk is skipped", () => {
  assert.equal(redact(`bad key ${KEY} here`, KEY), "bad key [key] here");
  assert.equal(redact("short abc", "abc"), "short abc");
  assert.deepEqual(sseEvents("event: x\ndata: {\"a\":1}\n\ndata: nope\ndata: [DONE]\n"), [{ a: 1 }]);
});
