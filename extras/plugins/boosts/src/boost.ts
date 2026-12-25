export type Look = {
  font: string | null;
  accent: string | null;
  background: string | null;
  text: string | null;
  invert: boolean;
};

export type Boost = {
  site: string;
  enabled: boolean;
  css: string;
  js: string;
  jsEnabled: boolean;
  jsWorld: "ISOLATED" | "MAIN";
  zaps: string[];
  look: Look;
  updatedAt: number;
};

export function emptyBoost(site: string, now: number): Boost {
  return {
    site, enabled: true, css: "", js: "", jsEnabled: false, jsWorld: "ISOLATED",
    zaps: [], look: { font: null, accent: null, background: null, text: null, invert: false }, updatedAt: now,
  };
}

function isIp(host: string): boolean {
  return host.startsWith("[") || /^\d+\.\d+\.\d+\.\d+$/.test(host);
}

const HTTP_AUTHORITY = /^https?:\/\/(?:[^/?#@]*@)?(\[[^\]/?#]+\]|[^\s%/:<>?#@[\\\]^|]+)(?::(\d*))?(?=[/?#]|$)/i;
const LAST_PORT = 65535;

export function siteOf(url: string): string | null {
  const authority = HTTP_AUTHORITY.exec(url.trim());
  if (!authority || Number(authority[2] ?? 0) > LAST_PORT) return null;
  const host = authority[1].toLowerCase().replace(/^www\./, "");
  if (host !== "localhost" && !isIp(host)) return host || null;
  if (authority[2]) return `${host}:${authority[2]}`;
  return host === "localhost" ? host : null;
}

export function matchesFor(site: string): string[] {
  const host = site.replace(/:\d+$/, "");
  if (host === "localhost" || isIp(host)) return [`http://${host}/*`];
  return [`https://${site}/*`, `https://*.${site}/*`, `http://${site}/*`, `http://*.${site}/*`];
}

function slugFor(site: string): string {
  let hash = 0x811c9dc5;
  for (const byte of new TextEncoder().encode(site)) {
    hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  }
  const slug = site.toLowerCase().replace(/[^a-z0-9-]/g, "-").slice(0, 45);
  return `${slug}-${hash.toString(16).padStart(8, "0")}`;
}

export function styleIdFor(site: string): string {
  return `boost-s-${slugFor(site)}`;
}

export function scriptIdFor(site: string): string {
  return `boost-j-${slugFor(site)}`;
}

export function lookCss(look: Look): string {
  const rules: string[] = [];
  if (look.font) rules.push(`html, body, body * { font-family: ${JSON.stringify(look.font)} !important; }`);
  if (look.accent) rules.push(`html { accent-color: ${look.accent} !important; }`);
  if (look.background) rules.push(`html, body { background-color: ${look.background} !important; }`);
  if (look.text) rules.push(`html, body, body * { color: ${look.text} !important; }`);
  if (look.invert) {
    rules.push("html { filter: invert(1) hue-rotate(180deg) !important; }");
    rules.push("img, video, picture, canvas { filter: invert(1) hue-rotate(180deg) !important; }");
  }
  return rules.length ? `${rules.join("\n")}\n` : "";
}

export function zapCss(zaps: string[]): string {
  return zaps.map((zap) => `${zap} { display: none !important; }\n`).join("");
}

export function compileCss(boost: Boost): string {
  return `${boost.css}${boost.css && !boost.css.endsWith("\n") ? "\n" : ""}${lookCss(boost.look)}${zapCss(boost.zaps)}`;
}

export function isActive(boost: Boost, globalOn: boolean): boolean {
  return boost.enabled && globalOn;
}
