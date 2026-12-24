import { Cancelled } from "./session.ts";
import type { Cancel } from "./session.ts";
import { raceCancel } from "./http.ts";

export type SpawnOptions = { cwd?: string; env?: Record<string, string> };
export type ProcessApi = {
  spawn: (command: string, args: string[], options: SpawnOptions) => Promise<{ id: number; pid?: number }>;
  write: (id: number, data: string) => Promise<unknown>;
  closeStdin: (id: number) => unknown;
  kill: (id: number, signal: "term" | "kill") => Promise<unknown>;
};
export type Output = { id: number; stream: "stdout" | "stderr"; data: string };
export type Exited = { id: number; code: number | null; signal: number | null };
export type RunResult = { code: number | null; signal: number | null; stdout: string; stderr: string };
export type RunPlan = { command: string; args: string[]; stdin: string | null; cwd?: string; env?: Record<string, string> };

export type Session = { write: (text: string) => Promise<unknown>; closeStdin: () => void; done: Promise<RunResult> };

export const MAX_STDOUT_CHARS = 16 * 1024 * 1024;
export const MAX_STDERR_CHARS = 8192;
const MAX_EARLY = 4096;

type Running = {
  stdout: string;
  stderr: string;
  received: number;
  onData: ((data: string) => void) | null;
  overflow: boolean;
  progress: (received: number) => void;
  done: (result: RunResult) => void;
  fail: (error: Error) => void;
};

type Early = { kind: "output"; event: Output } | { kind: "exit"; event: Exited };

export function tail(text: string, chunk: string, limit: number): string {
  const next = text + chunk;
  return next.length > limit ? next.slice(next.length - limit) : next;
}

export class ProcessHub {
  private api: ProcessApi;
  private running = new Map<number, Running>();
  private pending = 0;
  private early: Early[] = [];

  constructor(api: ProcessApi) {
    this.api = api;
  }

  output(event: Output): void {
    const run = this.running.get(event.id);
    if (run) this.hear(event.id, run, event);
    else if (this.pending > 0 && this.early.length < MAX_EARLY) this.early.push({ kind: "output", event });
  }

  exit(event: Exited): void {
    const run = this.running.get(event.id);
    if (run) this.finish(event.id, run, event);
    else if (this.pending > 0 && this.early.length < MAX_EARLY) this.early.push({ kind: "exit", event });
  }

  private hear(id: number, run: Running, event: Output): void {
    if (event.stream === "stderr") {
      run.stderr = tail(run.stderr, event.data, MAX_STDERR_CHARS);
      return;
    }
    if (run.overflow) return;
    run.received += event.data.length;
    if (run.received > MAX_STDOUT_CHARS) {
      run.overflow = true;
      this.running.delete(id);
      this.api.kill(id, "kill").catch(() => {});
      run.fail(new Error("The program printed over 16 MB, so the Agent stopped it."));
      return;
    }
    if (run.onData) run.onData(event.data);
    else run.stdout += event.data;
    run.progress(run.received);
  }

  private finish(id: number, run: Running, event: Exited): void {
    this.running.delete(id);
    run.done({ code: event.code, signal: event.signal, stdout: run.stdout, stderr: run.stderr });
  }

  private settled(): void {
    this.pending -= 1;
    if (this.pending === 0) this.early = [];
  }

  async run(plan: RunPlan, cancel: Cancel, progress: (received: number) => void = () => {}): Promise<RunResult> {
    const { id, backlog } = await this.started(plan, cancel);
    return new Promise<RunResult>((resolve, reject) => {
      let finished = false;
      let off = () => {};
      const end = (finish: () => void) => {
        if (finished) return;
        finished = true;
        off();
        finish();
      };
      const run: Running = {
        stdout: "",
        stderr: "",
        received: 0,
        onData: null,
        overflow: false,
        progress,
        done: (result) => end(() => resolve(result)),
        fail: (error) => end(() => reject(error)),
      };
      this.running.set(id, run);
      off = cancel.onCancel(() => {
        this.running.delete(id);
        this.api.kill(id, "term").catch(() => {});
        end(() => reject(new Cancelled(cancel.reason)));
      });
      if (plan.stdin !== null) {
        this.api.write(id, plan.stdin).then(
          () => {
            try {
              this.api.closeStdin(id);
            } catch {}
          },
          () => {
            try {
              this.api.closeStdin(id);
            } catch {}
          },
        );
      } else {
        try {
          this.api.closeStdin(id);
        } catch {}
      }
      for (const item of backlog) {
        const live = this.running.get(id);
        if (!live) break;
        if (item.kind === "output") this.hear(id, live, item.event);
        else this.finish(id, live, item.event);
      }
    });
  }

  private async started(plan: RunPlan, cancel: Cancel): Promise<{ id: number; backlog: Early[] }> {
    cancel.check();
    this.pending += 1;
    const options: SpawnOptions = {};
    if (plan.cwd) options.cwd = plan.cwd;
    if (plan.env) options.env = plan.env;
    const spawning = this.api.spawn(plan.command, plan.args, options);
    let started: { id: number };
    try {
      started = await raceCancel(spawning, cancel);
    } catch (error) {
      this.settled();
      if (error instanceof Cancelled) {
        spawning.then(
          (late) => {
            this.api.kill(late.id, "kill").catch(() => {});
          },
          () => {},
        );
      }
      throw error;
    }
    const id = started.id;
    const backlog = this.early.filter((item) => item.event.id === id);
    this.early = this.early.filter((item) => item.event.id !== id);
    this.settled();
    return { id, backlog };
  }

  async open(plan: RunPlan, cancel: Cancel, onLine: (line: string) => void): Promise<Session> {
    const { id, backlog } = await this.started(plan, cancel);
    let partial = "";
    const deliver = (line: string) => {
      const clean = line.endsWith("\r") ? line.slice(0, -1) : line;
      if (!clean) return;
      try {
        onLine(clean);
      } catch {}
    };
    let finished = false;
    let off = () => {};
    let resolveDone: (result: RunResult) => void = () => {};
    let rejectDone: (error: Error) => void = () => {};
    const done = new Promise<RunResult>((resolve, reject) => {
      resolveDone = resolve;
      rejectDone = reject;
    });
    done.catch(() => {});
    const end = (finish: () => void) => {
      if (finished) return;
      finished = true;
      off();
      finish();
    };
    const run: Running = {
      stdout: "",
      stderr: "",
      received: 0,
      onData: (data) => {
        const lines = (partial + data).split("\n");
        partial = lines.pop() ?? "";
        for (const line of lines) deliver(line);
      },
      overflow: false,
      progress: () => {},
      done: (result) =>
        end(() => {
          if (partial) deliver(partial);
          partial = "";
          resolveDone(result);
        }),
      fail: (error) => end(() => rejectDone(error)),
    };
    this.running.set(id, run);
    off = cancel.onCancel(() => {
      this.running.delete(id);
      this.api.kill(id, "term").catch(() => {});
      end(() => rejectDone(new Cancelled(cancel.reason)));
    });
    if (plan.stdin !== null) this.api.write(id, plan.stdin).catch(() => {});
    for (const item of backlog) {
      const live = this.running.get(id);
      if (!live) break;
      if (item.kind === "output") this.hear(id, live, item.event);
      else this.finish(id, live, item.event);
    }
    return {
      write: (text) => (finished ? Promise.resolve(false) : this.api.write(id, text)),
      closeStdin: () => {
        try {
          this.api.closeStdin(id);
        } catch {}
      },
      done,
    };
  }
}
