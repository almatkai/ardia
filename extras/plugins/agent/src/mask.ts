export const BULLET = "•";

export function masked(secret: string): string {
  return BULLET.repeat(secret.length);
}

export function maskedEdit(secret: string, shown: string): string {
  let head = 0;
  while (head < shown.length && shown[head] === BULLET) head++;
  if (head === shown.length) return secret.slice(0, Math.min(head, secret.length));
  let tail = 0;
  while (tail < shown.length - head && shown[shown.length - 1 - tail] === BULLET) tail++;
  const typed = shown.slice(head, shown.length - tail).split(BULLET).join("");
  const keptHead = Math.min(head, secret.length);
  const keptTail = Math.min(tail, secret.length - keptHead);
  return secret.slice(0, keptHead) + typed + (keptTail > 0 ? secret.slice(secret.length - keptTail) : "");
}

export function keyHint(secret: string | null): string {
  const key = (secret ?? "").trim();
  if (!key) return "No key saved";
  if (key.length < 12) return `Key saved (${BULLET.repeat(8)})`;
  const prefix = /^(sk-ant-|sk-or-v1-|sk-or-|sk-proj-|sk-|AIza)/.exec(key)?.[0] ?? "";
  return `Key saved (${prefix}${BULLET.repeat(8)}${key.slice(-4)})`;
}

export function sizeLabel(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
