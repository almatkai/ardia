import type { Bundle } from "./protocol.ts";
import { TARGETS } from "./targets.ts";
import type { Target } from "./targets.ts";
import { MAX_FILES } from "./validate.ts";

export type TabContext = { url: string; title: string; private?: boolean } | null;

export type BoostContext = { site: string; css: string; js: string } | null;

export type MakeRequest = {
  target: Target;
  description: string;
  tab: TabContext;
  previous: Bundle | null;
  boost: BoostContext;
  pluginId: string | null;
};

export const PROTOCOL = [
  "Answer with exactly one JSON object inside a single ```json fenced block, and nothing else.",
  "The object has this shape:",
  '{"name": "Short Name", "summary": "One or two sentences on what it does and how to use it.", "files": [{"path": "relative/path.ext", "content": "the whole file as text"}]}',
  "Rules for files:",
  "- Every path is relative, uses forward slashes, has no \"..\", no hidden files and no leading slash.",
  `- At most ${MAX_FILES} files, each under 512 KB, under 2 MB in all. Text files only; no images or binary files.`,
  "- Give every file in full, never a diff or a placeholder like \"rest unchanged\".",
  "- The content is a JSON string, so escape quotes, backslashes and newlines.",
].join("\n");

export const EXTENSION_RULES = [
  "You write Chrome extensions (Manifest V3) that load unpacked in a Chromium browser.",
  "- manifest.json is at the top level with \"manifest_version\": 3, a name, a version like \"1.0.0\" and a description.",
  "- Background code is a service worker (\"background\": {\"service_worker\": \"background.js\"}, add \"type\": \"module\" only if it imports).",
  "- Ask for as few permissions as you can. Prefer \"activeTab\" and \"scripting\" over host permissions, and narrow match patterns over <all_urls>.",
  "- No remote code: no loading scripts from the network, no eval, no new Function, no inline scripts in HTML (use a .js file).",
  "- Don't reference icon files; the bundle can't hold images. Leave \"icons\" and \"default_icon\" out.",
  "- No update_url, no key, no files or folders starting with \"_\" other than _locales.",
  "- Every file the manifest names must be in the bundle.",
  "- Allowed file types: .json .js .mjs .html .css .txt .md .svg",
].join("\n");

export const BOOST_RULES = [
  "You write Boosts: site customizations for one website in the Ardia browser.",
  "- A Boost is boost.css, boost.js, or both. No other files, and each is under 256 KB.",
  "- A Boost covers the site and its subdomains.",
  "- boost.css is injected into every page of the site. Prefer CSS: it is safe and instant. Use stable selectors (ids, roles, aria and data attributes) over generated class names, and !important where the site's own styles would win.",
  "- boost.js runs in an isolated content-script world once each page is idle, and only if the user turns it on. Use it only for what CSS can't do. It must be plain JavaScript, idempotent, use no network requests and no eval, and cope with pages that render late (a MutationObserver is fine).",
  "- If the user already has a Boost for the site, build on it unless they ask to start over, and return the whole result.",
].join("\n");

export const PLUGIN_REFERENCE = [
  "Ardia plugin reference (manifest 3):",
  "Folder layout: plugin.json at the top level, code in src/. TypeScript (.ts, .tsx) runs directly; no build step, no npm packages, no node: or browser DOM APIs.",
  "plugin.json:",
  '{"manifest": 3, "id": "my-plugin", "name": "My Plugin", "version": "1.0.0", "description": "...", "main": "src/main.ts",',
  ' "capabilities": {"tabs": true, "chrome": true},',
  ' "contributes": {"docks": [{"id": "my-plugin.panel", "title": "My Plugin", "edge": "right", "view": "src/panel.tsx"}],',
  '   "commands": [{"id": "my-plugin.run", "title": "My Plugin: Run"}],',
  '   "shortcuts": [{"command": "my-plugin.run", "keys": "mod-alt-y"}]}}',
  "- id: lowercase letters, digits and dashes, and it names the plugin's folder. A plugin needs main, a dock or a slot.",
  "- capabilities (declare only what you use; each shows in Settings › Plugins): process (true or a list of program names), fs (true or a list of folders), net (true or a list of hosts), tabs, browser, state, engine, cdp, secrets, clipboard, worker, shortcuts, chrome, uiOverrides, windowRoot, tabViewport, privateWindows, extensions, scripts. storage and theme are always there.",
  "- docks and slots need chrome; shortcuts need shortcuts; dock edges are left, right, top or bottom. Command ids use letters, digits, '.', '-', '_' and ':'.",
  "Host modules (import from these names; every call is async unless marked sync):",
  "- ardia/tabs: active() sync -> {id, windowId, url, title, profile, loading, pinned, ...} | null; list() sync; open(url, {background?}); activate(id); close(id); navigate(id, url); events activeChanged, opened, updated, closed (each has .on(fn)).",
  "- ardia/storage: get(key), set(key, value), remove(key), keys(), clear() (JSON values, global or {profile}); readFile(name), writeFile(name, text), append(name, text), listFiles(), removeFile(name).",
  "- ardia/net: fetch(url, {method, headers, body, timeoutMs}) -> {status, headers, body}. Hosts must be declared under net.",
  "- ardia/process: spawn(command, args, {cwd, env}) -> {id, pid}; write(id, text); closeStdin(id) sync; kill(id, \"term\" | \"kill\"); list() sync; events output {id, stream, data} and exit {id, code, signal}.",
  "- ardia/fs: paths() sync -> {storageDir, pluginDir, homeDir, configDir}; readText, writeText, exists, stat, readDir, mkdir(path, {recursive}), remove(path, {recursive}), rename. Relative paths are inside the plugin's storage folder; ~ is the home folder.",
  "- ardia/chrome: notify(title, body); event command (.on(({command}) => ...)) fires for contributes.commands; registerSlot, registerDock, unregister.",
  "- ardia/shortcuts: register(command, keys), unregister; event fired {command}.",
  "- ardia/secrets: get(key), set(key, value), remove(key), keys() in the system keychain; keys are 1 to 64 letters, digits, dashes or underscores.",
  "- ardia/clipboard: readText(), writeText(text).",
  "- ardia/theme: current() sync, isDark() sync; event changed.",
  "- ardia/browser: call(method, params) for Ardia's control catalog (tabs.list, bookmarks.*, history.search, ...), methods() sync, windows() sync.",
  "Views (.tsx) are function components: export default function Panel(_props: {}, cx: ViewContext<{}>) { const [value, setValue] = cx.useState(initial); const ref = cx.useRef(initial); return <div class=\"...\">...</div>; }",
  "- import type { ViewContext } from \"ardia/ui\". Elements: div (layout and text), img, svg. Text goes straight inside a div. Handlers: onClick, onHover, onKeyDown, onScroll.",
  "- Classes are Tailwind-like: flex flex-row flex-col items-center justify-between gap-2 p-3 px-3 py-1 m-3 size-full w-full h-20 min-w-0 min-h-0 flex-1 shrink-0 rounded rounded-lg rounded-full overflow-hidden overflow-y-scroll truncate text-xs text-sm font-semibold cursor-pointer border border-border, and theme colors bg-background bg-surface bg-surface-hover bg-accent text-foreground text-muted text-danger text-success.",
  "- Widgets from ardia/widgets: <TextInput value placeholder multiline minLines maxLines onChange={(value: string) => ...} onSubmit={(value: string) => ...} />, <Markdown source=\"...\" />, <LiquidGlass radius={16} /> as a glass background inside a relative rounded overflow-hidden box, <VirtualList items={strings} rowHeight={18} />, <Modal open title message confirmLabel cancelLabel destructive onConfirm onCancel onDismiss />, <Favicon url />.",
  "- Subscribe to events once per view: keep a cx.useRef(false) guard and call .on(...) the first time. Events subscribed in a view stop when the view closes.",
  "- Main VM turns must finish within 500 ms; do heavy work in small steps. setTimeout, setInterval and requestAnimationFrame exist. No DOM, no window, no document, no localStorage (use ardia/storage).",
].join("\n");

