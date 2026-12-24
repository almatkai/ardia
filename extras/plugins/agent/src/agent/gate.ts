import { RefBook, refOf } from "./refs.ts";
import type { Ref } from "./refs.ts";
import { ACT_TOOL } from "./launch.ts";

export type Card = { site: string; target: string; text: string | null; why: string };
export type Verdict = { kind: "allow" } | { kind: "deny"; reason: string } | { kind: "ask"; card: Card };
export type Call = { command: string; args: string[]; stdin?: string };

const ALIASES: Record<string, string> = {
  goto: "open",
  navigate: "open",
  visit: "open",
  snap: "snapshot",
  shot: "screenshot",
  refresh: "reload",
  quit: "close",
  exit: "close",
  key: "press",
  js: "eval",
  evaluate: "eval",
};

const READING = new Set(["here", "open", "read", "read-urls", "links", "snapshot", "get", "is", "query", "form", "wait", "scroll", "back", "forward", "reload", "close", "screenshot"]);
const TARGETED = new Set(["click", "dblclick", "fill", "type", "select", "check", "uncheck", "drag", "hover", "focus", "fill-otp", "edit-cell"]);
const CLICKS = new Set(["click", "dblclick"]);
const KEYS = new Set(["press", "keyboard", "keydown", "keyup"]);
const PRESSABLE_ROLES = new Set(["button", "link", "menuitem", "menuitemcheckbox", "menuitemradio", "tab", "option", "unknown"]);
const SEARCH_ROLES = new Set(["searchbox", "combobox"]);
const TEXT_ROLES = new Set(["textbox", "searchbox", "combobox", "textarea"]);
const READ_FLAGS = new Set([
  "-i", "-d", "--interactive", "--compact", "--depth", "--json", "--full", "--max-chars", "--max-output", "--timeout", "--wait-until",
  "--links", "--read", "--no-text", "--text", "--limit", "--within", "--count", "--all", "--fields", "--field", "--format", "--full-urls",
  "--urls", "--nth", "--exact", "--role", "--name", "--selector", "-s", "--scroll", "--with-snapshot", "--no-changes", "--quiet", "--value",
  "--new-tab", "--collapsed", "--deep", "--flat", "--top", "--label", "--delay", "--button", "--region", "--index", "--item", "--row",
  "--column", "--match", "--regex", "--raw",
]);
const ACT_FLAGS = new Set(["-i", "-d", "--interactive", "--compact", "--depth", "--json", "--full", "--max-chars", "--max-output", "--timeout", "--with-snapshot", "--no-changes", "--quiet", "--delay", "--button"]);
const ASK_FLAGS = new Set(["--here", "--position"]);
const SPACE = /^(?:space|spacebar| )$/i;

const ALWAYS_ASK: Record<string, string> = {
  download: "Downloads a file to this computer.",
  tool: "Runs one of the page's own tools.",
  auth: "Signs in with saved credentials.",
  set: "Changes how the browser behaves for this session.",
  cookies: "Reads or changes this site's cookies.",
  storage: "Reads or changes this site's saved data.",
  clipboard: "Uses the clipboard.",
  upload: "Sends a file from this computer to the site.",
  find: "Finds an element and acts on it before Ardios can see what it is.",
  mouse: "Moves or clicks the mouse at a spot Ardios can't name.",
};

const IRREVERSIBLE_STEMS = [
  "send", "post", "publish", "reply", "tweet", "repost", "retweet", "share", "comment", "buy", "purchase", "pay", "order", "checkout",
  "subscri", "unsubscri", "delet", "remove", "archive", "transfer", "confirm", "submit", "merge", "authori", "allow", "grant", "unfollow",
  "block", "leave", "accept", "approve",
  "отправ", "опубликов", "ответ", "поделит", "купи", "покуп", "оплат", "заказ", "оформ", "подпис", "отпис", "удал", "архив", "перев", "подтверд",
  "разреш", "принять", "прими", "заблок", "покину", "одобр",
];

const SEARCH_NAME = /search|find|поиск|найти/i;
const ENTER = /enter|return|\n|\r/i;
const IMAGE_PATH = /[\/\\]|\.(png|jpe?g|webp|gif|pdf|bmp|tiff?)$/i;

