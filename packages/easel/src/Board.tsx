import {
  CaptureUpdateAction,
  Excalidraw,
  MainMenu,
  WelcomeScreen,
  exportToBlob,
  getNonDeletedElements,
  languages,
  reconcileElements,
  useHandleLibrary,
} from "@excalidraw/excalidraw";
import type { RemoteExcalidrawElement } from "@excalidraw/excalidraw/data/reconcile";
import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";
import { useEffect, useMemo, useRef, useState } from "react";
import { hear, tell, type Note } from "./channel.ts";
import { loadEasel, loadFiles, loadLibrary, saveLibrary, saveScene, updateEasel } from "./db.ts";
import { languageFor } from "./language.ts";
import { cleanName } from "./names.ts";
import { boardSearch } from "./route.ts";
import { Saver, type Snapshot } from "./save.ts";
import { setTheme, useTheme } from "./theme.ts";

type Loaded = NonNullable<Awaited<ReturnType<typeof loadEasel>>>;
type Props = { onHome: () => void; onCreate: () => void };

const THUMBNAIL_WAIT_MS = 1200;
const THUMBNAIL_SIZE = 560;
const LANGUAGE = languageFor(
  navigator.languages,
  languages.map((language) => language.code),
);
const LIBRARY = {
  adapter: {
    load: async () => ({ libraryItems: await loadLibrary() }),
    save: ({ libraryItems }: { libraryItems: Awaited<ReturnType<typeof loadLibrary>> }) => saveLibrary(libraryItems),
  },
};

async function saveThumbnail(id: string, api: ExcalidrawImperativeAPI): Promise<void> {
  const elements = api.getSceneElements();
  const thumbnail =
    elements.length === 0
      ? null
      : await exportToBlob({
          elements,
          files: api.getFiles(),
          appState: { exportBackground: true, viewBackgroundColor: api.getAppState().viewBackgroundColor },
          mimeType: "image/png",
          maxWidthOrHeight: THUMBNAIL_SIZE,
          exportPadding: 24,
        });
  await updateEasel(id, { thumbnail });
  tell({ kind: "listed" });
}

function NameField({ id, name, onName }: { id: string; name: string; onName: (name: string) => void }) {
  const [text, setText] = useState(name);
  useEffect(() => setText(name), [name]);
  return (
    <input
      className="easel-name"
      aria-label="Easel name"
      value={text}
      onChange={(event) => setText(event.target.value)}
      onFocus={(event) => event.currentTarget.select()}
      onBlur={() => {
        const next = cleanName(text);
        setText(next);
        if (next === name) return;
        onName(next);
        void updateEasel(id, { name: next }).then(() => tell({ kind: "renamed", board: id, name: next }));
      }}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Escape") setText(name);
        if (event.key === "Enter" || event.key === "Escape") requestAnimationFrame(() => (event.target as HTMLInputElement).blur());
      }}
    />
  );
}