export const PLUGIN_RULES = [
  "You write plugins for the Ardia browser using its manifest 3 plugin API.",
  "- plugin.json is at the top level. Every file plugin.json names (main, dock and slot views) must be in the bundle.",
  "- Declare only the capabilities the code uses; the user reviews them before turning the plugin on.",
  "- Don't use the ids agent, cli, boosts, cloud-vault, kitchen-sink, opencode-sidechat or zen-tiling-shell.",
  "- Include a short README.md that says what the plugin does and what it asks for.",
  "- Allowed file types: .json .ts .tsx .js .jsx .mjs .css .md .txt .svg",
  "",
  PLUGIN_REFERENCE,
].join("\n");

export function systemPrompt(target: Target): string {
  const rules = target === "extension" ? EXTENSION_RULES : target === "boost" ? BOOST_RULES : PLUGIN_RULES;
  return [`Agent target: ${target}`, rules, "", PROTOCOL].join("\n");
}

function clean(text: string): string {
  return text.replace(/[\u0000-\u0008\u000b-\u001f\u007f]+/g, " ").trim();
}

function oneLine(text: string): string {
  return text.replace(/[\u0000-\u001f\u007f]+/g, " ").trim().slice(0, 2000);
}

function fenceFor(content: string): string {
  let longest = 2;
  for (const run of content.match(/`{3,}/g) ?? []) longest = Math.max(longest, run.length);
  return "`".repeat(longest + 1);
}

function block(language: string, content: string): string {
  const fence = fenceFor(content);
  return `${fence}${language}\n${content}\n${fence}`;
}

export function userPrompt(request: MakeRequest): string {
  const parts: string[] = [];
  const description = clean(request.description);
  if (request.target === "boost" && request.boost) {
    parts.push(`Make a Boost for ${request.boost.site}.`);
    if (request.tab) parts.push(`The user is on ${oneLine(request.tab.url)}${request.tab.title ? ` (${oneLine(request.tab.title)})` : ""}.`);
    if (!request.previous && (request.boost.css.trim() || request.boost.js.trim())) {
      parts.push("The site already has this Boost:");
      if (request.boost.css.trim()) parts.push(`boost.css:\n${block("css", request.boost.css)}`);
      if (request.boost.js.trim()) parts.push(`boost.js:\n${block("js", request.boost.js)}`);
    }
  } else {
    parts.push(`Make a ${TARGETS[request.target].noun}.`);
    if (request.tab) {
      parts.push(`For context, the user is looking at ${oneLine(request.tab.url)}${request.tab.title ? ` (${oneLine(request.tab.title)})` : ""}.`);
    }
    if (request.target === "plugin" && request.pluginId) parts.push(`Keep the plugin id ${request.pluginId}.`);
  }
  if (request.previous) {
    parts.push("Here is the current version you made:");
    parts.push(block("json", JSON.stringify({ name: request.previous.name, summary: request.previous.summary, files: request.previous.files }, null, 1)));
    parts.push(`Change it as the user asks and return the whole bundle with every file, changed or not:\n${description}`);
  } else {
    parts.push(`What the user wants:\n${description}`);
  }
  parts.push("Remember: answer with one ```json block holding {name, summary, files} and nothing else.");
  return parts.join("\n\n");
}

export function combinedPrompt(system: string, user: string): string {
  return `${system}\n\n---\n\n${user}`;
}