const allow: Verdict = { kind: "allow" };

function deny(reason: string): Verdict {
  return { kind: "deny", reason };
}

function ask(site: string, target: string, text: string | null, why: string): Verdict {
  return { kind: "ask", card: { site, target, text, why } };
}

export function looksIrreversible(name: string): boolean {
  const words = name.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];
  return words.some((word) => IRREVERSIBLE_STEMS.some((stem) => word.startsWith(stem)));
}

function describe(ref: Ref | null, raw: string): string {
  if (!ref) return `element “${raw}”`;
  const role = ref.role === "unknown" ? "element" : ref.role;
  return ref.name ? `${role} “${ref.name}”` : role;
}

function isSearchField(ref: Ref | null): boolean {
  if (!ref) return false;
  return SEARCH_ROLES.has(ref.role) || (ref.role === "textbox" && SEARCH_NAME.test(ref.name));
}

function positional(args: string[]): string[] {
  return args.filter((arg) => !arg.startsWith("-"));
}

function flagName(arg: string): string | null {
  if (!arg.startsWith("-") || /^-\d/.test(arg)) return null;
  const at = arg.indexOf("=");
  return at > 0 ? arg.slice(0, at) : arg;
}

function flagsOf(args: string[]): string[] {
  return args.map(flagName).filter((name): name is string => name !== null);
}

function enterVerdict(refs: RefBook, site: string, field: string | null): Verdict {
  const ref = field ? refs.get(field) : null;
  if (isSearchField(ref)) return allow;
  return ask(site, describe(ref, field ?? "the focused field"), refs.lastText(), "Pressing Enter here may send what was typed.");
}

function spaceVerdict(refs: RefBook, site: string, field: string | null): Verdict {
  const ref = field ? refs.get(field) : null;
  if (ref && TEXT_ROLES.has(ref.role)) return allow;
  return ask(site, describe(ref, field ?? "the focused element"), null, "Pressing Space here may click it.");
}

function judgeKeys(verb: string, args: string[], refs: RefBook, site: string): Verdict {
  const words = positional(args);
  if (verb === "keyboard") {
    const [sub = "", ...rest] = words;
    if (sub === "type" || sub === "inserttext") return ENTER.test(rest.join(" ")) ? enterVerdict(refs, site, refs.lastField()) : allow;
    return keyVerdict(rest, null, refs, site);
  }
  const target = words.length >= 2 ? words[0]! : null;
  return keyVerdict(target ? words.slice(1) : words, target, refs, site);
}

function keyVerdict(keys: string[], target: string | null, refs: RefBook, site: string): Verdict {
  if (target) {
    const clicked = judgeTargeted("click", [target], refs, site);
    if (clicked.kind !== "allow") return clicked;
  }
  const field = target ?? refs.lastField();
  if (keys.some((key) => ENTER.test(key))) return enterVerdict(refs, site, field);
  if (keys.some((key) => SPACE.test(key))) return spaceVerdict(refs, site, field);
  return allow;
}

function judgeReading(verb: string, args: string[], site: string): Verdict {
  if (verb === "open") {
    if (flagsOf(args).includes("--here")) {
      const url = positional(args)[0] ?? "a new page";
      return ask(site, `your tab → ${url}`, null, "Opens a page in the tab you're using, replacing what's there.");
    }
  }
  if (verb === "screenshot" && positional(args).some((arg) => !refOf(arg) && IMAGE_PATH.test(arg))) {
    return deny("screenshot may not save to a file; leave the path out and the image comes back to you.");
  }
  return allow;
}

