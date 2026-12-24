import type { Host, Maker } from "../maker.ts";
import type { Session } from "../cli.ts";
import { Cancel, Cancelled, Leases } from "../session.ts";
import { programOf } from "../providers.ts";
import type { Provider } from "../providers.ts";
import { joinPath, siteOf } from "../targets.ts";
import { madeBundle, withoutBundle } from "../protocol.ts";
import { parseLine, allowReply, denyReply, userMessage } from "./stream.ts";
import type { AgentEvent } from "./stream.ts";
import { ACT_TOOL, launchArgs } from "./launch.ts";
import { RefBook } from "./refs.ts";
import { judgeTool } from "./gate.ts";
import type { Card } from "./gate.ts";
import { contextLine, stepDetail, stepLabel } from "./steps.ts";
import { agentPrompt } from "./prompt.ts";
import { PROBLEMS, failed, preflight, signedOut } from "./preflight.ts";
import type { Problem } from "./preflight.ts";
import { Conversations, titleOf } from "./conversations.ts";
import type { Summary } from "./conversations.ts";

export type { Problem } from "./preflight.ts";

export const ARDIA_COMMAND_KEY = "ardiaCommand";
export const NOT_AN_AGENT = "This provider can't act in the browser or remember the chat yet.";
export const OWNER_SAID_NO = "The owner said no. Don't try another way; tell them what you would have done.";
export const OWNER_STOPPED = "The owner stopped the Agent.";
export const FRESH_SESSION = "The earlier chat couldn't be resumed, so this is a fresh session.";
const SESSION_GONE = /no conversation found/i;

export type StepState = "running" | "done" | "denied" | "failed";
export type Step = { id: string; label: string; detail: string; state: StepState };
export type Turn = { role: "you" | "agent"; text: string; steps: Step[]; resultId: string | null; note: string | null };
export type Pending = { requestId: string; card: Card };
export type AgentView = {
  ready: boolean;
  conversation: string | null;
  conversations: Summary[];
  turns: Turn[];
  pending: Pending | null;
  busy: boolean;
  problem: Problem | null;
  provider: Provider | null;
};

type Call = { command: string; args: string[]; step: string; denied: boolean };
type Tab = { url: string; title: string; private?: boolean } | null;
type Attempt = { final: { ok: boolean; text: string } | null; broken: Problem | null; started: boolean; texts: string[]; stderr: string; code: number | null };

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function newSessionId(random: () => number = Math.random): string {
  const hex = Array.from({ length: 32 }, () => Math.floor(random() * 16).toString(16));
  hex[12] = "4";
  hex[16] = "89ab"[Math.floor(random() * 4)]!;
  const text = hex.join("");
  return `${text.slice(0, 8)}-${text.slice(8, 12)}-${text.slice(12, 16)}-${text.slice(16, 20)}-${text.slice(20)}`;
}

function commandList(value: unknown): string[] | null {
  if (!Array.isArray(value) || value.length === 0 || value.length > 16) return null;
  return value.every((part) => typeof part === "string" && part.length > 0 && part.length <= 4096) ? (value as string[]) : null;
}

export class Agent {
  view: AgentView = { ready: false, conversation: null, conversations: [], turns: [], pending: null, busy: false, problem: null, provider: null };
  leases = new Leases();
  ardia: string[] = ["ardia"];
  private host: Host;
  private maker: Maker;
  private refs = new RefBook();
  private session: string | null = null;
  private resumable = false;
  private cancel: Cancel | null = null;
  private live: Session | null = null;
  private decide: ((yes: boolean) => void) | null = null;
  private calls = new Map<string, Call>();
  private made = 0;
  private store: Conversations;
  private title = "";

  constructor(host: Host, maker: Maker) {
    this.host = host;
    this.maker = maker;
    this.store = new Conversations(host.kv, host.files, host.now);
  }

  protected changed(patch: Partial<AgentView> = {}): void {
    this.view = { ...this.view, ...patch };
    this.leases.notify(this.host.now());
  }

  attach(listener: () => void): number {
    return this.leases.attach(listener, this.host.now());
  }

  beat(lease: number): void {
    this.leases.beat(lease, this.host.now());
  }

