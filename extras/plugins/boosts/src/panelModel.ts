import { emptyBoost } from "./boost.ts";
import type { Boost } from "./boost.ts";

export type PanelState = {
  site: string | null;
  draft: Boost | null;
  dirty: boolean;
  error: string | null;
  tab: "css" | "js" | "look" | "zaps";
  view: "editor" | "all";
  followActive: boolean;
};

export type PanelAction =
  | { kind: "open"; site: string | null; existing: Boost | null; now: number }
  | { kind: "edit"; patch: Partial<Boost> }
  | { kind: "select"; boost: Boost }
  | { kind: "view"; view: PanelState["view"] }
  | { kind: "zapped"; boost: Boost; selector: string }
  | { kind: "saved" }
  | { kind: "failed"; message: string }
  | { kind: "tab"; tab: PanelState["tab"] };

export const initialPanel: PanelState = {
  site: null, draft: null, dirty: false, error: null, tab: "css", view: "editor", followActive: true,
};

export function boostRows(boosts: Boost[], search: string): { items: Boost[]; total: number } {
  const query = search.trim().toLowerCase();
  const matches = boosts.filter((boost) => boost.site.toLowerCase().includes(query))
    .sort((a, b) => b.updatedAt - a.updatedAt || a.site.localeCompare(b.site));
  return { items: matches.slice(0, 200), total: matches.length };
}

export function reducePanel(state: PanelState, action: PanelAction): PanelState {
  switch (action.kind) {
    case "open":
      return {
        ...state, site: action.site,
        draft: action.site === null ? null : action.existing ?? emptyBoost(action.site, action.now),
        dirty: false, error: null, followActive: true,
      };
    case "select":
      return {
        ...state, site: action.boost.site, draft: action.boost, dirty: false, error: null,
        view: "editor", followActive: false,
      };
    case "view":
      return { ...state, view: action.view, error: null };
    case "edit":
      return state.draft === null ? state : { ...state, draft: { ...state.draft, ...action.patch }, dirty: true, error: null };
    case "zapped":
      if (state.site !== action.boost.site || state.draft === null) return state;
      return state.dirty
        ? { ...state, draft: { ...state.draft, zaps: [...new Set([...state.draft.zaps, action.selector])] } }
        : { ...state, draft: action.boost, error: null };
    case "saved":
      return { ...state, dirty: false, error: null };
    case "failed":
      return { ...state, error: action.message };
    case "tab":
      return { ...state, tab: action.tab };
  }
}