function judgeTargeted(verb: string, args: string[], refs: RefBook, site: string): Verdict {
  const flags = flagsOf(args);
  if (flags.includes("--position")) return ask(site, "a spot on the page", null, "Clicks a spot Ardios can't name.");
  const raw = positional(args)[0];
  if (flags.some((flag) => !ACT_FLAGS.has(flag))) return ask(site, describe(null, raw ?? "the focused element"), refs.lastText(), "It finds its target by a flag Ardios can't check, so it asks first.");
  const target = refOf(raw);
  const ref = target ? refs.get(target) : null;
  if (!ref) return ask(site, describe(null, raw ?? "the focused element"), refs.lastText(), "Ardios can't tell what this is, so it asks first.");
  if (CLICKS.has(verb) && looksIrreversible(ref.name)) {
    return ask(site, describe(ref, raw!), refs.lastText(), "Clicking it may post, send, buy or delete something.");
  }
  if (CLICKS.has(verb) && PRESSABLE_ROLES.has(ref.role) && !ref.name.trim()) {
    return ask(site, describe(ref, raw!), refs.lastText(), "It has no name, so Ardios can't tell what clicking it does.");
  }
  if (verb === "type" && ENTER.test(args.slice(1).join(" ")) && !isSearchField(ref)) {
    return ask(site, describe(ref, raw!), args.slice(1).join(" ").trim() || null, "Pressing Enter here may send what was typed.");
  }
  if (verb === "drag") {
    const drop = refOf(positional(args)[1]);
    if (!drop || !refs.get(drop)) return ask(site, describe(null, positional(args)[1] ?? "somewhere"), null, "Ardios can't tell where this drops, so it asks first.");
  }
  return allow;
}

export function judge(call: Call, refs: RefBook, site: string): Verdict {
  if (call.stdin !== undefined) return deny("browser_act with stdin can feed a script, which the Agent may not do.");
  const words = call.command.trim().split(/\s+/).filter(Boolean);
  const [first = "", ...lead] = words;
  const verb = ALIASES[first] ?? first;
  const args = [...lead, ...call.args];
  if (!verb) return deny("An empty command isn't allowed.");
  const refused = flagsOf(args).find((flag) => !READ_FLAGS.has(flag) && !ASK_FLAGS.has(flag));
  if (refused) return deny(`${refused} isn't allowed for the Agent.`);
  if (READING.has(verb)) return judgeReading(verb, args, site);
  if (verb === "tab") {
    const sub = args[0];
    if (sub === "list" || sub === "new" || sub === "active") return allow;
    if (sub === "close") return ask(site, "a tab", null, "Closes a tab.");
    return deny(`tab ${sub ?? "(nothing)"} isn't allowed for the Agent.`);
  }
  if (verb === "window") return args[0] === "new" ? ask(site, "a new window", null, "Opens a new window.") : deny(`window ${args[0] ?? ""} isn't allowed for the Agent.`);
  if (verb === "state") return args[0] === "load" ? ask(site, "saved cookies and storage", null, "Loads saved cookies and storage into the browser.") : deny(`state ${args[0] ?? ""} isn't allowed for the Agent.`);
  if (verb === "dialog") {
    if (args[0] === "accept") return ask(site, "the page's dialog", args.slice(1).join(" ") || null, "Accepts the page's dialog, which may confirm something.");
    if (args[0] === "dismiss") return allow;
    return deny(`dialog ${args[0] ?? ""} isn't allowed for the Agent.`);
  }
  if (verb in ALWAYS_ASK) return ask(site, `${verb} ${positional(args).join(" ")}`.trim(), null, ALWAYS_ASK[verb]!);
  if (KEYS.has(verb)) return judgeKeys(verb, args, refs, site);
  if (TARGETED.has(verb)) return judgeTargeted(verb, args, refs, site);
  return deny(`${first} isn't allowed for the Agent.`);
}

export function judgeTool(name: string, input: unknown, refs: RefBook, site: string): Verdict {
  if (name !== ACT_TOOL) return deny(`${name || "That tool"} isn't available to the Agent; use browser_act.`);
  if (input === null || typeof input !== "object" || Array.isArray(input)) return deny("browser_act needs a command.");
  const fields = input as { command?: unknown; args?: unknown; stdin?: unknown };
  if (typeof fields.command !== "string") return deny("browser_act needs a command.");
  if (fields.args !== undefined && !(Array.isArray(fields.args) && fields.args.every((arg) => typeof arg === "string"))) {
    return deny("browser_act args must be a list of strings.");
  }
  const call: Call = { command: fields.command, args: (fields.args as string[] | undefined) ?? [] };
  if (fields.stdin !== undefined) call.stdin = String(fields.stdin);
  return judge(call, refs, site);
}
