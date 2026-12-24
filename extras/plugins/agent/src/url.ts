export type ParsedUrl = { protocol: string; username: string; password: string; hostname: string; port: string; host: string; pathname: string };

const DEFAULT_PORTS: Record<string, string> = { "http:": "80", "https:": "443", "ws:": "80", "wss:": "443", "ftp:": "21" };
const SPECIAL = new Set(["http:", "https:", "ws:", "wss:", "ftp:", "file:"]);
const FORBIDDEN_HOST = /[\s#%/:<>?@[\\\]^|]/;

const NON_ASCII = /[^\x00-\x7f]/;

function digit(value: number): string {
  return String.fromCharCode(value + 22 + (value < 26 ? 75 : 0));
}

function adapt(delta: number, points: number, first: boolean): number {
  let scaled = first ? Math.floor(delta / 700) : delta >> 1;
  scaled += Math.floor(scaled / points);
  let k = 0;
  while (scaled > 455) {
    scaled = Math.floor(scaled / 35);
    k += 36;
  }
  return k + Math.floor((36 * scaled) / (scaled + 38));
}

function punycode(label: string): string {
  const points = Array.from(label, (char) => char.codePointAt(0) ?? 0);
  const basic = points.filter((point) => point < 0x80);
  let out = String.fromCharCode(...basic);
  if (basic.length) out += "-";
  let n = 128;
  let delta = 0;
  let bias = 72;
  let handled = basic.length;
  while (handled < points.length) {
    const next = Math.min(...points.filter((point) => point >= n));
    delta += (next - n) * (handled + 1);
    n = next;
    for (const point of points) {
      if (point < n) delta += 1;
      if (point !== n) continue;
      let q = delta;
      for (let k = 36; ; k += 36) {
        const t = k <= bias ? 1 : k >= bias + 26 ? 26 : k - bias;
        if (q < t) break;
        out += digit(t + ((q - t) % (36 - t)));
        q = Math.floor((q - t) / (36 - t));
      }
      out += digit(q);
      bias = adapt(delta, handled + 1, handled === basic.length);
      delta = 0;
      handled += 1;
    }
    delta += 1;
    n += 1;
  }
  return out;
}

function asciiHost(hostname: string): string {
  if (!NON_ASCII.test(hostname)) return hostname;
  return hostname
    .normalize("NFC")
    .split(".")
    .map((label) => (NON_ASCII.test(label) ? `xn--${punycode(label)}` : label))
    .join(".");
}

function hostAndPort(hostport: string): { hostname: string; port: string } | null {
  if (hostport.startsWith("[")) {
    const close = hostport.indexOf("]");
    if (close < 0) return null;
    const after = hostport.slice(close + 1);
    if (after && !after.startsWith(":")) return null;
    return { hostname: hostport.slice(0, close + 1).toLowerCase(), port: after.slice(1) };
  }
  const colon = hostport.lastIndexOf(":");
  if (colon < 0) return { hostname: hostport.toLowerCase(), port: "" };
  return { hostname: hostport.slice(0, colon).toLowerCase(), port: hostport.slice(colon + 1) };
}

export function parseUrl(raw: string): ParsedUrl | null {
  const text = raw.trim();
  const scheme = /^([A-Za-z][A-Za-z0-9+.-]*):/.exec(text);
  if (!scheme) return null;
  const protocol = `${scheme[1].toLowerCase()}:`;
  const special = SPECIAL.has(protocol);
  const rest = special ? text.slice(scheme[0].length).replace(/\\/g, "/") : text.slice(scheme[0].length);
  if (!rest.startsWith("//")) {
    if (special) return null;
    return { protocol, username: "", password: "", hostname: "", port: "", host: "", pathname: rest.replace(/[?#].*$/, "") };
  }
  const afterSlashes = rest.slice(2);
  const end = afterSlashes.search(/[/?#]/);
  const authority = end < 0 ? afterSlashes : afterSlashes.slice(0, end);
  const tail = end < 0 ? "" : afterSlashes.slice(end);
  const at = authority.lastIndexOf("@");
  const userinfo = at < 0 ? "" : authority.slice(0, at);
  const split = hostAndPort(at < 0 ? authority : authority.slice(at + 1));
  if (!split) return null;
  const hostname = split.hostname.startsWith("[") ? split.hostname : asciiHost(split.hostname);
  if (!hostname && special && protocol !== "file:") return null;
  if (!hostname.startsWith("[") && FORBIDDEN_HOST.test(hostname)) return null;
  if (!/^\d*$/.test(split.port)) return null;
  let port = split.port === "" ? "" : String(Number(split.port));
  if (port !== "" && Number(port) > 65535) return null;
  if (port === DEFAULT_PORTS[protocol]) port = "";
  const colon = userinfo.indexOf(":");
  const username = colon < 0 ? userinfo : userinfo.slice(0, colon);
  const password = colon < 0 ? "" : userinfo.slice(colon + 1);
  const path = tail.replace(/[?#].*$/, "");
  const pathname = path || (special ? "/" : "");
  return { protocol, username, password, hostname, port, host: port ? `${hostname}:${port}` : hostname, pathname };
}
