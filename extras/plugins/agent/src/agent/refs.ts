export type Ref = { role: string; name: string };

const TREE_LINE = /^\s*[-+]?\s*([A-Za-z][\w-]*)(?:\s+"((?:[^"\\]|\\.)*)")?[^\n]*?\[(?:[^\]]*?,\s*)?ref=(e\d+)\s*(?:,[^\]]*)?\]/;
const INLINE_REF = /([^·\[\]\n]+?)\s*\[@(e\d+)\]/g;
const URL_LINE = /^\s+(https?:\/\/\S+)\s*$/m;
const NAVIGATION = new Set(["open", "goto", "navigate", "visit", "back", "forward", "reload", "refresh"]);
const FIELD_VERBS = new Set(["fill", "type", "focus", "click", "select", "fill-otp"]);

export function refOf(arg: string | undefined): string | null {
  return arg !== undefined && /^@e\d+$/.test(arg) ? arg : null;
}

function unescape(name: string): string {
  return name.replace(/\\(.)/g, "$1");
}

export function siteOfUrl(url: string): string | null {
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return null;
    return parsed.host.replace(/^www\./, "").toLowerCase();
  } catch {
    return null;
  }
}

export class RefBook {
  private refs = new Map<string, Ref>();
  private field: string | null = null;
  private text: string | null = null;
  private url: string | null = null;

  learn(output: string): void {
    const tree = new Set<string>();
    for (const line of output.split("\n")) {
      const match = TREE_LINE.exec(line);
      if (!match) continue;
      const ref = `@${match[3]}`;
      tree.add(ref);
      this.refs.set(ref, { role: match[1]!.toLowerCase(), name: unescape(match[2] ?? "") });
    }
    for (const match of output.matchAll(INLINE_REF)) {
      const ref = `@${match[2]}`;
      if (tree.has(ref)) continue;
      const name = match[1]!.trim();
      if (name) this.refs.set(ref, { role: "unknown", name });
    }
    const url = URL_LINE.exec(output);
    if (url) this.url = url[1]!;
  }

  get(ref: string): Ref | null {
    return this.refs.get(ref) ?? null;
  }

  noteAction(command: string, args: string[]): void {
    const [verb = "", ...rest] = [...command.trim().split(/\s+/), ...args];
    if (NAVIGATION.has(verb) || (verb === "tab" && rest[0] === "new")) {
      this.refs.clear();
      this.field = null;
      this.text = null;
      const target = rest.find((arg) => !arg.startsWith("-"));
      if (target && siteOfUrl(target)) this.url = target;
      return;
    }
    const target = refOf(rest[0]);
    if (!target || !FIELD_VERBS.has(verb)) return;
    this.field = target;
    if (verb === "fill" || verb === "type") {
      const typed = rest.slice(1).join(" ");
      if (typed) this.text = typed;
    }
  }

  lastField(): string | null {
    return this.field;
  }

  lastText(): string | null {
    return this.text;
  }

  startAt(url: string): void {
    if (!this.url && siteOfUrl(url)) this.url = url;
  }

  site(): string | null {
    return this.url ? siteOfUrl(this.url) : null;
  }

  page(): string | null {
    if (!this.url) return null;
    try {
      const parsed = new URL(this.url);
      return `${parsed.host.replace(/^www\./, "").toLowerCase()}${parsed.pathname.replace(/\/+$/, "")}`;
    } catch {
      return null;
    }
  }
}
