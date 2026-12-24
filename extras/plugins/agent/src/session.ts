export class Turns {
  token = 0;

  begin(): number {
    this.token += 1;
    return this.token;
  }

  cancel(): void {
    this.token += 1;
  }

  live(token: number): boolean {
    return token === this.token;
  }
}

export class Cancelled extends Error {
  constructor(reason = "Stopped.") {
    super(reason);
    this.name = "Cancelled";
  }
}

export class Cancel {
  cancelled = false;
  reason = "";
  private hooks: (() => void)[] = [];

  onCancel(hook: () => void): () => void {
    if (this.cancelled) {
      hook();
      return () => {};
    }
    this.hooks.push(hook);
    return () => {
      this.hooks = this.hooks.filter((each) => each !== hook);
    };
  }

  cancel(reason = "Stopped."): void {
    if (this.cancelled) return;
    this.cancelled = true;
    this.reason = reason;
    const hooks = this.hooks;
    this.hooks = [];
    for (const hook of hooks) {
      try {
        hook();
      } catch {}
    }
  }

  check(): void {
    if (this.cancelled) throw new Cancelled(this.reason);
  }
}

export const LEASE_MS = 4000;

type Lease = { beat: number; listener: () => void };

export class Leases {
  private live = new Map<number, Lease>();
  private next = 0;
  ever = false;

  attach(listener: () => void, now: number): number {
    this.next += 1;
    this.ever = true;
    this.live.set(this.next, { beat: now, listener });
    return this.next;
  }

  beat(id: number, now: number): void {
    const lease = this.live.get(id);
    if (lease) lease.beat = now;
  }

  release(id: number): void {
    this.live.delete(id);
  }

  prune(now: number): void {
    for (const [id, lease] of [...this.live]) {
      if (now - lease.beat > LEASE_MS) this.live.delete(id);
    }
  }

  notify(now: number): void {
    this.prune(now);
    for (const lease of [...this.live.values()]) {
      try {
        lease.listener();
      } catch {}
    }
  }

  orphaned(now: number): boolean {
    this.prune(now);
    return this.ever && this.live.size === 0;
  }

  count(now: number): number {
    this.prune(now);
    return this.live.size;
  }
}