  async start(): Promise<void> {
    const stored = commandList(await this.host.kv.get(ARDIA_COMMAND_KEY).catch(() => null));
    if (stored) this.ardia = stored;
    const conversations = await this.store.list().catch(() => []);
    this.changed({ ready: true, conversations });
  }

  conversations(): Summary[] {
    return this.view.conversations;
  }

  async reopen(id: string): Promise<boolean> {
    if (this.view.busy) return false;
    const opened = await this.store.open(id).catch(() => null);
    if (!opened || this.view.busy) return false;
    this.session = opened.summary.session;
    this.resumable = opened.summary.started;
    this.title = opened.summary.title;
    this.refs = new RefBook();
    this.changed({ conversation: opened.summary.id, turns: opened.turns, problem: null, pending: null });
    return true;
  }

  async forget(id: string): Promise<void> {
    if (this.view.busy && this.view.conversation === id) return;
    await this.store.remove(id).catch(() => {});
    const conversations = this.view.conversations.filter((each) => each.id !== id);
    if (this.view.conversation === id) {
      this.session = null;
      this.resumable = false;
      this.title = "";
      this.refs = new RefBook();
      this.changed({ conversations, conversation: null, turns: [], problem: null, pending: null });
    } else {
      this.changed({ conversations });
    }
  }

  private async remember(): Promise<void> {
    const id = this.view.conversation;
    if (!id || !this.view.turns.length) return;
    const summary: Summary = { id, session: this.session ?? id, title: this.title, updatedAt: 0, started: this.resumable };
    try {
      const saved = await this.store.save(summary, this.view.turns);
      if (this.view.conversation !== id && !this.view.conversations.some((each) => each.id === id)) return;
      this.changed({ conversations: [saved, ...this.view.conversations.filter((each) => each.id !== id)] });
    } catch {}
  }

  provider(): Provider | null {
    const view = this.maker.view;
    return view.providers.find((provider) => provider.id === view.selected) ?? null;
  }

  newConversation(): void {
    if (this.view.busy) return;
    this.session = null;
    this.resumable = false;
    this.title = "";
    this.refs = new RefBook();
    this.changed({ conversation: null, turns: [], problem: null, pending: null });
  }

  dismissProblem(): void {
    this.changed({ problem: null });
  }

  private updateAgentTurn(update: (turn: Turn) => Turn): void {
    const turns = [...this.view.turns];
    const last = turns.at(-1);
    if (!last || last.role !== "agent") return;
    turns[turns.length - 1] = update(last);
    this.changed({ turns });
  }

  private updateStep(id: string, update: (step: Step) => Step): void {
    this.updateAgentTurn((turn) => ({ ...turn, steps: turn.steps.map((step) => (step.id === id ? update(step) : step)) }));
  }

  private dropEmptyAgentTurn(): void {
    const last = this.view.turns.at(-1);
    if (last && last.role === "agent" && !last.text && !last.steps.length && !last.resultId) this.changed({ turns: this.view.turns.slice(0, -1) });
  }

  async send(text: string): Promise<void> {
    const request = text.trim();
    if (!request || this.view.busy) return;
    const provider = this.provider();
    if (!provider) {
      this.changed({ problem: failed("Add a provider first, under Providers.") });
      return;
    }
    const tab = this.host.activeTab() as Tab;
    const you: Turn = { role: "you", text: request, steps: [], resultId: null, note: null };
    const reply: Turn = { role: "agent", text: "", steps: [], resultId: null, note: null };
    const cancel = new Cancel();
    this.cancel = cancel;
    let conversation = this.view.conversation;
    if (!conversation) {
      this.session = newSessionId(this.host.random);
      this.resumable = false;
      this.title = titleOf(request);
      conversation = this.session;
    }
    this.changed({ busy: true, problem: null, pending: null, provider, conversation, turns: [...this.view.turns, you, reply] });
    try {
      if (provider.kind === "claude") await this.browse(provider, request, tab, cancel);
      else await this.answerOnce(request, tab, cancel);
    } catch (error) {
      if (error instanceof Cancelled) {
        this.settleSteps();
        this.updateAgentTurn((turn) => ({ ...turn, note: "Stopped." }));
      } else {
        this.changed({ problem: failed(messageOf(error)) });
      }
    } finally {
      if (this.cancel === cancel) this.cancel = null;
      this.live = null;
      this.decide = null;
      this.calls.clear();
      this.dropEmptyAgentTurn();
      this.changed({ busy: false, pending: null });
      await this.remember();
    }
  }

