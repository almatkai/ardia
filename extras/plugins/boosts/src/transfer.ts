import type { SyncReport } from "./apply.ts";
import type { BoostStore } from "./store.ts";

export const MAX_TRANSFER_BYTES = 8 * 1024 * 1024;

type Files = {
  paths(): { homeDir: string | null };
  exists(path: string): Promise<boolean>;
  stat(path: string): Promise<{ size: number }>;
  readText(path: string): Promise<string>;
  writeText(path: string, text: string): Promise<void>;
};

function checkSize(bytes: number): void {
  if (bytes > MAX_TRANSFER_BYTES) throw new Error("Boost transfer files must be at most 8 MiB.");
}

export class BoostFiles {
  lastExportPath = "";
  private fs: Files;
  private notify: (title: string, body: string) => Promise<unknown>;
  private pending: Promise<unknown> = Promise.resolve();

  constructor(fs: Files, notify: (title: string, body: string) => Promise<unknown>) {
    this.fs = fs;
    this.notify = notify;
  }

  export(store: BoostStore, date = new Date().toISOString().slice(0, 10)): Promise<string> {
    const result = this.pending.then(async () => {
      const text = store.exportJson();
      checkSize(new TextEncoder().encode(text).length);
      const home = this.fs.paths().homeDir;
      if (!home) throw new Error("The home folder is unavailable.");
      const base = `${home}/Downloads/ardia-boosts-${date}`;
      let path = `${base}.json`;
      for (let suffix = 2; await this.fs.exists(path); suffix++) path = `${base}-${suffix}.json`;
      await this.fs.writeText(path, text);
      this.lastExportPath = path;
      await this.notify("Boosts exported", path);
      return path;
    });
    this.pending = result.catch(() => {});
    return result;
  }

  async import(store: BoostStore, path: string, apply: () => Promise<SyncReport>, onImported: () => void = () => {}): Promise<string> {
    checkSize((await this.fs.stat(path)).size);
    const text = await this.fs.readText(path);
    checkSize(new TextEncoder().encode(text).length);
    const { added, replaced, skipped } = store.importJson(text);
    onImported();
    const message = `Imported ${added}, replaced ${replaced}, skipped ${skipped}. JavaScript is off for imported boosts.`;
    const report = await apply();
    if (report.errors.length) throw new Error(`${message}\n${report.errors.map((error) => error.message).join("\n")}`);
    return message;
  }
}
