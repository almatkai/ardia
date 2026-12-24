import { byteLength } from "./bytes.ts";
import { combinedPrompt } from "./prompts.ts";
import { parseUrl } from "./url.ts";

export type CliKind = "claude" | "codex" | "gemini" | "opencode" | "custom-cli";
export type ApiKind = "anthropic" | "openai" | "openrouter" | "gemini-api" | "custom-api";
export type ProviderKind = CliKind | ApiKind;

export type Provider = {
  id: string;
  kind: ProviderKind;
  name: string;
  model: string;
  baseUrl: string;
  command: string[];
};

export type KindInfo = {
  label: string;
  via: "cli" | "api";
  bin: string;
  install: string;
  defaultModel: string;
  modelHint: string;
  baseUrl: string;
  keyRequired: boolean;
  keysUrl: string;
  host: string;
};

const cli = (label: string, bin: string, install: string, modelHint: string): KindInfo => ({
  label,
  via: "cli",
  bin,
  install,
  defaultModel: "",
  modelHint,
  baseUrl: "",
  keyRequired: false,
  keysUrl: "",
  host: "",
});

export const KINDS: Record<ProviderKind, KindInfo> = {
  claude: cli(
    "Claude Code",
    "claude",
    "Install Claude Code (npm install -g @anthropic-ai/claude-code), then run claude once in Terminal to sign in with your Claude account.",
    "Empty uses your Claude Code default; or sonnet, opus, or a full model name",
  ),
  codex: cli(
    "OpenAI Codex (ChatGPT)",
    "codex",
    "Install Codex (npm install -g @openai/codex), then run codex login in Terminal to sign in with your ChatGPT account.",
    "Empty uses your Codex default; or a model name like gpt-5",
  ),
  gemini: cli(
    "Gemini CLI",
    "gemini",
    "Install the Gemini CLI (npm install -g @google/gemini-cli), then run gemini once in Terminal to sign in with your Google account.",
    "Empty uses your Gemini CLI default; or a model name like gemini-2.5-pro",
  ),
  opencode: cli(
    "OpenCode",
    "opencode",
    "Install OpenCode (curl -fsSL https://opencode.ai/install | bash), then run opencode auth login in Terminal.",
    "Empty uses your OpenCode default; or provider/model",
  ),
  "custom-cli": cli(
    "Custom command",
    "",
    "Enter the program and its arguments. Agent adds the request as the last argument and reads the answer from its output.",
    "Not used; put model flags in the command",
  ),
  anthropic: {
    label: "Anthropic API",
    via: "api",
    bin: "",
    install: "",
    defaultModel: "claude-sonnet-5-5",
    modelHint: "A Claude model name",
    baseUrl: "https://api.anthropic.com/v1",
    keyRequired: true,
    keysUrl: "https://console.anthropic.com/settings/keys",
    host: "api.anthropic.com",
  },
  openai: {
    label: "OpenAI API",
    via: "api",
    bin: "",
    install: "",
    defaultModel: "gpt-5",
    modelHint: "An OpenAI model name",
    baseUrl: "https://api.openai.com/v1",
    keyRequired: true,
    keysUrl: "https://platform.openai.com/api-keys",
    host: "api.openai.com",
  },
  openrouter: {
    label: "OpenRouter",
    via: "api",
    bin: "",
    install: "",
    defaultModel: "openrouter/auto",
    modelHint: "An OpenRouter model id like anthropic/claude-sonnet-4.5",
    baseUrl: "https://openrouter.ai/api/v1",
    keyRequired: true,
    keysUrl: "https://openrouter.ai/settings/keys",
    host: "openrouter.ai",
  },
  "gemini-api": {
    label: "Google Gemini API",
    via: "api",
    bin: "",
    install: "",
    defaultModel: "gemini-pro-latest",
    modelHint: "A Gemini model name",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta",
    keyRequired: true,
    keysUrl: "https://aistudio.google.com/apikey",
    host: "generativelanguage.googleapis.com",
  },
  "custom-api": {
    label: "Custom OpenAI-compatible server",
    via: "api",
    bin: "",
    install: "",
    defaultModel: "",
    modelHint: "The model name your server uses, like llama3.1",
    baseUrl: "http://localhost:11434/v1",
    keyRequired: false,
    keysUrl: "",
    host: "",
  },
};

