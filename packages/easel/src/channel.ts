import type { OrderedExcalidrawElement } from "@excalidraw/excalidraw/element/types";

export type Note =
  | { kind: "scene"; board: string; elements: readonly OrderedExcalidrawElement[]; files: string[] }
  | { kind: "renamed"; board: string; name: string }
  | { kind: "deleted"; board: string }
  | { kind: "listed" };

const channel = new BroadcastChannel("easels");

export function tell(note: Note): void {
  channel.postMessage(note);
}

export function hear(heard: (note: Note) => void): () => void {
  const listener = (event: MessageEvent<Note>) => heard(event.data);
  channel.addEventListener("message", listener);
  return () => channel.removeEventListener("message", listener);
}
