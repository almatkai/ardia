import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { hear, tell } from "./channel.ts";
import { deleteEasel, duplicateEasel, listEasels, updateEasel, type Easel } from "./db.ts";
import { cleanName, copyName, editedAgo } from "./names.ts";
import { boardSearch } from "./route.ts";
import { useTheme } from "./theme.ts";

function Thumbnail({ blob }: { blob: Blob | null }) {
  const url = useMemo(() => (blob ? URL.createObjectURL(blob) : null), [blob]);
  useEffect(() => () => void (url && URL.revokeObjectURL(url)), [url]);
  return <span className="thumbnail">{url && <img src={url} alt="" draggable={false} />}</span>;
}

type CardProps = {
  easel: Easel;
  onOpen: () => void;
  onRename: (name: string) => void;
  onDuplicate: () => void;
  onDelete: () => void;
};

function Card({ easel, onOpen, onRename, onDuplicate, onDelete }: CardProps) {
  const [renaming, setRenaming] = useState(false);
  const cancelled = useRef(false);
  const finish = (text: string) => {
    setRenaming(false);
    if (!cancelled.current && text.trim()) onRename(cleanName(text));
    cancelled.current = false;
  };
  return (
    <li className="card">
      <a
        href={boardSearch(easel.id)}
        aria-label={`Open ${easel.name}`}
        onClick={(event) => {
          if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
          event.preventDefault();
          onOpen();
        }}
      >
        <Thumbnail blob={easel.thumbnail} />
      </a>
      {renaming ? (
        <input
          autoFocus
          aria-label="Easel name"
          defaultValue={easel.name}
          onFocus={(event) => event.currentTarget.select()}
          onBlur={(event) => finish(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") cancelled.current = true;
            if (event.key === "Enter" || event.key === "Escape") event.currentTarget.blur();
          }}
        />
      ) : (
        <strong title={easel.name}>{easel.name}</strong>
      )}
      <small>{editedAgo(easel.updatedAt, Date.now())}</small>
      <div className="actions">
        <button type="button" onClick={() => setRenaming(true)}>
          Rename
        </button>
        <button type="button" onClick={onDuplicate}>
          Duplicate
        </button>
        <button type="button" onClick={onDelete}>
          Delete
        </button>
      </div>
    </li>
  );
}

function DeleteDialog({ easel, onCancel, onDelete }: { easel: Easel; onCancel: () => void; onDelete: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} onClose={onCancel} aria-labelledby="delete-title">
      <h2 id="delete-title">Delete “{easel.name}”?</h2>
      <p>Everything on it is deleted from this computer. You can’t undo this.</p>
      <div className="buttons">
        <button type="button" autoFocus onClick={onCancel}>
          Cancel
        </button>
        <button type="button" className="danger" onClick={onDelete}>
          Delete Easel
        </button>
      </div>
    </dialog>
  );
}

export function Home({ onOpen, onCreate }: { onOpen: (id: string) => void; onCreate: () => void }) {
  useTheme();
  const [easels, setEasels] = useState<Easel[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [deleting, setDeleting] = useState<Easel | null>(null);

  const refresh = useCallback(() => {
    listEasels().then(setEasels, (error: unknown) => setProblem(`Your easels couldn’t be read. ${String(error)}`));
  }, []);
  useEffect(() => {
    document.title = "Easels";
    refresh();
    return hear(refresh);
  }, [refresh]);

  const change = (work: Promise<void>, failed: string) => {
    setProblem(null);
    work.then(
      () => {
        tell({ kind: "listed" });
        refresh();
      },
      (error: unknown) => setProblem(`${failed} ${String(error)}`),
    );
  };
  const wanted = search.trim().toLowerCase();
  const shown = easels?.filter((easel) => easel.name.toLowerCase().includes(wanted)) ?? [];

  return (
    <main className="home">
      <header>
        <h1>Easels</h1>
        {easels && easels.length > 0 && (
          <input
            type="search"
            placeholder="Search easels"
            aria-label="Search easels"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        )}
        <button type="button" className="primary" onClick={onCreate}>
          New Easel
        </button>
      </header>
      {problem && (
        <p className="error" role="alert">
          {problem}
        </p>
      )}
      {easels?.length === 0 && (
        <section className="empty">
          <h2>Draw, plan and collect</h2>
          <p>An easel is an endless whiteboard for sketches, notes, pictures and live web pages.</p>
        </section>
      )}
      {easels && easels.length > 0 && shown.length === 0 && <p className="none">No easels match “{search.trim()}”.</p>}
      <ul>
        {shown.map((easel) => (
          <Card
            key={easel.id}
            easel={easel}
            onOpen={() => onOpen(easel.id)}
            onRename={(name) => {
              tell({ kind: "renamed", board: easel.id, name });
              change(updateEasel(easel.id, { name }), "It couldn’t be renamed.");
            }}
            onDuplicate={() =>
              change(
                duplicateEasel(easel.id, copyName(easel.name, easels?.map((one) => one.name) ?? []), Date.now()),
                "It couldn’t be duplicated.",
              )
            }
            onDelete={() => setDeleting(easel)}
          />
        ))}
      </ul>
      {deleting && (
        <DeleteDialog
          easel={deleting}
          onCancel={() => setDeleting(null)}
          onDelete={() => {
            const { id } = deleting;
            setDeleting(null);
            change(
              deleteEasel(id).then(() => tell({ kind: "deleted", board: id })),
              "It couldn’t be deleted.",
            );
          }}
        />
      )}
    </main>
  );
}
