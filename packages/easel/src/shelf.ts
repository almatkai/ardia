import { deleteEasel, listEasels, type Easel } from "./db.ts";

export type Listed = { id: string; name: string };
type Channel = Pick<BroadcastChannel, "postMessage"> & { onmessage: ((event: MessageEvent) => void) | null };
type Library = { list: () => Promise<Easel[]>; remove: (id: string) => Promise<void> };

const MOST_LISTED = 400;
const MOST_NAME_CHARS = 120;
const MOST_BYTES = 60_000;
const WAIT_MS = 60;

export class Shelf {
  private send: ((list: string) => void) | null = null;
  private last = "";
  private timer: ReturnType<typeof setTimeout> | null = null;
  private readonly channel: Channel;
  private readonly library: Library;

  constructor(channel: Channel, library: Library) {
    this.channel = channel;
    this.library = library;
    channel.onmessage = () => {
      this.timer ??= setTimeout(() => {
        this.timer = null;
        this.report().catch(console.warn);
      }, WAIT_MS);
    };
  }

  async list(): Promise<string> {
    const listed = (await this.library.list())
      .sort((a, b) => b.createdAt - a.createdAt)
      .slice(0, MOST_LISTED)
      .map(({ id, name }): Listed => ({ id, name: name.slice(0, MOST_NAME_CHARS) }));
    let text = JSON.stringify(listed);
    while (new TextEncoder().encode(text).length > MOST_BYTES) {
      listed.length = Math.floor(listed.length * 0.9);
      text = JSON.stringify(listed);
    }
    return text;
  }

  watch(send: (list: string) => void): void {
    this.send = send;
    this.last = "";
    this.report().catch(console.warn);
  }

  async remove(id: string): Promise<string> {
    await this.library.remove(id);
    this.channel.postMessage({ kind: "deleted", board: id });
    this.channel.postMessage({ kind: "listed" });
    return this.list();
  }

  private async report(): Promise<void> {
    if (!this.send) return;
    const list = await this.list();
    if (list === this.last) return;
    this.last = list;
    this.send(list);
  }
}

export function openShelf(): Shelf {
  return new Shelf(new BroadcastChannel("easels"), { list: listEasels, remove: deleteEasel });
}
