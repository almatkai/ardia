export function languageFor(wanted: readonly string[], known: readonly string[]): string {
  for (const tag of wanted) {
    const exact = known.find((code) => code.toLowerCase() === tag.toLowerCase());
    if (exact) return exact;
    const base = tag.split("-")[0]?.toLowerCase();
    const near = known.find((code) => code.split("-")[0]?.toLowerCase() === base);
    if (near) return near;
  }
  return "en";
}
