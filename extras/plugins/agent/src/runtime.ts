import * as storage from "ardia/storage";
import * as secrets from "ardia/secrets";
import * as fs from "ardia/fs";
import { call as engineCall } from "ardia/engine";
import { call as browserCall } from "ardia/browser";
import { active, open } from "ardia/tabs";
import { notify } from "ardia/chrome";
import { spawn, write, closeStdin, kill, output, exit } from "ardia/process";
import { fetch, close, chunk, end } from "ardia/net";
import { ProcessHub } from "./cli.ts";
import type { Exited, Output } from "./cli.ts";
import { NetHub } from "./http.ts";
import type { Chunk, Ended, FetchInit, Opened } from "./http.ts";
import { Maker } from "./maker.ts";
import { Agent } from "./agent/agent.ts";
import type { Paths } from "./install.ts";
import type { Host } from "./maker.ts";

const processes = new ProcessHub({
  spawn: (command, args, options) => spawn(command, args, options) as Promise<{ id: number; pid?: number }>,
  write: (id, data) => write(id, data),
  closeStdin: (id) => closeStdin(id),
  kill: (id, signal) => kill(id, signal),
});

const net = new NetHub({
  fetch: (url: string, init: FetchInit) => fetch(url, init) as Promise<Opened>,
  close: (id: number) => close(id) as boolean,
});

const host = {
  kv: { get: (key) => storage.get(key), set: (key, value) => storage.set(key, value) },
  files: {
    readFile: (name) => storage.readFile(name) as Promise<string | null>,
    writeFile: (name, text) => storage.writeFile(name, text),
    removeFile: (name) => storage.removeFile(name),
  },
  secrets: {
    get: (key) => secrets.get(key) as Promise<string | null>,
    set: (key, value) => secrets.set(key, value),
    remove: (key) => secrets.remove(key),
  },
  fs: {
    paths: () => fs.paths() as Paths,
    readText: (path) => fs.readText(path) as Promise<string>,
    writeText: (path, text) => fs.writeText(path, text),
    mkdir: (path, options) => fs.mkdir(path, options),
    remove: (path, options) => fs.remove(path, options),
    exists: (path) => fs.exists(path) as Promise<boolean>,
  },
  engine: { call: (service, args) => engineCall(service, args) },
  browser: { call: (method, params) => browserCall(method, params) },
  activeTab: () => {
    const tab = active() as { url: string; title: string; incognito?: boolean; private?: boolean } | null;
    return tab ? { url: tab.url, title: tab.title, private: tab.incognito === true || tab.private === true } : null;
  },
  openTab: (url) => open(url, {}),
  notify: (title, body) => {
    notify(title, body).catch(() => {});
  },
  processes,
  net,
  now: () => Date.now(),
  timers: {
    setInterval: (callback, ms) => setInterval(callback, ms) as unknown as number,
    clearInterval: (id) => clearInterval(id),
    setTimeout: (callback, ms) => setTimeout(callback, ms) as unknown as number,
  },
} satisfies Host;

export const maker = new Maker(host);
export const agent = new Agent(host, maker);

let wired = false;

export function startRuntime(): void {
  if (wired) return;
  wired = true;
  output.on((event: Output) => processes.output(event));
  exit.on((event: Exited) => processes.exit(event));
  chunk.on((event: Chunk) => net.chunk(event));
  end.on((event: Ended) => net.end(event));
  void maker.start();
  void agent.start();
}
