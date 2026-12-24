import type { Files, Kv } from "../history.ts";
import type { Step, StepState, Turn } from "./agent.ts";

export const CONVERSATIONS_KEY = "conversations";
export const MAX_CONVERSATIONS = 50;
export const TITLE_CHARS = 60;
export const STORED_DETAIL_CHARS = 2000;

export type Summary = { id: string; session: string; title: string; updatedAt: number; started: boolean };

const ID = /^[A-Za-z0-9-]{1,64}$/;
const STATES: StepState[] = ["running", "done", "denied", "failed"];

function cut(text: string, limit: number): string {
  return text.length > limit ? `${text.slice(0, limit)}…` : text;
}

export function titleOf(request: string): string {
  const line = request.replace(/\s+/g, " ").trim();
  return line.length > TITLE_CHARS ? `${line.slice(0, TITLE_CHARS - 1)}…` : line;
}

function summaryOf(value: unknown): Summary | null {
  if (!value || typeof value !== "object") return null;
  const raw = value as Record<string, unknown>;
  if (typeof raw.id !== "string" || !ID.test(raw.id)) return null;
  if (typeof raw.session !== "string" || !ID.test(raw.session)) return null;
  if (typeof raw.title !== "string" || typeof raw.updatedAt !== "number" || typeof raw.started !== "boolean") return null;
  return { id: raw.id, session: raw.session, title: raw.title.slice(0, TITLE_CHARS), updatedAt: raw.updatedAt, started: raw.started };
}

function stepOf(value: unknown): Step | null {
  if (!value || typeof value !== "object") return null;
  const raw = value as Record<string, unknown>;
  if (typeof raw.id !== "string" || typeof raw.label !== "string" || typeof raw.detail !== "string") return null;
  const state = STATES.includes(raw.state as StepState) ? (raw.state as StepState) : "failed";
  return { id: raw.id, label: raw.label, detail: raw.detail, state: state === "running" ? "failed" : state };
}

function turnOf(value: unknown): Turn | null {
  if (!value || typeof value !== "object") return null;
  const raw = value as Record<string, unknown>;
  if ((raw.role !== "you" && raw.role !== "agent") || typeof raw.text !== "string") return null;
  const steps = Array.isArray(raw.steps) ? raw.steps.map(stepOf).filter((step): step is Step => step !== null) : [];
  return { role: raw.role, text: raw.text, steps, resultId: null, note: typeof raw.note === "string" ? raw.note : null };
}

function fileOf(id: string): string {
  return `chat-${id}.json`;
}

export class Conversations {
  private kv: Kv;
  private files: Files;
  private now: () => number;

  constructor(kv: Kv, files: Files, now: () => number) {
    this.kv = kv;
    this.files = files;
    this.now = now;
  }

  async list(): Promise<Summary[]> {
    const stored = await this.kv.get(CONVERSATIONS_KEY).catch(() => null);
    if (!Array.isArray(stored)) return [];
    const seen = new Set<string>();
    const out: Summary[] = [];
    for (const value of stored) {
      const summary = summaryOf(value);
      if (!summary || seen.has(summary.id)) continue;
      seen.add(summary.id);
      out.push(summary);
      if (out.length >= MAX_CONVERSATIONS) break;
    }
    return out;
  }

  async open(id: string): Promise<{ summary: Summary; turns: Turn[] } | null> {
    if (!ID.test(id)) return null;
    const summary = (await this.list()).find((each) => each.id === id);
    if (!summary) return null;
    const text = await this.files.readFile(fileOf(id)).catch(() => null);
    if (text === null) return null;
    let parsed: unknown;
    try {
      parsed = JSON.parse(text);
    } catch {
      return null;
    }
    const turns = Array.isArray(parsed) ? parsed.map(turnOf).filter((turn): turn is Turn => turn !== null) : [];
    return { summary, turns };
  }

  async save(summary: Summary, turns: Turn[]): Promise<Summary> {
    if (!ID.test(summary.id) || !ID.test(summary.session)) throw new Error("That conversation id isn't valid.");
    const saved: Summary = { ...summary, title: titleOf(summary.title), updatedAt: this.now() };
    const stored = turns.map((turn) => ({
      role: turn.role,
      text: turn.text,
      note: turn.note,
      steps: turn.steps.map((step) => ({ id: step.id, label: step.label, state: step.state, detail: cut(step.detail, STORED_DETAIL_CHARS) })),
    }));
    await this.files.writeFile(fileOf(saved.id), JSON.stringify(stored));
    const next = [saved, ...(await this.list()).filter((each) => each.id !== saved.id)];
    await this.kv.set(CONVERSATIONS_KEY, next.slice(0, MAX_CONVERSATIONS));
    for (const dropped of next.slice(MAX_CONVERSATIONS)) await this.files.removeFile(fileOf(dropped.id)).catch(() => false);
    return saved;
  }

  async remove(id: string): Promise<void> {
    if (!ID.test(id)) return;
    await this.kv.set(CONVERSATIONS_KEY, (await this.list()).filter((each) => each.id !== id));
    await this.files.removeFile(fileOf(id)).catch(() => false);
  }
}
