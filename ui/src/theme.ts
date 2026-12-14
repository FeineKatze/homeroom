// Which theme is shown. To add one: a file in styles/themes/ with a
// `:root[data-theme="<id>"]` block, its import in main.ts, a line in THEMES and
// its name under `settings.themes` in every language.

export const THEMES = [
  { id: "light" },
  { id: "dark" },
] as const;

/** A theme's id, or following the system between light and dark. */
export type ThemeChoice = "system" | (typeof THEMES)[number]["id"];

const KEY = "theme";
const darkQuery = () => globalThis.matchMedia?.("(prefers-color-scheme: dark)");

export function themeChoice(): ThemeChoice {
  const stored = globalThis.localStorage?.getItem(KEY);
  return THEMES.find((t) => t.id === stored)?.id ?? "system";
}

function apply() {
  const choice = themeChoice();
  document.documentElement.dataset.theme =
    choice === "system" ? (darkQuery()?.matches ? "dark" : "light") : choice;
}

/** Remembered on this device only. */
export function chooseTheme(choice: ThemeChoice) {
  globalThis.localStorage?.setItem(KEY, choice);
  apply();
}

/** Show the chosen theme, and keep up with the system setting. */
export function startTheme() {
  apply();
  darkQuery()?.addEventListener("change", apply);
}
