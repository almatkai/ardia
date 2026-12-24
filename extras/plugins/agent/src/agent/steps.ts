import { RefBook, refOf, siteOfUrl } from "./refs.ts";
import { parseUrl } from "../url.ts";

export const DETAIL_CHARS = 2000;

function shortUrl(url: string): string | null {
  const parsed = parseUrl(url);
  if (!parsed || (parsed.protocol !== "http:" && parsed.protocol !== "https:")) return null;
  const host = parsed.host.replace(/^www\./, "").toLowerCase();
  const path = parsed.pathname.replace(/\/+$/, "");
  return `${host}${path}`;
}

function named(refs: RefBook, arg: string | undefined): string {
  const ref = refOf(arg);
  const known = ref ? refs.get(ref) : null;
  return known?.name ? `“${known.name}”` : arg ?? "it";
}

export function stepLabel(command: string, args: string[], refs: RefBook): string {
  const [verb = "", ...lead] = command.trim().split(/\s+/);
  const all = [...lead, ...args];
  const positional = all.filter((arg) => !arg.startsWith("-"));
  const page = () => (refs.page() ? refs.page()! : "the page");
  switch (verb) {
    case "read":
      return `Read ${positional[0] ? shortUrl(positional[0]) ?? positional[0] : page()}`;
    case "open":
    case "goto":
    case "navigate":
    case "visit":
      return `Opened ${positional[0] ? shortUrl(positional[0]) ?? positional[0] : "a tab"}`;
    case "here":
      return "Looked at your tab";
    case "snapshot":
    case "snap":
      return `Looked at ${page()}`;
    case "click":
    case "dblclick":
      return `Clicked ${named(refs, positional[0])}`;
    case "fill":
    case "type":
      return `Typed into ${named(refs, positional[0])}`;
    case "select":
      return `Chose ${positional.slice(1).join(" ") || "an option"} in ${named(refs, positional[0])}`;
    case "check":
      return `Checked ${named(refs, positional[0])}`;
    case "uncheck":
      return `Unchecked ${named(refs, positional[0])}`;
    case "press":
    case "key":
      return `Pressed ${positional[0] ?? "a key"}`;
    case "screenshot":
    case "shot":
      return "Took a screenshot";
    case "scroll":
      return "Scrolled";
    case "wait":
      return "Waited";
    case "back":
      return "Went back";
    case "forward":
      return "Went forward";
    case "reload":
    case "refresh":
      return "Reloaded";
    case "tab":
      return positional[0] === "list" ? "Listed tabs" : positional[0] === "new" ? "Opened a tab" : positional[0] === "close" ? "Closed a tab" : "Switched tabs";
    case "close":
      return "Closed its tabs";
    default:
      return `ardia browse ${verb}`;
  }
}

export function stepDetail(command: string, args: string[], result: string): string {
  const line = ["ardia browse", command, ...args].join(" ").trim();
  const shown = result.length > DETAIL_CHARS ? `${result.slice(0, DETAIL_CHARS)}…` : result;
  return shown ? `${line}\n\n${shown}` : line;
}

export function contextLine(tab: { url: string; title: string; private: boolean } | null): string | null {
  if (!tab) return null;
  if (tab.private) return "The active tab is in a private window. You can't see it or act in it.";
  if (!siteOfUrl(tab.url)) return null;
  const title = tab.title.replace(/[\u0000-\u001f\u007f]+/g, " ").trim().slice(0, 200);
  return title ? `On ${tab.url} · ${title}` : `On ${tab.url}`;
}
