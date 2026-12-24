export type Route = { kind: "home" } | { kind: "new" } | { kind: "board"; id: string };

const BOARD_ID = /^[a-z0-9-]{8,64}$/;

export function routeOf(search: string, hash: string): Route {
  const params = new URLSearchParams(search);
  const id = params.get("id");
  if (id && BOARD_ID.test(id)) return { kind: "board", id };
  if (params.has("new")) return { kind: "new" };
  if (new URLSearchParams(hash.replace(/^#/, "")).has("addLibrary")) return { kind: "new" };
  return { kind: "home" };
}

export function boardSearch(id: string): string {
  return `?id=${encodeURIComponent(id)}`;
}
