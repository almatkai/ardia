import { byteLength } from "./bytes.ts";
import { BundleError } from "./protocol.ts";
import type { Bundle, FileEntry } from "./protocol.ts";
import { BOOST_FILES, RESERVED_PLUGIN_IDS, TARGETS, validPluginId } from "./targets.ts";
import type { Target } from "./targets.ts";

export const MAX_FILES = 50;
export const MAX_FILE_BYTES = 512 * 1024;
export const MAX_TOTAL_BYTES = 2 * 1024 * 1024;
export const MAX_PATH_CHARS = 200;
export const MAX_DEPTH = 8;
export const MAX_BOOST_BYTES = 256 * 1024;
const MAX_PROBLEMS = 8;

export type Checked = {
  target: Target;
  bundle: Bundle;
  totalBytes: number;
  access: string[];
  warnings: string[];
  pluginId: string | null;
  css: string;
  js: string;
};

type Fields = { [key: string]: unknown };

export { byteLength };

function siteLabel(pattern: string): string {
  if (pattern === "<all_urls>") return "every site";
  const whole = /^(?:\*|https?):\/\/([^/]+)\/\*$/.exec(pattern);
  return whole ? (whole[1] === "*" ? "every site" : whole[1]) : pattern;
}

function isObject(value: unknown): value is Fields {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function strings(value: unknown): string[] {
  if (typeof value === "string") return [value];
  if (Array.isArray(value)) return value.filter((item): item is string => typeof item === "string");
  return [];
}

export function extensionOf(path: string): string {
  const name = path.slice(path.lastIndexOf("/") + 1);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
}

export function pathProblem(path: string, allowed: readonly string[]): string | null {
  const shown = JSON.stringify(path.slice(0, 80));
  if (path.length === 0) return "A file has an empty path.";
  if (path.length > MAX_PATH_CHARS) return `${shown} is longer than ${MAX_PATH_CHARS} characters.`;
  if (/[\u0000-\u001f\u007f]/.test(path)) return `${shown} has control characters in its path.`;
  if (path.includes("\\")) return `${shown} uses a backslash; paths use forward slashes.`;
  if (path.startsWith("/") || path.startsWith("~") || /^[A-Za-z]:/.test(path)) return `${shown} isn't a relative path.`;
  const parts = path.split("/");
  if (parts.length > MAX_DEPTH) return `${shown} is nested more than ${MAX_DEPTH} folders deep.`;
  for (const part of parts) {
    if (part === "" || part === "." || part === "..") return `${shown} has an empty, "." or ".." part.`;
    if (part.startsWith(".")) return `${shown} names a hidden file or folder.`;
    if (!/^[A-Za-z0-9_][A-Za-z0-9._@+-]*$/.test(part)) return `${shown} has characters other than letters, digits, ".", "_", "-", "@" and "+".`;
  }
  const extension = extensionOf(path);
  if (!allowed.includes(extension)) return `${shown} isn't one of the file types allowed here (${allowed.map((each) => `.${each}`).join(", ")}).`;
  return null;
}

export function sizeProblems(files: FileEntry[]): { problems: string[]; total: number } {
  const problems: string[] = [];
  let total = 0;
  if (files.length === 0) problems.push("The bundle has no files.");
  if (files.length > MAX_FILES) problems.push(`The bundle has ${files.length} files; the most it can have is ${MAX_FILES}.`);
  for (const file of files) {
    const size = byteLength(file.content);
    total += size;
    if (size > MAX_FILE_BYTES) problems.push(`${file.path.slice(0, 80)} is over ${MAX_FILE_BYTES / 1024} KB.`);
  }
  if (total > MAX_TOTAL_BYTES) problems.push(`The bundle is over ${MAX_TOTAL_BYTES / 1024 / 1024} MB in all.`);
  return { problems, total };
}

function fileMap(files: FileEntry[], problems: string[]): Map<string, FileEntry> {
  const byPath = new Map<string, FileEntry>();
  const folded = new Set<string>();
  for (const file of files) {
    const key = file.path.toLowerCase();
    if (folded.has(key)) problems.push(`${file.path.slice(0, 80)} is in the bundle twice.`);
    folded.add(key);
    byPath.set(file.path, file);
  }
  return byPath;
}

function readJson(file: FileEntry | undefined, name: string, problems: string[]): Fields | null {
  if (!file) {
    problems.push(`The bundle has no ${name} at its top level.`);
    return null;
  }
  try {
    const value = JSON.parse(file.content);
    if (isObject(value)) return value;
    problems.push(`${name} must be a JSON object.`);
  } catch (error) {
    problems.push(`${name} isn't valid JSON (${error instanceof Error ? error.message.slice(0, 120) : "parse error"}).`);
  }
  return null;
}

const BROAD_HOSTS = ["<all_urls>", "*://*/*", "http://*/*", "https://*/*", "*://*/", "file:///*"];
const SENSITIVE_PERMISSIONS = [
  "debugger",
  "nativeMessaging",
  "proxy",
  "management",
  "cookies",
  "history",
  "webRequest",
  "webRequestBlocking",
  "declarativeNetRequestWithHostAccess",
  "privacy",
  "desktopCapture",
  "tabCapture",
  "downloads",
  "clipboardRead",
  "browsingData",
  "contentSettings",
  "webNavigation",
  "scripting",
];

export function extensionReferences(manifest: Fields): string[] {
  const refs: string[] = [];
  const add = (value: unknown) => {
    for (const item of strings(value)) refs.push(item);
  };
  const nested = (value: unknown, key: string) => (isObject(value) ? value[key] : undefined);
  add(nested(manifest.background, "service_worker"));
  add(nested(manifest.action, "default_popup"));
  const actionIcon = nested(manifest.action, "default_icon");
  if (isObject(actionIcon)) Object.values(actionIcon).forEach(add);
  else add(actionIcon);
  add(manifest.options_page);
  add(nested(manifest.options_ui, "page"));
  add(nested(manifest.side_panel, "default_path"));
  add(manifest.devtools_page);
  if (isObject(manifest.icons)) Object.values(manifest.icons).forEach(add);
  if (isObject(manifest.chrome_url_overrides)) Object.values(manifest.chrome_url_overrides).forEach(add);
  if (Array.isArray(manifest.content_scripts)) {
    for (const script of manifest.content_scripts) {
      if (!isObject(script)) continue;
      add(script.js);
      add(script.css);
    }
  }
  return refs.map((ref) => ref.replace(/^\.?\//, ""));
}

function checkExtension(byPath: Map<string, FileEntry>, problems: string[], access: string[], warnings: string[]): void {
  for (const path of byPath.keys()) {
    if (path.split("/").some((part) => part.startsWith("_") && part !== "_locales")) {
      problems.push(`${path.slice(0, 80)} starts with "_", which Chrome keeps for itself.`);
    }
  }
  const manifest = readJson(byPath.get("manifest.json"), "manifest.json", problems);
  if (!manifest) return;
  if (manifest.manifest_version !== 3) problems.push("manifest.json must say \"manifest_version\": 3.");
  if (typeof manifest.name !== "string" || manifest.name.trim() === "") problems.push("manifest.json needs a name.");
  if (typeof manifest.version !== "string" || !/^\d{1,9}(\.\d{1,9}){0,3}$/.test(manifest.version)) {
    problems.push("manifest.json needs a version like \"1.0.0\".");
  }
  if ("update_url" in manifest) problems.push("manifest.json can't have an update_url; this extension stays on this computer.");
  if (isObject(manifest.background) && typeof manifest.background.scripts !== "undefined") {
    problems.push("manifest.json uses background.scripts; manifest version 3 uses background.service_worker.");
  }
  for (const ref of extensionReferences(manifest)) {
    if (!byPath.has(ref)) problems.push(`manifest.json names ${ref.slice(0, 80)}, which isn't in the bundle.`);
  }
  const permissions = [...strings(manifest.permissions), ...strings(manifest.optional_permissions)];
  const hosts = [...strings(manifest.host_permissions), ...strings(manifest.optional_host_permissions)];
  const matches: string[] = [];
  if (Array.isArray(manifest.content_scripts)) {
    for (const script of manifest.content_scripts) {
      if (isObject(script)) matches.push(...strings(script.matches));
    }
  }
  access.push(permissions.length ? `Permissions: ${[...new Set(permissions)].join(", ")}` : "Permissions: none");
  const sites = [...new Set([...hosts, ...matches])];
  if (sites.length) access.push(`Sites it can read and change: ${[...new Set(sites.map(siteLabel))].join(", ")}`);
  if (sites.some((site) => BROAD_HOSTS.includes(site))) warnings.push("It asks to read and change every site you visit.");
  const sensitive = permissions.filter((permission) => SENSITIVE_PERMISSIONS.includes(permission));
  if (sensitive.length) warnings.push(`It asks for sensitive permissions: ${[...new Set(sensitive)].join(", ")}.`);
  if (isObject(manifest.externally_connectable)) warnings.push("It lets websites or other extensions message it.");
}

const CAPABILITY_LABELS: Record<string, string> = {
  process: "Run programs",
  fs: "Read and write files",
  net: "Network",
  tabs: "Tabs",
  browser: "Browser control",
  state: "Browser state",
  engine: "Engine services",
  ardiaData: "Ardia data",
  fullAccess: "Full access",
  cdp: "DevTools on pages",
  secrets: "Keychain secrets",
  clipboard: "Clipboard",
  worker: "Workers",
  shortcuts: "Shortcuts",
  chrome: "Browser chrome",
  uiOverrides: "Replace browser UI",
  windowRoot: "Replace the whole window",
  tabViewport: "Show tabs",
  privateWindows: "Private windows",
  extensions: "Extensions",
  programs: "Ardia control",
  scripts: "Page scripts",
  webview: "Web views",
  storage: "Storage",
  theme: "Theme",
};

const RISKY_CAPABILITIES = ["process", "fs", "fullAccess", "cdp", "privateWindows", "programs", "windowRoot", "uiOverrides", "ardiaData", "scripts"];
const ENTRY = /^[A-Za-z0-9_][A-Za-z0-9._/-]*\.(ts|tsx|js|jsx)$/;

function viewsOf(contributes: Fields, key: string): string[] {
  const list = contributes[key];
  if (!Array.isArray(list)) return [];
  return list.filter(isObject).flatMap((item) => strings(item.view));
}

function checkPlugin(
  byPath: Map<string, FileEntry>,
  problems: string[],
  access: string[],
  warnings: string[],
  expectedId: string | null,
): string | null {
  const manifest = readJson(byPath.get("plugin.json"), "plugin.json", problems);
  if (!manifest) return null;
  if (manifest.manifest !== 3) problems.push("plugin.json must say \"manifest\": 3.");
  const id = typeof manifest.id === "string" ? manifest.id : "";
  if (!validPluginId(id)) problems.push("plugin.json needs an id of lowercase letters, digits and dashes.");
  else if (RESERVED_PLUGIN_IDS.includes(id)) problems.push(`The id ${id} belongs to a plugin that ships with Ardia; pick another.`);
  else if (expectedId !== null && id !== expectedId) problems.push(`plugin.json changed its id from ${expectedId} to ${id}; keep ${expectedId}.`);
  if (typeof manifest.name !== "string" || manifest.name.trim() === "" || manifest.name.length > 80) {
    problems.push("plugin.json needs a name of at most 80 characters.");
  }
  const main = manifest.main;
  if (main !== undefined) {
    if (typeof main !== "string" || !ENTRY.test(main) || main.split("/").includes("..")) {
      problems.push("plugin.json main must be a relative .ts, .tsx, .js or .jsx path.");
    } else if (!byPath.has(main)) problems.push(`plugin.json main names ${main}, which isn't in the bundle.`);
  }
  const contributes = isObject(manifest.contributes) ? manifest.contributes : {};
  const capabilities = isObject(manifest.capabilities) ? manifest.capabilities : {};
  for (const view of [...viewsOf(contributes, "docks"), ...viewsOf(contributes, "slots")]) {
    if (!byPath.has(view)) problems.push(`plugin.json names the view ${view.slice(0, 80)}, which isn't in the bundle.`);
  }
  const docks = Array.isArray(contributes.docks) ? contributes.docks.length : 0;
  const slots = Array.isArray(contributes.slots) ? contributes.slots.length : 0;
  if (main === undefined && docks === 0 && slots === 0) problems.push("plugin.json needs main, a dock or a slot.");
  if ((docks > 0 || slots > 0) && capabilities.chrome !== true) problems.push("plugin.json has docks or slots, so it needs \"chrome\": true in capabilities.");
  if (Array.isArray(contributes.shortcuts) && contributes.shortcuts.length > 0 && capabilities.shortcuts !== true) {
    problems.push("plugin.json has shortcuts, so it needs \"shortcuts\": true in capabilities.");
  }
  if (Array.isArray(contributes.extensions) && contributes.extensions.length > 0 && capabilities.extensions !== true) {
    problems.push("plugin.json bundles an extension, so it needs \"extensions\": true in capabilities.");
  }
  const granted: string[] = [];
  for (const [key, value] of Object.entries(capabilities)) {
    if (value === false || value === null) continue;
    const label = CAPABILITY_LABELS[key];
    if (!label) {
      problems.push(`plugin.json asks for capabilities.${key.slice(0, 40)}, which Ardia doesn't know.`);
      continue;
    }
    const details = strings(value).filter((item) => item.length > 0);
    granted.push(details.length ? `${label} (${details.join(", ")})` : label);
    if (RISKY_CAPABILITIES.includes(key)) warnings.push(`It asks for ${label.toLowerCase()}.`);
  }
  access.push(granted.length ? `What it gets: ${granted.join("; ")}` : "What it gets: no special access");
  return validPluginId(id) ? id : null;
}

function checkBoost(byPath: Map<string, FileEntry>, problems: string[], warnings: string[]): { css: string; js: string } {
  for (const path of byPath.keys()) {
    if (!BOOST_FILES.includes(path)) problems.push(`A Boost has only boost.css and boost.js, not ${path.slice(0, 80)}.`);
  }
  const css = byPath.get("boost.css")?.content ?? "";
  const js = byPath.get("boost.js")?.content ?? "";
  if (css.trim() === "" && js.trim() === "") problems.push("The Boost has no CSS or JavaScript.");
  for (const [name, code] of [["boost.css", css], ["boost.js", js]]) {
    if (byteLength(code) > MAX_BOOST_BYTES) problems.push(`${name} is over ${MAX_BOOST_BYTES / 1024} KB, the most a Boost keeps.`);
  }
  if (js.trim() !== "") warnings.push("This Boost has JavaScript. It stays off until you read it and turn on Run JavaScript.");
  return { css, js };
}

export function validateBundle(bundle: Bundle, target: Target, options: { pluginId?: string | null } = {}): Checked {
  const problems: string[] = [];
  const access: string[] = [];
  const warnings: string[] = [];
  const allowed = TARGETS[target].extensions;
  for (const file of bundle.files) {
    const problem = pathProblem(file.path, allowed);
    if (problem) problems.push(problem);
  }
  const sizes = sizeProblems(bundle.files);
  problems.push(...sizes.problems);
  const byPath = fileMap(bundle.files, problems);
  let pluginId: string | null = null;
  let css = "";
  let js = "";
  if (problems.length === 0) {
    if (target === "extension") checkExtension(byPath, problems, access, warnings);
    else if (target === "plugin") pluginId = checkPlugin(byPath, problems, access, warnings, options.pluginId ?? null);
    else ({ css, js } = checkBoost(byPath, problems, warnings));
  }
  if (problems.length) {
    const shown = problems.slice(0, MAX_PROBLEMS);
    const more = problems.length > shown.length ? `\n- and ${problems.length - shown.length} more` : "";
    throw new BundleError(`The AI's ${TARGETS[target].noun} can't be used:\n- ${shown.join("\n- ")}${more}`);
  }
  const name = bundle.name || (target === "boost" ? "Boost" : TARGETS[target].noun);
  return { target, bundle: { ...bundle, name }, totalBytes: sizes.total, access, warnings, pluginId, css, js };
}