  private settleSteps(): void {
    this.updateAgentTurn((turn) => ({ ...turn, steps: turn.steps.map((step) => (step.state === "running" ? { ...step, state: "failed" } : step)) }));
  }

  private context(tab: Tab): string | null {
    return contextLine(tab ? { url: tab.url, title: tab.title, private: tab.private === true } : null);
  }

  private site(tab: Tab): string {
    return this.refs.site() ?? siteOf(tab?.url ?? "") ?? "this page";
  }

  private async answerOnce(request: string, tab: Tab, cancel: Cancel): Promise<void> {
    const context = this.context(tab);
    const answer = await this.maker.answer(agentPrompt(false), context ? `${context}\n\n${request}` : request, cancel);
    await this.finish(answer, siteOf(tab?.url ?? ""));
    this.updateAgentTurn((turn) => ({ ...turn, note: NOT_AN_AGENT }));
  }

  private async browse(provider: Provider, request: string, tab: Tab, cancel: Cancel): Promise<void> {
    const paths = this.host.fs.paths();
    const problem = await preflight(this.host.processes, provider, this.ardia, paths.dataDir);
    cancel.check();
    if (problem) {
      this.changed({ problem });
      return;
    }
    if (!this.session) {
      this.session = newSessionId(this.host.random);
      this.resumable = false;
    }
    if (tab && !tab.private) this.refs.startAt(tab.url);
    const work = joinPath(paths.storageDir, "work");
    await this.host.fs.mkdir(work, { recursive: true });
    cancel.check();
    let attempt = await this.attempt(provider, request, tab, cancel, work, paths.dataDir);
    if (attempt.broken) {
      this.changed({ problem: attempt.broken });
      return;
    }
    if (!attempt.final && !attempt.started && this.resumable && SESSION_GONE.test(attempt.stderr)) {
      this.session = newSessionId(this.host.random);
      this.resumable = false;
      this.updateAgentTurn((turn) => ({ ...turn, note: FRESH_SESSION }));
      cancel.check();
      attempt = await this.attempt(provider, request, tab, cancel, work, paths.dataDir);
      if (attempt.broken) {
        this.changed({ problem: attempt.broken });
        return;
      }
    }
    const ended = attempt.final;
    if (!ended) {
      const said = attempt.stderr.trim().split("\n")[0] ?? "";
      this.changed({ problem: signedOut(attempt.stderr) ? PROBLEMS.signedOut : failed(said || `Claude Code stopped (code ${attempt.code}) without an answer.`) });
      return;
    }
    if (!ended.ok) {
      this.changed({ problem: signedOut(ended.text) ? PROBLEMS.signedOut : failed(ended.text || "Claude Code couldn't finish this turn.") });
      return;
    }
    await this.finish(ended.text || attempt.texts.at(-1) || "", this.site(tab));
  }

  private async attempt(provider: Provider, request: string, tab: Tab, cancel: Cancel, work: string, dataDir: string): Promise<Attempt> {
    const [command = "claude", ...prefix] = programOf(provider);
    const args = [
      ...prefix,
      ...launchArgs({ session: this.session!, resume: this.resumable, model: provider.model, dataDir, system: agentPrompt(true), ardia: this.ardia }),
    ];
    const attempt: Attempt = { final: null, broken: null, started: false, texts: [], stderr: "", code: null };
    const live = await this.host.processes.open({ command, args, stdin: null, cwd: work, env: { NO_COLOR: "1", TERM: "dumb" } }, cancel, (line) => {
      for (const event of parseLine(line)) {
        if (event.kind === "init") {
          attempt.started = true;
          this.resumable = true;
          if (event.ardia === "failed" || event.ardia === "missing") {
            attempt.broken = PROBLEMS.mcpFailed;
            cancel.cancel(PROBLEMS.mcpFailed.text);
          }
        } else if (event.kind === "text") {
          attempt.texts.push(event.text);
        } else if (event.kind === "result") {
          attempt.final = { ok: event.ok, text: event.text };
          this.live?.closeStdin();
        } else {
          this.hear(event, tab);
        }
      }
    });
    this.live = live;
    const context = this.context(tab);
    await live.write(userMessage(context ? `${context}\n\n${request}` : request)).catch(() => false);
    try {
      const exit = await live.done;
      attempt.stderr = exit.stderr;
      attempt.code = exit.code;
    } catch (error) {
      if (attempt.broken) return attempt;
      throw error;
    } finally {
      this.live = null;
    }
    return attempt;
  }