export const KIND_ORDER: readonly ProviderKind[] = [
  "claude",
  "codex",
  "gemini",
  "opencode",
  "custom-cli",
  "anthropic",
  "openai",
  "openrouter",
  "gemini-api",
  "custom-api",
];

export const MAX_PROVIDERS = 32;
export const MAX_ARG_BYTES = 120 * 1024;
export const ANTHROPIC_VERSION = "2023-06-01";
export const MAX_OUTPUT_TOKENS = 32000;

export class ProviderError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ProviderError";
  }
}

export function isKind(value: unknown): value is ProviderKind {
  return typeof value === "string" && (KIND_ORDER as readonly string[]).includes(value);
}

export function isCli(kind: ProviderKind): kind is CliKind {
  return KINDS[kind].via === "cli";
}

export function newId(random: () => number = Math.random): string {
  let id = "p";
  for (let index = 0; index < 10; index++) id += Math.floor(random() * 36).toString(36);
  return id;
}

export function secretName(provider: { id: string }): string {
  return `key-${provider.id}`;
}

export function newProvider(kind: ProviderKind, id: string, existing: Provider[] = []): Provider {
  const info = KINDS[kind];
  const taken = new Set(existing.map((provider) => provider.name));
  let name = info.label;
  for (let count = 2; taken.has(name); count++) name = `${info.label} ${count}`;
  return { id, kind, name, model: info.defaultModel, baseUrl: info.baseUrl, command: [] };
}

function shortText(value: unknown, limit: number): string {
  return typeof value === "string" ? value.replace(/[\u0000-\u001f\u007f]+/g, " ").trim().slice(0, limit) : "";
}

export function normalizeProviders(stored: unknown): Provider[] {
  if (!Array.isArray(stored)) return [];
  const seen = new Set<string>();
  const out: Provider[] = [];
  for (const item of stored) {
    if (out.length >= MAX_PROVIDERS) break;
    if (item === null || typeof item !== "object") continue;
    const fields = item as { [key: string]: unknown };
    const id = typeof fields.id === "string" && /^[a-z0-9]{1,40}$/.test(fields.id) ? fields.id : "";
    if (!id || seen.has(id) || !isKind(fields.kind)) continue;
    seen.add(id);
    const kind = fields.kind;
    const command = Array.isArray(fields.command)
      ? fields.command.filter((part): part is string => typeof part === "string" && part.length > 0 && part.length <= 4096).slice(0, 64)
      : [];
    out.push({
      id,
      kind,
      name: shortText(fields.name, 60) || KINDS[kind].label,
      model: shortText(fields.model, 200),
      baseUrl: shortText(fields.baseUrl, 500) || KINDS[kind].baseUrl,
      command,
    });
  }
  return out;
}

