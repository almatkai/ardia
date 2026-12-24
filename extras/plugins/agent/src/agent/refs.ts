export type Ref = { role: string; name: string };

const TREE_LINE = /^\s*[-+]\s*([A-Za-z][\w-]*)(?:\s+"((?:[^"\\]|\\.)*)")?\s*\[([^\]"]*)\]/;
const REF_ATTRIBUTE = /(?:^|,)\s*ref=(e\d+)\s*(?:,|$)/;
const URL_LINE = /^\s+(https?:\/\/\S+)\s*$/;
const NAVIGATION = new Set(["open", "goto", "navigate", "visit", "back", "forward", "reload", "refresh"]);
const TAB_SWITCHES = new Set(["here", "close", "quit", "exit"]);
const TREE_VERBS = new Set(["snapshot", "snap", "here", ...NAVIGATION, "click", "dblclick", "fill", "type", "select", "check", "uncheck", "hover", "focus", "press", "key", "scroll", "wait", "fill-otp", "drag", "dialog", "tab"]);
const ADDRESS_VERBS = new Set([...NAVIGATION, "here", "tab"]);
const FIELD_VERBS = new Set(["fill", "type", "focus", "click", "select", "fill-otp"]);
const FOCUS_KEYS = /^(?:shift\+)?tab$/i;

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
    const seen = new Map<string, Ref | null>();
    let inText = false;
    for (const line of output.split("\n")) {
      const trimmed = line.trim();
      if (/^text:\s*$/.test(trimmed)) {
        inText = true;
        continue;
      }
      if (/^changes:\s*$/.test(trimmed)) {
        inText = false;
        continue;
      }
      if (inText) continue;
      const match = TREE_LINE.exec(line);
      if (!match) continue;
      const id = REF_ATTRIBUTE.exec(match[3]!);
      if (!id) continue;
      const ref = `@${id[1]}`;
      const found: Ref = { role: match[1]!.toLowerCase(), name: unescape(match[2] ?? "") };
      const earlier = seen.get(ref);
      if (earlier === undefined) seen.set(ref, found);
      else if (earlier === null || earlier.role !== found.role || earlier.name !== found.name) seen.set(ref, null);
    }
    for (const [ref, found] of seen) {
      if (found) this.refs.set(ref, found);
      else this.refs.delete(ref);
    }
  }

  learnFrom(command: string, args: string[], output: string): void {
    const [first = "", ...lead] = command.trim().split(/\s+/);
    const verb = first.toLowerCase();
    const all = [...lead, ...args];
    if (TREE_VERBS.has(verb) && !(verb === "here" && all.includes("--read"))) this.learn(output);
    if (ADDRESS_VERBS.has(verb)) {
      for (const line of output.split("\n")) {
        const trimmed = line.trim();
        if (/^(changes|text):\s*$/.test(trimmed) || TREE_LINE.test(line)) break;
        const url = URL_LINE.exec(line);
        if (url) {
          this.url = url[1]!;
          break;
        }
      }
    }
  }

  get(ref: string): Ref | null {
    return this.refs.get(ref) ?? null;
  }

  noteAction(command: string, args: string[]): void {
    const [first = "", ...rest] = [...command.trim().split(/\s+/), ...args];
    const verb = first.toLowerCase();
    if (NAVIGATION.has(verb) || TAB_SWITCHES.has(verb) || (verb === "tab" && rest[0] !== "list") || (verb === "window" && rest[0] === "new")) {
      this.refs.clear();
      this.field = null;
      this.text = null;
      const target = rest.find((arg) => !arg.startsWith("-"));
      if (target && siteOfUrl(target)) this.url = target;
      return;
    }
    if (verb === "keyboard" && (rest[0] === "type" || rest[0] === "inserttext")) {
      const typed = rest.slice(1).join(" ");
      if (typed) this.text = typed;
      return;
    }
    if ((verb === "press" || verb === "key" || verb === "keyboard") && rest.some((arg) => FOCUS_KEYS.test(arg))) {
      this.field = null;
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
