import type { AppState, BinaryFiles } from "@excalidraw/excalidraw/types";
import type { OrderedExcalidrawElement } from "@excalidraw/excalidraw/element/types";
import type { Scene } from "./db.ts";
import { keptView } from "./view.ts";

type Elements = readonly OrderedExcalidrawElement[];
export type Snapshot = { elements: Elements; state: Partial<AppState>; files: BinaryFiles };
type Write = (scene: Scene, files: BinaryFiles[string][], drawn: boolean) => Promise<boolean>;
type Outcome = { onSaved: (elements: Elements, files: string[]) => void; onGone: () => void; onFailed: (error: unknown) => void };

const WAIT_MS = 250;

export function sceneVersion(elements: Elements): string {
  return elements.map((element) => `${element.id}:${element.version}:${element.versionNonce}`).join();
}

export class Saver {
  private pending: Snapshot | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private writing: Promise<void> = Promise.resolve();
  private version: string;
  private view: string;
  private readonly files: Set<string>;
  private readonly board: string;
  private readonly write: Write;
  private readonly outcome: Outcome;

  constructor(board: string, loaded: Snapshot, write: Write, outcome: Outcome) {
    this.board = board;
    this.write = write;
    this.outcome = outcome;
    this.version = sceneVersion(loaded.elements);
    this.view = JSON.stringify(keptView(loaded.state));
    this.files = new Set(Object.keys(loaded.files));
  }

  note(snapshot: Snapshot): void {
    if (snapshot.elements.length === 0 && this.version !== "") return;
    this.pending = snapshot;
    this.timer ??= setTimeout(() => void this.flush(), WAIT_MS);
  }

  adopted(elements: Elements, files: readonly string[]): void {
    this.version = sceneVersion(elements);
    for (const id of files) this.files.add(id);
  }

  flush(): Promise<void> {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
    const snapshot = this.pending;
    this.pending = null;
    if (snapshot) this.writing = this.writing.then(() => this.save(snapshot));
    return this.writing;
  }

  private async save({ elements, state, files }: Snapshot): Promise<void> {
    const kept = keptView(state);
    const version = sceneVersion(elements);
    const view = JSON.stringify(kept);
    const used = new Set(elements.flatMap((element) => (element.type === "image" && element.fileId ? [element.fileId as string] : [])));
    const fresh = Object.values(files).filter((file) => used.has(file.id) && !this.files.has(file.id));
    const drawn = version !== this.version || fresh.length > 0;
    if (!drawn && view === this.view) return;
    try {
      if (!(await this.write({ id: this.board, elements, appState: kept }, fresh, drawn))) {
        this.outcome.onGone();
        return;
      }
      this.version = version;
      this.view = view;
      for (const file of fresh) this.files.add(file.id);
      if (drawn) this.outcome.onSaved(elements, fresh.map((file) => file.id));
    } catch (error) {
      this.pending ??= { elements, state, files };
      this.outcome.onFailed(error);
    }
  }
}
