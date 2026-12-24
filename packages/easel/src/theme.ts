import { useEffect, useSyncExternalStore } from "react";

export type ThemeChoice = "light" | "dark" | "system";

const KEY = "theme";
const dark = matchMedia("(prefers-color-scheme: dark)");
const listeners = new Set<() => void>();

function choice(): ThemeChoice {
  const saved = localStorage.getItem(KEY);
  return saved === "light" || saved === "dark" ? saved : "system";
}

function changed(): void {
  for (const listener of listeners) listener();
}

dark.addEventListener("change", changed);
addEventListener("storage", changed);

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function setTheme(next: ThemeChoice): void {
  if (next === "system") localStorage.removeItem(KEY);
  else localStorage.setItem(KEY, next);
  changed();
}

export function useTheme(): { choice: ThemeChoice; shown: "light" | "dark" } {
  const picked = useSyncExternalStore(subscribe, choice);
  const systemDark = useSyncExternalStore(subscribe, () => dark.matches);
  const shown = picked === "system" ? (systemDark ? "dark" : "light") : picked;
  useEffect(() => {
    document.documentElement.dataset.theme = shown;
  }, [shown]);
  return { choice: picked, shown };
}
