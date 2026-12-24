import type { AppState } from "@excalidraw/excalidraw/types";

const KEPT = [
  "viewBackgroundColor",
  "gridModeEnabled",
  "gridSize",
  "gridStep",
  "scrollX",
  "scrollY",
  "zoom",
  "currentItemStrokeColor",
  "currentItemBackgroundColor",
  "currentItemFillStyle",
  "currentItemStrokeWidth",
  "currentItemStrokeStyle",
  "currentItemRoughness",
  "currentItemOpacity",
  "currentItemFontFamily",
  "currentItemFontSize",
  "currentItemTextAlign",
  "currentItemStartArrowhead",
  "currentItemEndArrowhead",
  "currentItemRoundness",
  "currentItemArrowType",
  "objectsSnapModeEnabled",
] as const satisfies readonly (keyof AppState)[];

export function keptView(state: Partial<AppState>): Record<string, unknown> {
  return Object.fromEntries(KEPT.filter((key) => state[key] !== undefined).map((key) => [key, state[key]]));
}
