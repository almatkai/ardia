import type { ViewContext } from "ardia/ui";
import { TextInput } from "ardia/widgets";
import { active, activeChanged, updated } from "ardia/tabs";
import { command, notify } from "ardia/chrome";
import * as fs from "ardia/fs";
import { siteOf, styleIdFor, scriptIdFor } from "./boost.ts";
import type { Boost, Look } from "./boost.ts";
import { store, refresh, manageBoost, runCommand, zapResult } from "./main.ts";
import type { ZapResult } from "./main.ts";
import type { BoostStore } from "./store.ts";
import { boostRows, initialPanel, reducePanel } from "./panelModel.ts";
import { BoostFiles } from "./transfer.ts";
import type { PanelAction, PanelState } from "./panelModel.ts";

const tabs = ["css", "js", "look", "zaps"] as const;
const tabNames = { css: "CSS", js: "JS", look: "Look", zaps: "Zaps" };
const button = "px-3 py-1 rounded bg-surface-hover text-sm cursor-pointer";
const transfers = new BoostFiles(fs, notify);

export default function BoostPanel(_props: {}, cx: ViewContext<{}>) {
  const [state, setState] = cx.useState<PanelState>(initialPanel);
  const [search, setSearch] = cx.useState("");
  const [importPath, setImportPath] = cx.useState(transfers.lastExportPath);
  const [showImport, setShowImport] = cx.useState(false);
  const [message, setMessage] = cx.useState("");
  const loaded = cx.useRef<BoostStore | null>(null);
  const wired = cx.useRef(false);
  const dispatch = (action: PanelAction) => setState((previous) => reducePanel(previous, action));
  const currentSite = () => siteOf(active()?.url ?? "");
  const followZap = (result: Promise<ZapResult | null>) => result.then((value) => {
    if (value) dispatch({ kind: "zapped", ...value });
  });
  const open = (force = false) => {
    if (!loaded.current) return;
    const site = currentSite();
    const existing = site === null ? null : loaded.current.get(site);
    setState((previous) => force || (previous.followActive && previous.site !== site)
      ? reducePanel(previous, { kind: "open", site, existing, now: Date.now() }) : { ...previous });
  };

  if (!wired.current) {
    wired.current = true;
    activeChanged.on(() => open(true));
    updated.on(() => open());
    command.on((event: { command: string }) => {
      if (event.command === "boosts.zap") {
        void followZap(zapResult);
        return;
      }
      if (event.command === "boosts.edit") {
        open(true);
        dispatch({ kind: "view", view: "editor" });
        return;
      }
      if (event.command !== "boosts.toggleSite") return;
      void store.then((value) => {
        const site = currentSite();
        if (site === null) return;
        const existing = value.get(site);
        setState((previous) => previous.site !== site ? { ...previous } : previous.dirty
          ? reducePanel(previous, { kind: "edit", patch: { enabled: existing?.enabled ?? true } })
          : reducePanel(previous, { kind: "open", site, existing, now: Date.now() }));
      }).catch((error: unknown) => dispatch({ kind: "failed", message: String(error) }));
    });
    void store.then((value) => {
      loaded.current = value;
      open(true);
    }).catch((error: unknown) => dispatch({ kind: "failed", message: String(error) }));
  }

  const edit = (patch: Partial<Boost>) => dispatch({ kind: "edit", patch });
  const draft = state.draft;
  const boosts = loaded.current?.all() ?? [];
  const rows = boostRows(boosts, search);
  const manage = async (site: string, action: "toggle" | "delete") => {
    try {
      const report = await manageBoost(site, action);
      setState((previous) => {
        let next: PanelState = { ...previous, error: null };
        if (previous.site === site) {
          const boost = loaded.current!.get(site);
          if (action === "delete") next = {
            ...reducePanel(previous, { kind: "open", site, existing: null, now: Date.now() }),
            followActive: previous.followActive,
          };
          else if (boost) next = previous.dirty
            ? reducePanel(previous, { kind: "edit", patch: { enabled: boost.enabled } })
            : { ...next, draft: boost };
        }
        return report.errors.length
          ? reducePanel(next, { kind: "failed", message: report.errors.map((error) => error.message).join("\n") }) : next;
      });
    } catch (error) {
      dispatch({ kind: "failed", message: String(error) });
    }
  };
  const transfer = async (action: "export" | "import") => {
    if (!loaded.current) return;
    setMessage("");
    setState((previous) => ({ ...previous, error: null }));
    try {
      if (action === "export") {
        const path = await transfers.export(loaded.current);
        setImportPath(path);
        setMessage(`Exported to ${path}`);
      } else {
        setMessage(await transfers.import(loaded.current, importPath, refresh, () => {
          setState((previous) => {
            const existing = previous.site === null ? null : loaded.current!.get(previous.site);
            return {
              ...reducePanel(previous, { kind: "open", site: previous.site, existing, now: Date.now() }),
              followActive: previous.followActive,
            };
          });
        }));
      }
    } catch (error) {
      dispatch({ kind: "failed", message: String(error) });
    }
  };
  const persist = async (remove: boolean) => {
    if (!draft || !loaded.current) return;
    try {
      if (remove) loaded.current.remove(draft.site);
      else loaded.current.put(draft);
      const report = await refresh();
      const owners = ["", draft.site, styleIdFor(draft.site), scriptIdFor(draft.site)];
      const error = report.errors.filter((entry) => owners.includes(entry.site)).map((entry) => entry.message).join("\n");
      setState((previous) => {
        if (previous.draft !== draft) return previous;
        if (error) return reducePanel(previous, { kind: "failed", message: error });
        return reducePanel(previous, remove
          ? { kind: "open", site: draft.site, existing: null, now: Date.now() }
          : { kind: "saved" });
      });
    } catch (error) {
      setState((previous) => previous.draft === draft
        ? reducePanel(previous, { kind: "failed", message: String(error) }) : previous);
    }
  };
  const lookField = (field: "font" | "accent" | "background" | "text", label: string) => (
    <div class="flex flex-col gap-1">
      <div class="text-xs text-muted">{label}</div>
      <TextInput value={draft?.look[field] ?? ""} placeholder={field === "font" ? "Default font" : "#RRGGBB"}
        onChange={(value: string) => edit({ look: { ...draft!.look, [field]: value || null } as Look })} />
    </div>
  );

  return (
    <div class="flex flex-col size-full bg-background text-foreground p-3 gap-3 overflow-y-scroll">
      <div class="flex flex-row gap-2">
        <div class={button} onClick={() => dispatch({ kind: "view", view: "editor" })}>Editor</div>
        <div class={button} onClick={() => { open(true); dispatch({ kind: "view", view: "editor" }); }}>This Site</div>
        <div class={button} onClick={() => dispatch({ kind: "view", view: "all" })}>All Boosts</div>
      </div>
      {!loaded.current ? <div class="text-sm">Loading Boosts…</div> : state.view === "all" ? (
        <div class="flex flex-col gap-3">
          <TextInput value={search} placeholder="Search by site" onChange={setSearch} />
          {boosts.length === 0 ? <div class="text-sm text-muted">No boosts yet. Open a website and choose This Site.</div>
            : rows.total === 0 ? <div class="text-sm text-muted">No matching boosts.</div> : null}
          {rows.items.map((boost) => <div key={boost.site} class="flex flex-col gap-2">
            <div class="text-sm font-semibold truncate">{boost.site}</div>
            <div class="flex flex-row gap-2">
              <div class={button} onClick={() => manage(boost.site, "toggle")}>{boost.enabled ? "On" : "Off"}</div>
              <div class={button} onClick={() => dispatch({ kind: "select", boost })}>Edit</div>
              <div class={button} onClick={() => manage(boost.site, "delete")}>Delete</div>
            </div>
          </div>)}
          {rows.total > 200 ? <div class="text-xs text-muted">{`Showing 200 of ${rows.total} — refine the search`}</div> : null}
          <div class="flex flex-row gap-2">
            <div class={button} onClick={() => transfer("export")}>Export…</div>
            <div class={button} onClick={() => {
              setImportPath(transfers.lastExportPath || importPath);
              setShowImport(!showImport);
            }}>Import…</div>
          </div>
          {showImport ? <div class="flex flex-col gap-2">
            <TextInput value={importPath} placeholder="Path to Boosts JSON" onChange={setImportPath} />
            <div class={button} onClick={() => transfer("import")}>Import</div>
          </div> : null}
        </div>
      ) : !draft ? (
        <div class="text-sm text-muted">Boosts work on websites only.</div>
      ) : (
        <div class="flex flex-col gap-3">
          <div class="flex flex-row items-center justify-between gap-2">
            <div class="text-sm font-semibold truncate">{state.site}</div>
            <div class={button} onClick={() => edit({ enabled: !draft.enabled })}>{draft.enabled ? "On" : "Off"}</div>
          </div>
          <div class="flex flex-row gap-2">
            {tabs.map((tab) => <div key={tab} class={state.tab === tab ? `${button} text-foreground font-semibold` : `${button} text-muted`}
              onClick={() => dispatch({ kind: "tab", tab })}>{tabNames[tab]}</div>)}
          </div>
          {state.tab === "css" ? <TextInput key="css" multiline minLines={12} placeholder="CSS for this site"
            value={draft.css} onChange={(value: string) => edit({ css: value })} onSubmit={() => persist(false)} /> : null}
          {state.tab === "js" ? <div class="flex flex-col gap-3">
            <div class={button} onClick={() => edit({ jsEnabled: !draft.jsEnabled })}>
              {`${draft.jsEnabled ? "On" : "Off"} · Run JavaScript on this site`}
            </div>
            <div class={button} onClick={() => edit({ jsWorld: draft.jsWorld === "MAIN" ? "ISOLATED" : "MAIN" })}>
              {`${draft.jsWorld === "MAIN" ? "On" : "Off"} · Run in page (MAIN world)`}
            </div>
            <div class="text-xs text-muted">Only enable code you trust. JavaScript changes take effect on the next navigation.</div>
            <TextInput key="js" multiline minLines={12} placeholder="JavaScript for this site" value={draft.js}
              onChange={(value: string) => edit({ js: value })} onSubmit={() => persist(false)} />
          </div> : null}
          {state.tab === "look" ? <div class="flex flex-col gap-3">
            {lookField("font", "Font")}
            {lookField("accent", "Accent colour")}
            {lookField("background", "Background colour")}
            {lookField("text", "Text colour")}
            <div class={button} onClick={() => edit({ look: { ...draft.look, invert: !draft.look.invert } })}>
              {`${draft.look.invert ? "On" : "Off"} · Invert`}
            </div>
          </div> : null}
          {state.tab === "zaps" ? <div class="flex flex-col gap-2">
            {draft.zaps.map((selector, index) => <div key={index} class="flex flex-row items-center justify-between gap-2">
              <div class="text-xs truncate">{selector}</div>
              <div class={button} onClick={() => edit({ zaps: draft.zaps.filter((_, at) => at !== index) })}>Remove</div>
            </div>)}
            <div key="boosts.zap" class={button} onClick={() => runCommand("boosts.zap").then(() => followZap(zapResult))
              .catch((error: unknown) => dispatch({ kind: "failed", message: String(error) }))}>Zap an Element…</div>
            <div class="text-xs text-muted">Click an element to hide it. Press Esc to cancel.</div>
          </div> : null}
          <div class="flex flex-row gap-2">
            <div class={button} onClick={() => persist(false)}>Save</div>
            <div class={button} onClick={() => persist(true)}>Delete Boost</div>
          </div>
        </div>
      )}
      {message ? <div class="text-xs text-muted">{message}</div> : null}
      {state.error ? <div class="text-xs text-danger">{state.error}</div> : null}
    </div>
  );
}
