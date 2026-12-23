export type Target = "extension" | "boost" | "plugin";

export const TARGET_ORDER: readonly Target[] = ["extension", "boost", "plugin"];

export type TargetInfo = {
  label: string;
  noun: string;
  action: string;
  placeholder: string;
  extensions: readonly string[];
};

export const TARGETS: Record<Target, TargetInfo> = {
  extension: {
    label: "Extension",
    noun: "Chrome extension",
    action: "Install",
    placeholder: "Describe the extension, like “a toolbar button that copies the page title and address as Markdown”",
    extensions: ["json", "js", "mjs", "html", "css", "txt", "md", "svg"],
  },
  boost: {
    label: "Boost",
    noun: "Boost",
    action: "Apply",
    placeholder: "Describe how this site should look or behave, like “hide the sidebar and make the text bigger”",
    extensions: ["css", "js"],
  },
  plugin: {
    label: "Plugin",
    noun: "Ardia plugin",
    action: "Save",
    placeholder: "Describe the plugin, like “a right-side panel listing every tab with its memory use”",
    extensions: ["json", "ts", "tsx", "js", "jsx", "mjs", "css", "md", "txt", "svg"],
  },
};

export const BOOST_FILES: readonly string[] = ["boost.css", "boost.js"];

export const RESERVED_PLUGIN_IDS: readonly string[] = [
  "ai-maker",
  "cli",
  "boosts",
  "cloud-vault",
  "kitchen-sink",
  "opencode-sidechat",
  "zen-tiling-shell",
];

export const EXTENSIONS_FOLDER = "Ardia Extensions";

export function isTarget(value: unknown): value is Target {
  return value === "extension" || value === "boost" || value === "plugin";
}

function isIpv4(host: string): boolean {
  const octet = "(25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])";
  return new RegExp(`^${octet}(\\.${octet}){3}$`).test(host);
}

function validHost(host: string): boolean {
  return (
    host.length > 0 &&
    host.length <= 253 &&
    host.split(".").every((label) => label.length > 0 && label.length <= 63 && /^[a-z0-9-]+$/.test(label))
  );
}

export function siteOf(url: string | null | undefined): string | null {
  let parsed: URL;
  try {
    parsed = new URL((url ?? "").trim());
  } catch {
    return null;
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return null;
  const host = parsed.hostname.replace(/\.+$/, "").toLowerCase();
  const bare = host.startsWith("www.") ? host.slice(4) : host;
  if (!validHost(bare)) return null;
  const single = bare === "localhost" || isIpv4(bare);
  return single && parsed.port ? `${bare}:${parsed.port}` : bare;
}

export function slugOf(name: string, fallback: string): string {
  const slug = name
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48)
    .replace(/-+$/g, "");
  return slug || fallback;
}

export function validPluginId(id: string): boolean {
  return id.length > 0 && id.length <= 64 && /^[a-z0-9][a-z0-9-]*$/.test(id);
}

export function trimSlash(path: string): string {
  return path.length > 1 ? path.replace(/[\\/]+$/, "") : path;
}

export function joinPath(dir: string, relative: string): string {
  return `${trimSlash(dir)}/${relative}`;
}

export function parentOf(path: string): string {
  const at = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return at > 0 ? path.slice(0, at) : path;
}

export function inside(dir: string, path: string): boolean {
  const root = `${trimSlash(dir)}/`;
  return path.startsWith(root) && path.length > root.length && !path.slice(root.length).split(/[\\/]/).includes("..");
}

export function tildePath(path: string, home: string | null): string {
  if (!home) return path;
  const root = trimSlash(home);
  return path === root ? "~" : path.startsWith(`${root}/`) ? `~${path.slice(root.length)}` : path;
}

export function fileUrl(path: string): string {
  const unix = path.replace(/\\/g, "/");
  const rooted = unix.startsWith("/") ? unix : `/${unix}`;
  return `file://${rooted.split("/").map((part, index) => (index === 1 && /^[A-Za-z]:$/.test(part) ? part : encodeURIComponent(part))).join("/")}/`;
}