export function parseCommandLine(text: string): string[] {
  const args: string[] = [];
  let current = "";
  let quote: string | null = null;
  let started = false;
  for (let at = 0; at < text.length; at++) {
    const ch = text[at];
    if (quote) {
      if (ch === quote) quote = null;
      else if (ch === "\\" && quote === '"' && at + 1 < text.length && /["\\]/.test(text[at + 1])) current += text[++at];
      else current += ch;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
      started = true;
    } else if (ch === "\\" && at + 1 < text.length) {
      current += text[++at];
      started = true;
    } else if (/\s/.test(ch)) {
      if (started) args.push(current);
      current = "";
      started = false;
    } else {
      current += ch;
      started = true;
    }
  }
  if (quote) throw new ProviderError("The command has an unclosed quote.");
  if (started) args.push(current);
  return args;
}

export function formatCommandLine(args: string[]): string {
  return args.map((arg) => (arg === "" ? "''" : /^[A-Za-z0-9_./:=@%+-]+$/.test(arg) ? arg : `'${arg.replace(/'/g, `'\\''`)}'`)).join(" ");
}

export type CliPlan = {
  command: string;
  args: string[];
  stdin: string | null;
  outputFile: string | null;
  format: "text" | "opencode-json";
};

function argFits(prompt: string, name: string): void {
  if (byteLength(prompt) > MAX_ARG_BYTES) {
    throw new ProviderError(`This request is too long to pass to ${name} on its command line. Shorten it, or use Claude Code, Codex or an API provider.`);
  }
}

export function cliPlan(provider: Provider, system: string, prompt: string, outputFile: string): CliPlan {
  const model = provider.model.trim();
  switch (provider.kind) {
    case "claude": {
      const [command = "claude", ...prefix] = programOf(provider);
      return {
        command,
        args: [
          ...prefix,
          "-p",
          "--output-format",
          "text",
          "--no-session-persistence",
          "--strict-mcp-config",
          "--disable-slash-commands",
          ...(model ? ["--model", model] : []),
          "--append-system-prompt",
          system,
          "--tools",
          "",
        ],
        stdin: prompt,
        outputFile: null,
        format: "text",
      };
    }
    case "codex":
      return {
        command: "codex",
        args: [
          "exec",
          "--skip-git-repo-check",
          "--ephemeral",
          "--sandbox",
          "read-only",
          "--color",
          "never",
          "-o",
          outputFile,
          ...(model ? ["-m", model] : []),
          "-",
        ],
        stdin: combinedPrompt(system, prompt),
        outputFile,
        format: "text",
      };
    case "gemini": {
      const full = combinedPrompt(system, prompt);
      argFits(full, "Gemini CLI");
      return { command: "gemini", args: [...(model ? ["-m", model] : []), "-p", full], stdin: null, outputFile: null, format: "text" };
    }
    case "opencode": {
      const full = combinedPrompt(system, prompt);
      argFits(full, "OpenCode");
      return {
        command: "opencode",
        args: ["run", "--format", "json", ...(model ? ["-m", model] : []), full],
        stdin: null,
        outputFile: null,
        format: "opencode-json",
      };
    }
    case "custom-cli": {
      const [program, ...rest] = provider.command;
      if (!program) throw new ProviderError("Enter the command to run for this provider.");
      const full = combinedPrompt(system, prompt);
      argFits(full, provider.name);
      return { command: program, args: [...rest, full], stdin: null, outputFile: null, format: "text" };
    }
    default:
      throw new ProviderError(`${provider.name} isn't a command-line provider.`);
  }
}

export function programOf(provider: Provider): string[] {
  if (provider.kind === "custom-cli" || (provider.kind === "claude" && provider.command.length > 0)) return [...provider.command];
  return [KINDS[provider.kind].bin];
}

export function versionPlan(provider: Provider): { command: string; args: string[] } {
  const [program, ...prefix] = programOf(provider);
  if (!program) throw new ProviderError("Enter the command to run for this provider.");
  return { command: program, args: [...(provider.kind === "claude" ? prefix : []), "--version"] };
}

function textOf(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function fieldsOf(value: unknown): { [key: string]: unknown } {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? (value as { [key: string]: unknown }) : {};
}

export function opencodeText(stdout: string): string {
  let text = "";
  let error = "";
  for (const line of stdout.split("\n")) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    let event: { [key: string]: unknown };
    try {
      event = fieldsOf(JSON.parse(trimmed));
    } catch {
      text += `${trimmed}\n`;
      continue;
    }
    const part = fieldsOf(event.part ?? fieldsOf(event.properties).part);
    const type = textOf(event.type) ?? textOf(part.type) ?? "";
    if (type === "error" || event.error) {
      error = textOf(fieldsOf(event.error).message) ?? textOf(event.error) ?? textOf(event.message) ?? "OpenCode reported an error.";
      continue;
    }
    if (type === "text" || textOf(part.type) === "text") text += textOf(part.text) ?? textOf(event.text) ?? "";
  }
  if (!text.trim() && error) throw new ProviderError(error);
  return text;
}

export function cliAnswer(plan: CliPlan, stdout: string, fileText: string | null): string {
  if (plan.outputFile && fileText && fileText.trim()) return fileText;
  return plan.format === "opencode-json" ? opencodeText(stdout) : stdout;
}

export type Exit = { code: number | null; signal: number | null };

export function exitProblem(name: string, exit: Exit, stderr: string, answered: boolean): string | null {
  if (exit.code === 0 && answered) return null;
  const how = exit.code !== null ? `exited with code ${exit.code}` : exit.signal !== null ? `was stopped by signal ${exit.signal}` : "ended";
  const detail = stderr.trim().slice(-1500);
  const login = /log ?in|sign ?in|auth|credential|api key|unauthori[sz]ed|401/i.test(detail)
    ? `\n\nIf you aren't signed in, open Terminal and sign in to ${name} first.`
    : "";
  const summary = exit.code === 0 ? `${name} ${how} without an answer` : `${name} ${how}`;
  return detail ? `${summary}:\n${detail}${login}` : `${summary}.${login}`;
}

export function missingProblem(provider: Provider, error: string): string {
  if (/wasn't found on PATH|not found|No such file|ENOENT/i.test(error)) {
    const program = programOf(provider)[0] || "The program";
    return `${program} isn't installed or isn't on your login PATH. ${KINDS[provider.kind].install}`;
  }
  return error;
}

export type HttpRequest = { url: string; method: string; headers: Record<string, string>; body?: string };

function isLoopback(host: string): boolean {
  return host === "localhost" || host === "[::1]" || /^127\.\d+\.\d+\.\d+$/.test(host) || host.endsWith(".localhost");
}

export function baseUrlProblem(raw: string, hasKey: boolean): string | null {
  const url = parseUrl(raw);
  if (!url) return "Enter the server's address, like http://localhost:11434/v1.";
  if (url.protocol !== "https:" && url.protocol !== "http:") return "The server address must start with http:// or https://.";
  if (url.username || url.password) return "Put the key in the key field, not in the address.";
  if (url.protocol === "http:" && hasKey && !isLoopback(url.hostname)) return `Use https to send a key to ${url.hostname}.`;
  return null;
}

function base(provider: Provider): string {
  const raw = provider.kind === "custom-api" ? provider.baseUrl : KINDS[provider.kind].baseUrl;
  return raw.trim().replace(/\/+$/, "");
}

function modelOf(provider: Provider): string {
  const typed = provider.model.trim() || KINDS[provider.kind].defaultModel;
  const model = provider.kind === "gemini-api" ? typed.replace(/^models\//, "") : typed;
  if (!model) throw new ProviderError(`Enter a model name for ${provider.name}.`);
  if (/[\s/?#]/.test(model) && provider.kind === "gemini-api") throw new ProviderError("A Gemini model name has no spaces or slashes.");
  return model;
}

function keyOf(provider: Provider, key: string | null): string {
  const trimmed = (key ?? "").trim();
  if (!trimmed && KINDS[provider.kind].keyRequired) throw new ProviderError(`Add an API key for ${provider.name} first.`);
  return trimmed;
}

function checkedBase(provider: Provider, key: string): string {
  if (provider.kind === "custom-api") {
    const problem = baseUrlProblem(provider.baseUrl, key !== "");
    if (problem) throw new ProviderError(problem);
  }
  return base(provider);
}

export function apiRequest(provider: Provider, key: string | null, system: string, prompt: string): HttpRequest {
  const secret = keyOf(provider, key);
  const root = checkedBase(provider, secret);
  const model = modelOf(provider);
  const json = { "content-type": "application/json" };
  switch (provider.kind) {
    case "anthropic":
      return {
        url: `${root}/messages`,
        method: "POST",
        headers: { ...json, "x-api-key": secret, "anthropic-version": ANTHROPIC_VERSION },
        body: JSON.stringify({ model, max_tokens: MAX_OUTPUT_TOKENS, stream: true, system, messages: [{ role: "user", content: prompt }] }),
      };
    case "gemini-api":
      return {
        url: `${root}/models/${encodeURIComponent(model)}:streamGenerateContent?alt=sse`,
        method: "POST",
        headers: { ...json, "x-goog-api-key": secret },
        body: JSON.stringify({
          systemInstruction: { parts: [{ text: system }] },
          contents: [{ role: "user", parts: [{ text: prompt }] }],
        }),
      };
    case "openai":
    case "openrouter":
    case "custom-api":
      return {
        url: `${root}/chat/completions`,
        method: "POST",
        headers: secret ? { ...json, authorization: `Bearer ${secret}` } : json,
        body: JSON.stringify({ model, stream: true, messages: [{ role: "system", content: system }, { role: "user", content: prompt }] }),
      };
    default:
      throw new ProviderError(`${provider.name} isn't an API provider.`);
  }
}

export function testRequest(provider: Provider, key: string | null): HttpRequest {
  const secret = keyOf(provider, key);
  const root = checkedBase(provider, secret);
  switch (provider.kind) {
    case "anthropic":
      return { url: `${root}/models?limit=1`, method: "GET", headers: { "x-api-key": secret, "anthropic-version": ANTHROPIC_VERSION } };
    case "gemini-api":
      return { url: `${root}/models?pageSize=1`, method: "GET", headers: { "x-goog-api-key": secret } };
    case "openrouter":
      return { url: `${root}/key`, method: "GET", headers: { authorization: `Bearer ${secret}` } };
    case "openai":
    case "custom-api":
      return { url: `${root}/models`, method: "GET", headers: secret ? { authorization: `Bearer ${secret}` } : {} };
    default:
      throw new ProviderError(`${provider.name} isn't an API provider.`);
  }
}

function parsedBody(body: string): unknown {
  try {
    return JSON.parse(body);
  } catch {
    return null;
  }
}

function errorMessage(body: unknown, raw: string): string {
  const fields = fieldsOf(body);
  const error = fields.error;
  const message =
    textOf(fieldsOf(error).message) ?? textOf(error) ?? textOf(fields.message) ?? textOf(fields.detail) ?? raw.trim().slice(0, 300);
  return message.replace(/[\u0000-\u001f\u007f]+/g, " ").slice(0, 500);
}

export function statusProblem(provider: Provider, status: number, body: string): string | null {
  if (status >= 200 && status < 300) return null;
  const said = errorMessage(parsedBody(body), body);
  const detail = said ? `: ${said}` : ".";
  if (status === 401 || status === 403) return `${provider.name} refused the key (${status})${detail}`;
  if (status === 404) return `${provider.name} couldn't find that model or address (404)${detail}`;
  if (status === 429) return `${provider.name} is rate limiting or out of credit (429)${detail}`;
  if (status === 529 || status === 503) return `${provider.name} is overloaded right now (${status})${detail}`;
  return `${provider.name} answered ${status}${detail}`;
}

export function sseEvents(body: string): unknown[] {
  const events: unknown[] = [];
  for (const line of body.split(/\r?\n/)) {
    if (!line.startsWith("data:")) continue;
    const data = line.slice(5).trim();
    if (!data || data === "[DONE]") continue;
    try {
      events.push(JSON.parse(data));
    } catch {}
  }
  return events;
}

type Collected = { text: string; stop: string; refusal: string };

function collectAnthropic(provider: Provider, events: { [key: string]: unknown }[]): Collected {
  const out: Collected = { text: "", stop: "", refusal: "" };
  for (const event of events) {
    if (event.type === "error" || event.error) throw new ProviderError(`${provider.name} reported an error: ${errorMessage(event, "")}`);
    if (event.type === "content_block_delta") {
      const delta = fieldsOf(event.delta);
      if (delta.type === "text_delta") out.text += textOf(delta.text) ?? "";
    } else if (event.type === "message_delta") {
      out.stop = textOf(fieldsOf(event.delta).stop_reason) ?? out.stop;
    } else if (Array.isArray(event.content)) {
      out.text += event.content
        .map(fieldsOf)
        .filter((part) => part.type === "text")
        .map((part) => textOf(part.text) ?? "")
        .join("");
      out.stop = textOf(event.stop_reason) ?? out.stop;
    }
  }
  return out;
}

function collectGemini(provider: Provider, events: { [key: string]: unknown }[]): Collected {
  const out: Collected = { text: "", stop: "", refusal: "" };
  for (const event of events) {
    if (event.error) throw new ProviderError(`${provider.name} reported an error: ${errorMessage(event, "")}`);
    const blocked = textOf(fieldsOf(event.promptFeedback).blockReason);
    if (blocked) throw new ProviderError(`${provider.name} blocked the request (${blocked}).`);
    const candidate = fieldsOf(Array.isArray(event.candidates) ? event.candidates[0] : null);
    const parts = fieldsOf(candidate.content).parts;
    if (Array.isArray(parts)) {
      out.text += parts
        .map(fieldsOf)
        .filter((part) => part.thought !== true)
        .map((part) => textOf(part.text) ?? "")
        .join("");
    }
    out.stop = textOf(candidate.finishReason) ?? out.stop;
  }
  return out;
}

function collectChat(provider: Provider, events: { [key: string]: unknown }[]): Collected {
  const out: Collected = { text: "", stop: "", refusal: "" };
  for (const event of events) {
    if (event.error) throw new ProviderError(`${provider.name} reported an error: ${errorMessage(event, "")}`);
    const choice = fieldsOf(Array.isArray(event.choices) ? event.choices[0] : null);
    const message = fieldsOf(choice.delta ?? choice.message);
    const content = message.content;
    if (typeof content === "string") out.text += content;
    else if (Array.isArray(content)) out.text += content.map(fieldsOf).map((part) => textOf(part.text) ?? "").join("");
    out.refusal += textOf(message.refusal) ?? "";
    out.stop = textOf(choice.finish_reason) ?? out.stop;
  }
  return out;
}

export function apiAnswer(provider: Provider, status: number, body: string): string {
  const problem = statusProblem(provider, status, body);
  if (problem) throw new ProviderError(problem);
  const trimmed = body.trim();
  const whole = trimmed.startsWith("{") || trimmed.startsWith("[") ? parsedBody(trimmed) : null;
  const raw = whole === null ? sseEvents(body) : Array.isArray(whole) ? whole : [whole];
  if (raw.length === 0) throw new ProviderError(`${provider.name} sent an answer Agent couldn't read.`);
  const events = raw.map(fieldsOf);
  const collected =
    provider.kind === "anthropic" ? collectAnthropic(provider, events) : provider.kind === "gemini-api" ? collectGemini(provider, events) : collectChat(provider, events);
  const cut = ["max_tokens", "MAX_TOKENS", "length"].includes(collected.stop);
  if (cut) throw new ProviderError(`${provider.name}'s answer was cut off at its length limit. Ask for something smaller.`);
  if (collected.stop === "refusal") throw new ProviderError(`${provider.name} declined this request.`);
  if (!collected.text.trim()) {
    if (collected.refusal) throw new ProviderError(`${provider.name} declined: ${collected.refusal.slice(0, 300)}`);
    const reason = collected.stop && !["stop", "end_turn", "STOP"].includes(collected.stop) ? ` (${collected.stop})` : "";
    throw new ProviderError(`${provider.name} sent an empty answer${reason}.`);
  }
  return collected.text;
}

export function testAnswer(provider: Provider, status: number, body: string): string {
  const problem = statusProblem(provider, status, body);
  if (problem) throw new ProviderError(problem);
  return provider.kind === "custom-api" ? `Connected to ${base(provider)}.` : `Connected. The key works.`;
}

export function redact(text: string, secret: string | null): string {
  const key = (secret ?? "").trim();
  if (key.length < 6) return text;
  return text.split(key).join("[key]");
}
