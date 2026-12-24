import { test } from "node:test";
import assert from "node:assert/strict";

import { Cancel, Cancelled, LEASE_MS, Leases, Turns } from "../src/session.ts";
import { ProcessHub, tail } from "../src/cli.ts";
import type { Exited, Output, ProcessApi } from "../src/cli.ts";

type Deferred<T> = { promise: Promise<T>; resolve: (value: T) => void; reject: (error: Error) => void };

function deferred<T>(): Deferred<T> {
  let resolve: (value: T) => void = () => {};
  let reject: (error: Error) => void = () => {};
  const promise = new Promise<T>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

function fakeApi(spawn: () => Promise<{ id: number }>) {
  const calls: string[] = [];
  const api: ProcessApi = {
    spawn: async (command, args) => {
      calls.push(`spawn ${command} ${args.length}`);
      return spawn();
    },
    write: async (id, data) => {
      calls.push(`write ${id} ${data}`);
    },
    closeStdin: (id) => {
      calls.push(`close ${id}`);
      return true;
    },
    kill: async (id, signal) => {
      calls.push(`kill ${id} ${signal}`);
    },
  };
  return { api, calls };
}

const out = (id: number, data: string, stream: "stdout" | "stderr" = "stdout"): Output => ({ id, stream, data });
const done = (id: number, code = 0): Exited => ({ id, code, signal: null });

test("turn tokens go stale on cancel and on the next turn", () => {
  const turns = new Turns();
  const first = turns.begin();
  assert.ok(turns.live(first));
  turns.cancel();
  assert.ok(!turns.live(first));
  const second = turns.begin();
  assert.ok(turns.live(second) && !turns.live(first));
});

test("a cancel runs its hooks once, late hooks run at once and check throws", () => {
  const cancel = new Cancel();
  const heard: string[] = [];
  const off = cancel.onCancel(() => heard.push("a"));
  cancel.onCancel(() => heard.push("b"));
  off();
  cancel.cancel("why");
  cancel.cancel("again");
  cancel.onCancel(() => heard.push("late"));
  assert.deepEqual(heard, ["b", "late"]);
  assert.equal(cancel.reason, "why");
  assert.throws(() => cancel.check(), (error: unknown) => error instanceof Cancelled && error.message === "why");
});

test("leases go stale without a heartbeat, and only an attached-then-gone panel counts as orphaned", () => {
  const leases = new Leases();
  assert.equal(leases.orphaned(0), false);
  let heard = 0;
  const id = leases.attach(() => heard++, 0);
  leases.notify(1000);
  assert.equal(heard, 1);
  leases.beat(id, LEASE_MS);
  assert.equal(leases.orphaned(LEASE_MS * 2), false);
  assert.equal(leases.orphaned(LEASE_MS * 2 + 1), true);
  leases.notify(LEASE_MS * 3);
  assert.equal(heard, 1);
});

test("a run writes the prompt to stdin, then closes it, and collects stdout and stderr", async () => {
  const { api, calls } = fakeApi(async () => ({ id: 3 }));
  const hub = new ProcessHub(api);
  const pending = hub.run({ command: "claude", args: ["-p"], stdin: "PROMPT" }, new Cancel());
  await new Promise((resolve) => setTimeout(resolve, 0));
  hub.output(out(3, "Hel"));
  hub.output(out(3, "warn", "stderr"));
  hub.output(out(9, "someone else"));
  hub.output(out(3, "lo"));
  hub.exit(done(3));
  assert.deepEqual(await pending, { code: 0, signal: null, stdout: "Hello", stderr: "warn" });
  assert.deepEqual(calls, ["spawn claude 1", "write 3 PROMPT", "close 3"]);
});

test("a process that exits before spawn resolves still delivers its output", async () => {
  const spawn = deferred<{ id: number }>();
  const { api } = fakeApi(() => spawn.promise);
  const hub = new ProcessHub(api);
  const pending = hub.run({ command: "gemini", args: [], stdin: null }, new Cancel());
  await new Promise((resolve) => setTimeout(resolve, 0));
  hub.output(out(5, "fast "));
  hub.output(out(6, "other"));
  hub.output(out(5, "answer"));
  hub.exit(done(5, 0));
  spawn.resolve({ id: 5 });
  assert.deepEqual(await pending, { code: 0, signal: null, stdout: "fast answer", stderr: "" });
});

test("stop while spawning kills the process once it starts; stop while running kills it at once", async () => {
  const spawn = deferred<{ id: number }>();
  const first = fakeApi(() => spawn.promise);
  const hub = new ProcessHub(first.api);
  const cancel = new Cancel();
  const pending = hub.run({ command: "codex", args: [], stdin: "x" }, cancel);
  await new Promise((resolve) => setTimeout(resolve, 0));
  cancel.cancel("Stopped.");
  await assert.rejects(pending, Cancelled);
  spawn.resolve({ id: 7 });
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.ok(first.calls.includes("kill 7 kill"));
  assert.ok(!first.calls.some((call) => call.startsWith("write")));

  const second = fakeApi(async () => ({ id: 8 }));
  const hub2 = new ProcessHub(second.api);
  const stop = new Cancel();
  const running = hub2.run({ command: "claude", args: [], stdin: null }, stop);
  await new Promise((resolve) => setTimeout(resolve, 0));
  stop.cancel("Stopped.");
  await assert.rejects(running, /Stopped\./);
  assert.ok(second.calls.includes("kill 8 term"));
  hub2.output(out(8, "late"));
  hub2.exit(done(8));
});

test("a spawn failure rejects with the host's reason", async () => {
  const { api } = fakeApi(async () => {
    throw new Error("gemini wasn't found on PATH");
  });
  await assert.rejects(new ProcessHub(api).run({ command: "gemini", args: [], stdin: null }, new Cancel()), /wasn't found on PATH/);
});

test("stderr keeps only its tail", () => {
  assert.equal(tail("abc", "def", 4), "cdef");
  assert.equal(tail("", "ab", 4), "ab");
});
