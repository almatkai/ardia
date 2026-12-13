import { emptyBoost } from "./boost.ts";
import type { Boost } from "./boost.ts";

export type PanelState = {
  site: string | null;
  draft: Boost | null;
  dirty: boolean;
  error: string | null;
  tab: "css" | "js" | "look" | "zaps";
};

export type PanelAction =
  | { kind: "open"; site: string | null; existing: Boost | null; now: number }
  | { kind: "edit"; patch: Partial<Boost> }
  | { kind: "zapped"; boost: Boost; selector: string }
  | { kind: "saved" }
  | { kind: "failed"; message: string }
  | { kind: "tab"; tab: PanelState["tab"] };

export const initialPanel: PanelState = { site: null, draft: null, dirty: false, error: null, tab: "css" };

export function reducePanel(state: PanelState, action: PanelAction): PanelState {
  switch (action.kind) {
    case "open":
      return {
        ...state, site: action.site,
        draft: action.site === null ? null : action.existing ?? emptyBoost(action.site, action.now),
        dirty: false, error: null,
      };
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
