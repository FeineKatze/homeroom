// The language of the UI: the system's, where there is one for it, or one chosen
// in Settings. Read texts as `i18n.t.…`, so that a change shows at once.

import { enUS } from "./en-US";

export type Messages = typeof enUS;

export const LANGUAGES = [{ id: "en-US", name: "English (US)", messages: enUS as Messages }] as const;

export type LanguageChoice = "system" | (typeof LANGUAGES)[number]["id"];

const KEY = "language";

function stored(): LanguageChoice {
  const value = globalThis.localStorage?.getItem(KEY);
  return LANGUAGES.find((l) => l.id === value)?.id ?? "system";
}

/** The first of the system's languages there is a catalog for, else English. */
function resolve(choice: LanguageChoice) {
  const wanted = choice === "system" ? (globalThis.navigator?.languages ?? []) : [choice];
  for (const tag of wanted) {
    const found =
      LANGUAGES.find((l) => l.id === tag) ?? LANGUAGES.find((l) => l.id.split("-")[0] === tag.split("-")[0]);
    if (found) return found;
  }
  return LANGUAGES[0];
}

const first = resolve(stored());
export const i18n = $state({ choice: stored(), id: first.id, t: first.messages });

function apply() {
  const language = resolve(i18n.choice);
  Object.assign(i18n, { id: language.id, t: language.messages });
  if (globalThis.document) document.documentElement.lang = language.id;
}

/** Remembered on this device only. */
export function chooseLanguage(choice: LanguageChoice) {
  globalThis.localStorage?.setItem(KEY, choice);
  i18n.choice = choice;
  apply();
}

apply();
