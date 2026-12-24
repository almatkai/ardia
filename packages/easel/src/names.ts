export const UNTITLED = "Untitled Easel";
const MAX_NAME = 120;

export function cleanName(text: string): string {
  const name = text.replace(/\s+/g, " ").trim().slice(0, MAX_NAME).trim();
  return name || UNTITLED;
}

export function nextUntitled(taken: readonly string[]): string {
  const names = new Set(taken);
  if (!names.has(UNTITLED)) return UNTITLED;
  let count = 2;
  while (names.has(`${UNTITLED} ${count}`)) count += 1;
  return `${UNTITLED} ${count}`;
}

export function copyName(name: string, taken: readonly string[]): string {
  const names = new Set(taken);
  const base = `${name} copy`;
  if (!names.has(base)) return base;
  let count = 2;
  while (names.has(`${base} ${count}`)) count += 1;
  return `${base} ${count}`;
}

export function editedAgo(at: number, now: number, locale?: string): string {
  const minutes = Math.round((at - now) / 60_000);
  const format = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  if (minutes > -1) return "Just now";
  if (minutes > -60) return format.format(minutes, "minute");
  const hours = Math.round(minutes / 60);
  if (hours > -24) return format.format(hours, "hour");
  const days = Math.round(hours / 24);
  if (days > -30) return format.format(days, "day");
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(at);
}
