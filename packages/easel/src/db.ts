import type { BinaryFileData, BinaryFiles, LibraryItems } from "@excalidraw/excalidraw/types";
import type { OrderedExcalidrawElement } from "@excalidraw/excalidraw/element/types";

export type Easel = {
  id: string;
  name: string;
  createdAt: number;
  updatedAt: number;
  thumbnail: Blob | null;
};

export type Scene = {
  id: string;
  elements: readonly OrderedExcalidrawElement[];
  appState: Record<string, unknown>;
};

type StoredFile = { board: string; id: string; file: BinaryFileData };

const NAME = "easels";
const VERSION = 1;
const LIBRARY = "library";

let opened: Promise<IDBDatabase> | null = null;

function open(): Promise<IDBDatabase> {
  opened ??= new Promise((resolve, reject) => {
    const request = indexedDB.open(NAME, VERSION);
    request.onupgradeneeded = () => {
      const db = request.result;
      db.createObjectStore("easels", { keyPath: "id" });
      db.createObjectStore("scenes", { keyPath: "id" });
      db.createObjectStore("files", { keyPath: ["board", "id"] }).createIndex("board", "board");
      db.createObjectStore("values");
    };
    request.onsuccess = () => {
      const db = request.result;
      db.onversionchange = () => {
        db.close();
        opened = null;
      };
      db.onclose = () => {
        opened = null;
      };
      resolve(db);
    };
    request.onerror = () => {
      opened = null;
      reject(request.error);
    };
  });
  return opened;
}

function answer<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

async function write(stores: string[], change: (tx: IDBTransaction) => void | Promise<void>): Promise<void> {
  const db = await open();
  const tx = db.transaction(stores, "readwrite", { durability: "strict" });
  const done = new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(tx.error ?? new Error("the write was stopped"));
    tx.onerror = () => reject(tx.error);
  });
  await Promise.all([done, change(tx)]);
}

async function read<T>(store: string, ask: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open();
  return answer(ask(db.transaction(store).objectStore(store)));
}

export async function listEasels(): Promise<Easel[]> {
  const all = await read<Easel[]>("easels", (store) => store.getAll());
  return all.sort((a, b) => b.updatedAt - a.updatedAt);
}

export async function loadEasel(id: string): Promise<{ easel: Easel; scene: Scene; files: BinaryFiles } | null> {
  const easel = await read<Easel | undefined>("easels", (store) => store.get(id));
  if (!easel) return null;
  const scene = await read<Scene | undefined>("scenes", (store) => store.get(id));
  return { easel, scene: scene ?? { id, elements: [], appState: {} }, files: await loadFiles(id) };
}

export async function loadFiles(board: string): Promise<BinaryFiles> {
  const stored = await read<StoredFile[]>("files", (store) => store.index("board").getAll(board));
  return Object.fromEntries(stored.map(({ id, file }) => [id, file]));
}

export async function createEasel(name: string, now: number): Promise<Easel> {
  const easel: Easel = { id: crypto.randomUUID(), name, createdAt: now, updatedAt: now, thumbnail: null };
  await write(["easels"], (tx) => void tx.objectStore("easels").put(easel));
  return easel;
}

export async function updateEasel(id: string, change: Partial<Omit<Easel, "id">>): Promise<void> {
  await write(["easels"], async (tx) => {
    const store = tx.objectStore("easels");
    const easel = await answer<Easel | undefined>(store.get(id));
    if (easel) store.put({ ...easel, ...change });
  });
}

export async function saveScene(scene: Scene, files: readonly BinaryFileData[], drawnAt: number | null): Promise<boolean> {
  let kept = false;
  await write(["easels", "scenes", "files"], async (tx) => {
    const easels = tx.objectStore("easels");
    const easel = await answer<Easel | undefined>(easels.get(scene.id));
    if (!easel) return;
    kept = true;
    if (drawnAt !== null) easels.put({ ...easel, updatedAt: drawnAt });
    tx.objectStore("scenes").put(scene);
    for (const file of files) tx.objectStore("files").put({ board: scene.id, id: file.id, file });
  });
  return kept;
}

export async function duplicateEasel(id: string, name: string, now: number): Promise<void> {
  const source = await loadEasel(id);
  if (!source) return;
  const copy = await createEasel(name, now);
  await saveScene({ ...source.scene, id: copy.id }, Object.values(source.files), now);
  await updateEasel(copy.id, { thumbnail: source.easel.thumbnail });
}

export async function deleteEasel(id: string): Promise<void> {
  await write(["easels", "scenes", "files"], async (tx) => {
    tx.objectStore("easels").delete(id);
    tx.objectStore("scenes").delete(id);
    const files = tx.objectStore("files");
    for (const key of await answer(files.index("board").getAllKeys(id))) files.delete(key);
  });
}

export async function loadLibrary(): Promise<LibraryItems> {
  return (await read<LibraryItems | undefined>("values", (store) => store.get(LIBRARY))) ?? [];
}

export async function saveLibrary(items: LibraryItems): Promise<void> {
  await write(["values"], (tx) => void tx.objectStore("values").put(items, LIBRARY));
}
