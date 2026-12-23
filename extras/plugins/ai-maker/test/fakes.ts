import { spawn as nodeSpawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";

import { ProcessHub } from "../src/cli.ts";
import type { ProcessApi } from "../src/cli.ts";
import { NetHub } from "../src/http.ts";
import type { FetchInit, NetApi, Opened } from "../src/http.ts";
import type { FsApi, Paths } from "../src/install.ts";
import type { Host } from "../src/maker.ts";

export function memoryKv() {
  const data = new Map<string, unknown>();
  return {
    data,
    async get(key: string) {
      return data.has(key) ? structuredClone(data.get(key)) : null;
    },
    async set(key: string, value: unknown) {
      data.set(key, structuredClone(value));
    },
  };
}

export function memoryFiles() {
  const data = new Map<string, string>();
  return {
    data,
    async readFile(name: string) {
      return data.get(name) ?? null;
    },
    async writeFile(name: string, text: string) {
      data.set(name, text);
    },
    async removeFile(name: string) {
      return data.delete(name);
    },
  };
}

export function memorySecrets() {
  const data = new Map<string, string>();
  return {
    data,
    async get(key: string) {
      return data.get(key) ?? null;
    },
    async set(key: string, value: string) {
      data.set(key, value);
    },
    async remove(key: string) {
      data.delete(key);
    },
  };
}

export const PATHS: Paths = {
  storageDir: "/data/PluginStorage/ai-maker",
  pluginDir: "/src/ai-maker",
  homeDir: "/home/me",
  dataDir: "/data",
  configDir: "/home/me/.config/ardia",
};

export function memoryFs(paths: Paths = PATHS) {
  const files = new Map<string, string>();
  const dirs = new Set<string>(["/", "/home", "/home/me", "/data"]);
  const log: string[] = [];
  const parent = (path: string) => path.slice(0, path.lastIndexOf("/")) || "/";
  const fs: FsApi & { files: Map<string, string>; dirs: Set<string>; log: string[] } = {
    files,
    dirs,
    log,
    paths: () => paths,
    async readText(path: string) {
      const text = files.get(path);
      if (text === undefined) throw new Error(`${path}: No such file or directory`);
      return text;
    },
    async writeText(path: string, text: string) {
      if (!dirs.has(parent(path))) throw new Error(`${path}: No such file or directory`);
      log.push(`write ${path}`);
      files.set(path, text);
    },
    async mkdir(path: string) {
      let at = path;
      while (at && at !== "/" && !dirs.has(at)) {
        dirs.add(at);
        at = parent(at);
      }
    },
    async remove(path: string, options: { recursive: boolean }) {
      log.push(`remove ${path}${options.recursive ? " -r" : ""}`);
      if (files.delete(path)) return;
      if (!dirs.has(path)) throw new Error(`${path}: No such file or directory`);
      const prefix = `${path}/`;
      const children = [...files.keys(), ...dirs].filter((each) => each.startsWith(prefix));
      if (children.length && !options.recursive) throw new Error(`${path}: Directory not empty`);
      for (const child of children) {
        files.delete(child);
        dirs.delete(child);
      }
      dirs.delete(path);
    },
    async exists(path: string) {
      return files.has(path) || dirs.has(path);
    },
  };
  return fs;
}

export function fakeEngine() {
  const calls: { service: string; args: Record<string, unknown> }[] = [];
  const installed = new Map<string, string>();
  return {
    calls,
    installed,
    fail: null as string | null,
    async call(service: string, args: Record<string, unknown>) {
      calls.push({ service, args });
      if (this.fail) throw new Error(this.fail);
      if (service === "ac_extensions_install") {
        const id = "a".repeat(31) + String.fromCharCode(97 + (installed.size % 16));
        installed.set(id, String(args.path));
        return { id };
      }
      if (service === "ac_extensions_uninstall") {
        if (!installed.delete(String(args.id))) throw new Error("No such extension");
        return { ok: true };
      }
      if (service === "ac_extensions_list") {
        return { extensions: [...installed].map(([id, path]) => ({ id, path, name: "x", enabled: true })) };
      }
      throw new Error(`unexpected ${service}`);
    },
  };
}

export function fakeBrowser() {
  const boosts = new Map<string, { site: string; enabled: boolean; css: string; js: string; jsEnabled: boolean }>();
  const calls: { method: string; params: Record<string, unknown> }[] = [];
  return {
    boosts,
    calls,
    missing: false,
    async call(method: string, params: Record<string, unknown>) {
      calls.push({ method, params });
      if (this.missing) throw new Error(`${method} isn't a known control method`);
      const site = String(params.site);
      if (method === "boosts.get") return boosts.get(site) ?? null;
      if (method === "boosts.remove") return boosts.delete(site);
      if (method === "boosts.set") {
        const before = boosts.get(site) ?? { site, enabled: true, css: "", js: "", jsEnabled: false };
        const next = {
          site,
          enabled: typeof params.enabled === "boolean" ? params.enabled : before.enabled,
          css: typeof params.css === "string" ? params.css : before.css,
          js: typeof params.js === "string" ? params.js : before.js,
          jsEnabled: typeof params.jsEnabled === "boolean" ? params.jsEnabled : before.jsEnabled,
        };
        boosts.set(site, next);
        return next;
      }
      throw new Error(`unexpected ${method}`);
    },
  };
}

export type Served = { status: number; body: string; chunks?: string[]; error?: string | null; hold?: boolean };

export function fakeNet(serve: (url: string, init: FetchInit) => Served) {
  const requests: { url: string; init: FetchInit }[] = [];
  const closed: number[] = [];
  const hub: { current: NetHub | null } = { current: null };
  let next = 0;
  const api: NetApi = {
    fetch: async (url: string, init: FetchInit): Promise<Opened> => {
      requests.push({ url, init });
      const served = serve(url, init);
      next += 1;
      const id = next;
      if (!served.hold) {
        queueMicrotask(() => {
          for (const data of served.chunks ?? [served.body]) hub.current?.chunk({ id, data });
          hub.current?.end({ id, error: served.error ?? null });
        });
      }
      return { id, status: served.status, headers: {} };
    },
    close: (id: number) => {
      closed.push(id);
      queueMicrotask(() => hub.current?.end({ id, error: "the request was aborted" }));
      return true;
    },
  };
  const net = new NetHub(api);
  hub.current = net;
  return { net, requests, closed };
}

export function nodeProcesses() {
  const children = new Map<number, ChildProcess>();
  const spawned: { command: string; args: string[]; cwd?: string }[] = [];
  let next = 0;
  const hub: { current: ProcessHub | null } = { current: null };
  const api: ProcessApi = {
    spawn: (command, args, options) =>
      new Promise((resolve, reject) => {
        spawned.push({ command, args, cwd: options.cwd });
        const child = nodeSpawn(command, args, { stdio: ["pipe", "pipe", "pipe"] });
        next += 1;
        const id = next;
        child.once("error", (error) => reject(new Error(`${command} wasn't found on PATH (${error.message})`)));
        child.once("spawn", () => {
          children.set(id, child);
          child.stdout?.setEncoding("utf8");
          child.stderr?.setEncoding("utf8");
          child.stdout?.on("data", (data: string) => hub.current?.output({ id, stream: "stdout", data }));
          child.stderr?.on("data", (data: string) => hub.current?.output({ id, stream: "stderr", data }));
          child.once("close", (code, signal) => hub.current?.exit({ id, code, signal: signal ? 15 : null }));
          resolve({ id, pid: child.pid });
        });
      }),
    write: async (id, data) => {
      children.get(id)?.stdin?.write(data);
    },
    closeStdin: (id) => {
      children.get(id)?.stdin?.end();
      return true;
    },
    kill: async (id, signal) => {
      children.get(id)?.kill(signal === "kill" ? "SIGKILL" : "SIGTERM");
    },
  };
  const processes = new ProcessHub(api);
  hub.current = processes;
  return { processes, spawned };
}

export function manualTimers() {
  let next = 0;
  const live = new Map<number, { callback: () => void; ms: number; repeat: boolean }>();
  return {
    live,
    setInterval: (callback: () => void, ms: number) => {
      next += 1;
      live.set(next, { callback, ms, repeat: true });
      return next;
    },
    setTimeout: (callback: () => void, ms: number) => {
      next += 1;
      live.set(next, { callback, ms, repeat: false });
      return next;
    },
    clearInterval: (id: number) => {
      live.delete(id);
    },
    fire(predicate: (ms: number) => boolean = () => true) {
      for (const [id, timer] of [...live]) {
        if (!predicate(timer.ms)) continue;
        if (!timer.repeat) live.delete(id);
        timer.callback();
      }
    },
  };
}

export async function until(check: () => boolean, limitMs = 5000): Promise<void> {
  const deadline = Date.now() + limitMs;
  while (!check()) {
    if (Date.now() > deadline) throw new Error("timed out waiting");
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
}

export function clock(start = Date.parse("2026-12-23T12:00:00Z")) {
  const state = { now: start };
  return { state, now: () => state.now, advance: (ms: number) => (state.now += ms) };
}

export function fakeHost(overrides: Partial<Host> = {}) {
  const kv = memoryKv();
  const files = memoryFiles();
  const secrets = memorySecrets();
  const fs = memoryFs();
  const engine = fakeEngine();
  const browser = fakeBrowser();
  const timers = manualTimers();
  const time = clock();
  const opened: string[] = [];
  const notes: string[] = [];
  const tab = { current: { url: "https://www.example.com/page", title: "Example" } as { url: string; title: string } | null };
  const node = nodeProcesses();
  const net = fakeNet(() => ({ status: 500, body: "{}" }));
  let seed = 0;
  const host: Host = {
    kv,
    files,
    secrets,
    fs,
    engine,
    browser,
    activeTab: () => tab.current,
    openTab: async (url: string) => {
      opened.push(url);
    },
    notify: (title: string, body: string) => {
      notes.push(`${title}: ${body}`);
    },
    processes: node.processes,
    net: net.net,
    now: time.now,
    timers,
    random: () => {
      seed = (seed + 0.137) % 1;
      return seed;
    },
    ...overrides,
  };
  return { host, kv, files, secrets, fs, engine, browser, timers, time, opened, notes, tab, node, net };
}