  private hear(event: AgentEvent, tab: Tab): void {
    const live = this.live;
    if (event.kind === "tool") {
      const input = (event.input ?? {}) as { command?: unknown; args?: unknown };
      const command = typeof input.command === "string" ? input.command : "";
      const args = Array.isArray(input.args) ? input.args.filter((arg): arg is string => typeof arg === "string") : [];
      const label = event.name === ACT_TOOL ? stepLabel(command, args, this.refs) : `Asked for ${event.name}`;
      this.calls.set(event.id, { command, args, step: event.id, denied: false });
      const step: Step = { id: event.id, label, detail: stepDetail(command, args, ""), state: "running" };
      this.updateAgentTurn((turn) => ({ ...turn, steps: [...turn.steps, step] }));
      return;
    }
    if (event.kind === "ask") {
      if (!live) return;
      const stepId = event.toolUseId ?? [...this.calls.values()].at(-1)?.step ?? null;
      const verdict = judgeTool(event.toolName, event.input, this.refs, this.site(tab));
      const deny = (message: string) => {
        void live.write(denyReply(event.requestId, message));
        if (stepId) {
          const call = this.calls.get(stepId);
          if (call) call.denied = true;
          this.updateStep(stepId, (step) => ({ ...step, state: "denied", detail: `${step.detail}\n\n${message}` }));
        }
      };
      if (verdict.kind === "allow") {
        void live.write(allowReply(event.requestId, event.input));
        return;
      }
      if (verdict.kind === "deny") {
        deny(verdict.reason);
        return;
      }
      this.decide = (yes) => {
        this.decide = null;
        this.changed({ pending: null });
        if (yes) void live.write(allowReply(event.requestId, event.input));
        else deny(OWNER_SAID_NO);
      };
      this.changed({ pending: { requestId: event.requestId, card: verdict.card } });
      return;
    }
    if (event.kind === "toolResult") {
      const call = this.calls.get(event.id);
      if (!call) return;
      if (call.denied) return;
      this.updateStep(call.step, (step) => ({ ...step, state: event.isError ? "failed" : "done", detail: stepDetail(call.command, call.args, event.text) }));
      if (!event.isError) {
        this.refs.noteAction(call.command, call.args);
        this.refs.learnFrom(call.command, call.args, event.text);
      }
    }
  }

  answer(yes: boolean): void {
    this.decide?.(yes);
  }

  stop(): boolean {
    const cancel = this.cancel;
    if (!cancel || cancel.cancelled) return false;
    const pending = this.view.pending;
    if (pending && this.decide) {
      this.decide = null;
      const stepId = [...this.calls.values()].at(-1)?.step;
      if (stepId) {
        const call = this.calls.get(stepId);
        if (call) call.denied = true;
        this.updateStep(stepId, (step) => ({ ...step, state: "denied" }));
      }
      void this.live?.write(denyReply(pending.requestId, OWNER_STOPPED));
    }
    this.changed({ pending: null });
    cancel.cancel("Stopped.");
    return true;
  }

  private async finish(answer: string, site: string | null): Promise<void> {
    const made = madeBundle(answer);
    const text = made ? withoutBundle(answer) : answer.trim();
    let resultId: string | null = null;
    if (made) {
      this.made += 1;
      const id = `made-${this.made}`;
      const result = await this.maker.showResult(made, made.target, made.target === "boost" ? site : null, id);
      if (result) resultId = id;
    }
    this.updateAgentTurn((turn) => ({ ...turn, text, resultId }));
  }
}
