export type ArdiaStatus = "connected" | "pending" | "failed" | "missing";

export type AgentEvent =
  | { kind: "init"; sessionId: string; ardia: ArdiaStatus }
  | { kind: "text"; text: string }
  | { kind: "tool"; id: string; name: string; input: unknown }
  | { kind: "toolResult"; id: string; text: string; isError: boolean }
  | { kind: "ask"; requestId: string; toolName: string; input: unknown; toolUseId?: string }
  | { kind: "result"; ok: boolean; text: string; sessionId: string }
  | { kind: "noise" };

type Fields = { [key: string]: unknown };

const NOISE: AgentEvent[] = [{ kind: "noise" }];

function record(value: unknown): Fields | null {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Fields) : null;
}

function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

function blocks(message: unknown): Fields[] {
  const content = record(message)?.content;
  return Array.isArray(content) ? content.map(record).filter((block): block is Fields => block !== null) : [];
}

function resultText(content: unknown): string {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content
    .map(record)
    .filter((part): part is Fields => part !== null && part.type === "text")
    .map((part) => text(part.text))
    .join("\n");
}

function ardiaStatus(servers: unknown): ArdiaStatus {
  if (!Array.isArray(servers)) return "missing";
  const server = servers.map(record).find((each) => each?.name === "ardia");
  if (!server) return "missing";
  if (server.status === "connected") return "connected";
  if (server.status === "pending") return "pending";
  return "failed";
}

export function parseLine(line: string): AgentEvent[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(line);
  } catch {
    return NOISE;
  }
  const event = record(parsed);
  if (!event) return NOISE;
  switch (event.type) {
    case "system":
      if (event.subtype !== "init") return NOISE;
      return [{ kind: "init", sessionId: text(event.session_id), ardia: ardiaStatus(event.mcp_servers) }];
    case "assistant": {
      const out: AgentEvent[] = [];
      for (const block of blocks(event.message)) {
        if (block.type === "text" && text(block.text)) out.push({ kind: "text", text: text(block.text) });
        if (block.type === "tool_use") out.push({ kind: "tool", id: text(block.id), name: text(block.name), input: block.input ?? null });
      }
      return out.length ? out : NOISE;
    }
    case "user": {
      const out: AgentEvent[] = [];
      for (const block of blocks(event.message)) {
        if (block.type === "tool_result") {
          out.push({ kind: "toolResult", id: text(block.tool_use_id), text: resultText(block.content), isError: block.is_error === true });
        }
      }
      return out.length ? out : NOISE;
    }
    case "result": {
      const ok = event.subtype === "success" && event.is_error !== true;
      const errors = Array.isArray(event.errors) ? event.errors.filter((each): each is string => typeof each === "string") : [];
      return [{ kind: "result", ok, text: text(event.result) || errors.join("\n"), sessionId: text(event.session_id) }];
    }
    case "control_request": {
      const request = record(event.request);
      if (!request || request.subtype !== "can_use_tool") return NOISE;
      const ask: AgentEvent = { kind: "ask", requestId: text(event.request_id), toolName: text(request.tool_name), input: request.input ?? null };
      if (typeof request.tool_use_id === "string") ask.toolUseId = request.tool_use_id;
      return [ask];
    }
    default:
      return NOISE;
  }
}

function line(value: unknown): string {
  return `${JSON.stringify(value)}\n`;
}

export function userMessage(content: string): string {
  return line({ type: "user", message: { role: "user", content: [{ type: "text", text: content }] }, parent_tool_use_id: null, session_id: "" });
}

export function allowReply(requestId: string, input: unknown): string {
  return line({ type: "control_response", response: { subtype: "success", request_id: requestId, response: { behavior: "allow", updatedInput: input } } });
}

export function denyReply(requestId: string, message: string): string {
  return line({ type: "control_response", response: { subtype: "success", request_id: requestId, response: { behavior: "deny", message } } });
}
