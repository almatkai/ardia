import { Cancelled } from "./session.ts";
import type { Cancel } from "./session.ts";
import type { HttpRequest } from "./providers.ts";

export type FetchInit = { method: string; headers: Record<string, string>; body?: string; timeoutMs: number; stream: true };
export type Opened = { id?: number; status: number; headers: Record<string, string>; body?: string };
export type NetApi = {
  fetch: (url: string, init: FetchInit) => Promise<Opened>;
  close: (id: number) => boolean;
};
export type Chunk = { id: number; data: string };
export type Ended = { id: number; error: string | null };
export type HttpReply = { status: number; body: string };

export const MAX_REPLY_CHARS = 16 * 1024 * 1024;
const MAX_EARLY = 4096;

type Open = {
  status: number;
  body: string;
  progress: (received: number) => void;
  resolve: (reply: HttpReply) => void;
  reject: (error: Error) => void;
};

type Early = { kind: "chunk"; event: Chunk } | { kind: "end"; event: Ended };

export function raceCancel<T>(promise: Promise<T>, cancel: Cancel): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const off = cancel.onCancel(() => reject(new Cancelled(cancel.reason)));
    promise.then(
      (value) => {
        off();
        resolve(value);
      },
      (error: unknown) => {
        off();
        reject(error);
      },
    );
  });
}

export class NetHub {
  private api: NetApi;
  private open = new Map<number, Open>();
  private pending = 0;
  private early: Early[] = [];

  constructor(api: NetApi) {
    this.api = api;
  }

  chunk(event: Chunk): void {
    const open = this.open.get(event.id);
    if (open) this.take(event.id, open, event.data);
    else this.remember({ kind: "chunk", event });
  }

  end(event: Ended): void {
    const open = this.open.get(event.id);
    if (open) this.finish(event.id, open, event.error);
    else this.remember({ kind: "end", event });
  }

  private remember(item: Early): void {
    if (this.pending === 0 || this.early.length >= MAX_EARLY) return;
    this.early.push(item);
  }

  private take(id: number, open: Open, data: string): void {
    open.body += data;
    if (open.body.length > MAX_REPLY_CHARS) {
      this.open.delete(id);
      this.api.close(id);
      open.reject(new Error("The answer is over 16 MB."));
      return;
    }
    open.progress(open.body.length);
  }

  private finish(id: number, open: Open, error: string | null): void {
    this.open.delete(id);
    if (error) open.reject(new Error(error));
    else open.resolve({ status: open.status, body: open.body });
  }

  private settled(): void {
    this.pending -= 1;
    if (this.pending === 0) this.early = [];
  }

  async request(
    request: HttpRequest,
    timeoutMs: number,
    cancel: Cancel,
    progress: (received: number) => void = () => {},
  ): Promise<HttpReply> {
    cancel.check();
    this.pending += 1;
    const opening = this.api.fetch(request.url, {
      method: request.method,
      headers: request.headers,
      ...(request.body === undefined ? {} : { body: request.body }),
      timeoutMs,
      stream: true,
    });
    let opened: Opened;
    try {
      opened = await raceCancel(opening, cancel);
    } catch (error) {
      this.settled();
      if (error instanceof Cancelled) {
        opening.then(
          (late) => {
            if (typeof late.id === "number") this.api.close(late.id);
          },
          () => {},
        );
      }
      throw error;
    }
    const id = opened.id;
    const backlog = this.early.filter((item) => item.event.id === id);
    this.early = this.early.filter((item) => item.event.id !== id);
    this.settled();
    if (typeof id !== "number") return { status: opened.status, body: opened.body ?? "" };
    return new Promise<HttpReply>((resolve, reject) => {
      let finished = false;
      let off = () => {};
      const done = (finish: () => void) => {
        if (finished) return;
        finished = true;
        off();
        finish();
      };
      const open: Open = {
        status: opened.status,
        body: "",
        progress,
        resolve: (reply) => done(() => resolve(reply)),
        reject: (error) => done(() => reject(error)),
      };
      this.open.set(id, open);
      off = cancel.onCancel(() => {
        if (!this.open.has(id)) return;
        this.open.delete(id);
        this.api.close(id);
        done(() => reject(new Cancelled(cancel.reason)));
      });
      for (const item of backlog) {
        const live = this.open.get(id);
        if (!live) break;
        if (item.kind === "chunk") this.take(id, live, item.event.data);
        else this.finish(id, live, item.event.error);
      }
    });
  }
}