function Canvas({ loaded, onHome, onCreate }: Props & { loaded: Loaded }) {
  const { id } = loaded.easel;
  const { choice, shown } = useTheme();
  const [name, setName] = useState(loaded.easel.name);
  const [api, setApi] = useState<ExcalidrawImperativeAPI | null>(null);
  const thumbnail = useRef<ReturnType<typeof setTimeout> | null>(null);
  const live = useRef<ExcalidrawImperativeAPI | null>(null);
  const home = useRef(onHome);
  home.current = onHome;
  live.current = api;
  useHandleLibrary({ excalidrawAPI: api, ...LIBRARY });

  const initial = useMemo(
    () => ({ elements: loaded.scene.elements, appState: loaded.scene.appState, files: loaded.files }),
    [loaded],
  );
  const saver = useMemo(() => {
    const start: Snapshot = { elements: initial.elements, state: initial.appState, files: initial.files };
    return new Saver(id, start, (scene, files, drawn) => saveScene(scene, files, drawn ? Date.now() : null), {
      onSaved: (elements, files) => {
        tell({ kind: "scene", board: id, elements, files });
        if (thumbnail.current) clearTimeout(thumbnail.current);
        thumbnail.current = setTimeout(() => {
          thumbnail.current = null;
          if (live.current) saveThumbnail(id, live.current).catch(console.warn);
        }, THUMBNAIL_WAIT_MS);
      },
      onGone: () => home.current(),
      onFailed: (error) =>
        live.current?.setToast({
          message: `This easel isn’t saved. ${String(error)} Export it to keep your changes.`,
          closable: true,
          duration: Infinity,
        }),
    });
  }, [id, initial]);

  useEffect(() => {
    document.title = name;
  }, [name]);

  useEffect(() => {
    const flush = () => void saver.flush();
    const hidden = () => document.visibilityState === "hidden" && flush();
    addEventListener("pagehide", flush);
    document.addEventListener("visibilitychange", hidden);
    return () => {
      removeEventListener("pagehide", flush);
      document.removeEventListener("visibilitychange", hidden);
      flush();
    };
  }, [saver]);

  useEffect(() => {
    if (!api) return;
    const merge = async (note: Extract<Note, { kind: "scene" }>) => {
      if (note.files.length > 0) api.addFiles(Object.values(await loadFiles(id)));
      const elements = reconcileElements(
        api.getSceneElementsIncludingDeleted(),
        note.elements as unknown as RemoteExcalidrawElement[],
        api.getAppState(),
      );
      saver.adopted(note.elements, note.files);
      api.updateScene({ elements, captureUpdate: CaptureUpdateAction.NEVER });
    };
    return hear((note) => {
      if (note.kind === "listed" || note.board !== id) return;
      if (note.kind === "renamed") setName(note.name);
      if (note.kind === "deleted") home.current();
      if (note.kind === "scene") merge(note).catch(console.warn);
    });
  }, [api, id, saver]);

  return (
    <div className="board">
      <Excalidraw
        excalidrawAPI={setApi}
        initialData={initial}
        name={name}
        theme={shown}
        langCode={LANGUAGE}
        autoFocus
        handleKeyboardGlobally
        validateEmbeddable
        UIOptions={{ canvasActions: { toggleTheme: true } }}
        libraryReturnUrl={`${location.origin}${location.pathname}${boardSearch(id)}`}
        onChange={(elements, state, files) =>
          saver.note({ elements: elements as Snapshot["elements"], state, files })
        }
        renderTopRightUI={(isMobile) => (isMobile ? null : <NameField id={id} name={name} onName={setName} />)}
      >
        <MainMenu>
          <MainMenu.Item onSelect={() => void saver.flush().then(onHome)}>All Easels</MainMenu.Item>
          <MainMenu.Item onSelect={() => void saver.flush().then(onCreate)}>New Easel</MainMenu.Item>
          <MainMenu.Separator />
          <MainMenu.DefaultItems.LoadScene />
          <MainMenu.DefaultItems.SaveToActiveFile />
          <MainMenu.DefaultItems.Export />
          <MainMenu.DefaultItems.SaveAsImage />
          <MainMenu.DefaultItems.CommandPalette />
          <MainMenu.DefaultItems.SearchMenu />
          <MainMenu.DefaultItems.Help />
          <MainMenu.DefaultItems.ClearCanvas />
          <MainMenu.Separator />
          <MainMenu.DefaultItems.ToggleTheme allowSystemTheme theme={choice} onSelect={setTheme} />
          <MainMenu.DefaultItems.ChangeCanvasBackground />
        </MainMenu>
        <WelcomeScreen>
          <WelcomeScreen.Hints.MenuHint />
          <WelcomeScreen.Hints.ToolbarHint />
          <WelcomeScreen.Hints.HelpHint />
          <WelcomeScreen.Center>
            <WelcomeScreen.Center.Heading>
              Draw, paste a capture, or embed a live page. Everything saves by itself.
            </WelcomeScreen.Center.Heading>
            <WelcomeScreen.Center.Menu>
              <WelcomeScreen.Center.MenuItemLoadScene />
              <WelcomeScreen.Center.MenuItemHelp />
            </WelcomeScreen.Center.Menu>
          </WelcomeScreen.Center>
        </WelcomeScreen>
      </Excalidraw>
    </div>
  );
}

export function Board({ id, onHome, onCreate }: Props & { id: string }) {
  const [loaded, setLoaded] = useState<Loaded | null | undefined>(undefined);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    let stale = false;
    loadEasel(id).then(
      (found) => void (stale || setLoaded(found)),
      (error: unknown) => void (stale || setProblem(String(error))),
    );
    return () => {
      stale = true;
    };
  }, [id]);
  if (problem || loaded === null) {
    return (
      <main className="problem" role="alert">
        <h1>{problem ? "This easel couldn’t open" : "This easel was deleted"}</h1>
        {problem && <p>{problem}</p>}
        <button type="button" className="primary" onClick={onHome}>
          All Easels
        </button>
      </main>
    );
  }
  return loaded ? <Canvas loaded={loaded} onHome={onHome} onCreate={onCreate} /> : null;
}
