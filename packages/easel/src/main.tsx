import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { Board } from "./Board.tsx";
import { Home } from "./Home.tsx";
import { tell, type Note } from "./channel.ts";
import { createEasel, deleteEasel, listEasels, type Easel } from "./db.ts";
import { nextUntitled } from "./names.ts";
import { boardSearch, routeOf } from "./route.ts";

async function startEasel(): Promise<string> {
  const taken = (await listEasels()).map((easel) => easel.name);
  const easel = await createEasel(nextUntitled(taken), Date.now());
  tell({ kind: "listed" });
  return easel.id;
}

function Problem({ text }: { text: string }) {
  return (
    <main className="problem" role="alert">
      <h1>Easels couldn’t open</h1>
      <p>{text}</p>
      <button type="button" className="primary" onClick={() => location.reload()}>
        Try Again
      </button>
    </main>
  );
}

function App() {
  const [route, setRoute] = useState(() => routeOf(location.search, location.hash));
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    const follow = () => setRoute(routeOf(location.search, location.hash));
    addEventListener("popstate", follow);
    return () => removeEventListener("popstate", follow);
  }, []);

  const go = (search: string) => {
    history.pushState(null, "", `${location.pathname}${search}`);
    setRoute(routeOf(search, ""));
  };
  const create = () =>
    startEasel()
      .then((id) => go(boardSearch(id)))
      .catch((error: unknown) => setProblem(String(error)));

  if (problem) return <Problem text={problem} />;
  if (route.kind === "board") {
    return <Board key={route.id} id={route.id} onHome={() => go("")} onCreate={create} />;
  }
  return <Home onOpen={(id) => go(boardSearch(id))} onCreate={create} />;
}

async function start(): Promise<void> {
  const root = createRoot(document.getElementById("root")!);
  try {
    if (routeOf(location.search, location.hash).kind === "new") {
      const id = await startEasel();
      history.replaceState(null, "", `${location.pathname}${boardSearch(id)}${location.hash}`);
    }
    root.render(
      <StrictMode>
        <App />
      </StrictMode>,
    );
  } catch (error) {
    root.render(<Problem text={String(error)} />);
  }
}

async function removeEasel(id: string): Promise<void> {
  await deleteEasel(id);
  const everyTab = new BroadcastChannel("easels");
  everyTab.postMessage({ kind: "deleted", board: id } satisfies Note);
  everyTab.close();
}

async function easelNames(): Promise<Pick<Easel, "id" | "name" | "updatedAt">[]> {
  const easels = await listEasels();
  return easels.map(({ id, name, updatedAt }) => ({ id, name, updatedAt }));
}

Object.defineProperty(globalThis, "removeEasel", { value: removeEasel });
Object.defineProperty(globalThis, "easelNames", { value: easelNames });
void start();
