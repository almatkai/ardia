export type FileEntry = { path: string; content: string };
export type MadeTarget = "extension" | "boost" | "plugin";
export type Bundle = { name: string; summary: string; files: FileEntry[]; target?: MadeTarget };

const MADE_TARGETS: readonly string[] = ["extension", "boost", "plugin"];

export class BundleError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "BundleError";
  }
}

export const MAX_ANSWER_CHARS = 8 * 1024 * 1024;
const MAX_SCAN_STARTS = 24;

type Fields = { [key: string]: unknown };

function isObject(value: unknown): value is Fields {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function parsed(text: string): { ok: true; value: unknown } | { ok: false; error: string } {
  try {
    return { ok: true, value: JSON.parse(text) };
  } catch (error) {
    return { ok: false, error: error instanceof Error ? error.message : String(error) };
  }
}

export function fencedBlocks(text: string): string[] {
  const blocks: string[] = [];
  const fence = /(?:^|\n)[ \t]*```[ \t]*([A-Za-z0-9_-]*)[ \t]*\r?\n([\s\S]*?)\r?\n[ \t]*```[ \t]*(?=\r?\n|$)/g;
  let match: RegExpExecArray | null;
  while ((match = fence.exec(text)) !== null) {
    const language = match[1].toLowerCase();
    if (language === "" || language === "json" || language === "jsonc") blocks.push(match[2]);
  }
  return blocks;
}

export function closingBrace(text: string, start: number): number {
  let depth = 0;
  let inString = false;
  let escaped = false;
  for (let at = start; at < text.length; at++) {
    const ch = text[at];
    if (inString) {
      if (escaped) escaped = false;
      else if (ch === "\\") escaped = true;
      else if (ch === '"') inString = false;
      continue;
    }
    if (ch === '"') inString = true;
    else if (ch === "{") depth++;
    else if (ch === "}") {
      depth--;
      if (depth === 0) return at;
    }
  }
  return -1;
}

export function balancedObject(text: string, accept: (candidate: string) => boolean, limit = MAX_SCAN_STARTS): string | null {
  let from = 0;
  for (let tries = 0; tries < limit; tries++) {
    const start = text.indexOf("{", from);
    if (start < 0) return null;
    const end = closingBrace(text, start);
    if (end < 0) {
      from = start + 1;
      continue;
    }
    const candidate = text.slice(start, end + 1);
    if (accept(candidate)) return candidate;
    from = start + 1;
  }
  return null;
}

function looksLikeBundle(value: unknown): value is Fields {
  return isObject(value) && Array.isArray(value.files);
}

export function extractBundleJson(text: string): Fields {
  if (typeof text !== "string" || text.trim() === "") throw new BundleError("The AI sent an empty answer.");
  if (text.length > MAX_ANSWER_CHARS) throw new BundleError("The AI's answer is over 8 MB, too big to use.");
  let firstError = "";
  const tryText = (candidate: string, record = true): Fields | null => {
    const result = parsed(candidate.trim());
    if (!result.ok) {
      if (record && !firstError) firstError = result.error;
      return null;
    }
    return looksLikeBundle(result.value) ? result.value : null;
  };
  for (const block of fencedBlocks(text)) {
    const bundle = tryText(block);
    if (bundle) return bundle;
  }
  const whole = tryText(text, false);
  if (whole) return whole;
  const scanned = balancedObject(text, (candidate) => tryText(candidate, /^\{\s*"/.test(candidate)) !== null);
  const bundle = scanned === null ? null : tryText(scanned);
  if (bundle) return bundle;
  if (firstError) {
    throw new BundleError(`The AI's answer had a JSON bundle that doesn't parse (${firstError.slice(0, 160)}). Try again or refine the request.`);
  }
  throw new BundleError("The AI didn't answer with a file bundle. Try again, or pick another model.");
}

function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

export function parseBundle(answer: string): Bundle {
  const raw = extractBundleJson(answer);
  const files = raw.files as unknown[];
  const entries: FileEntry[] = [];
  files.forEach((item, index) => {
    if (!isObject(item)) throw new BundleError(`File ${index + 1} in the bundle isn't an object with a path and content.`);
    if (typeof item.path !== "string") throw new BundleError(`File ${index + 1} in the bundle has no path.`);
    if (typeof item.content !== "string") throw new BundleError(`${item.path.slice(0, 120)} in the bundle has no text content.`);
    entries.push({ path: item.path, content: item.content });
  });
  const name = text(raw.name).replace(/[\u0000-\u001f\u007f]+/g, " ").trim().slice(0, 80);
  const summary = text(raw.summary).replace(/[\u0000-\u0008\u000b-\u001f\u007f]+/g, " ").trim().slice(0, 2000);
  const bundle: Bundle = { name, summary, files: entries };
  if (typeof raw.target === "string" && MADE_TARGETS.includes(raw.target)) bundle.target = raw.target as MadeTarget;
  return bundle;
}

export function madeBundle(answer: string): (Bundle & { target: MadeTarget }) | null {
  if (!fencedBlocks(answer).length) return null;
  try {
    const bundle = parseBundle(answer);
    return bundle.target ? (bundle as Bundle & { target: MadeTarget }) : null;
  } catch {
    return null;
  }
}

export function withoutBundle(answer: string): string {
  const fence = /(?:^|\n)[ \t]*```[ \t]*(?:json|jsonc)?[ \t]*\r?\n[\s\S]*?\r?\n[ \t]*```[ \t]*(?=\r?\n|$)/g;
  return answer.replace(fence, "").trim();
}
