/**
 * Translation. Every user-facing string goes through here, and the instance name is a variable,
 * never a literal (ADR 0004).
 */
import i18next, { type FormatterModule, type i18n, type Resource } from "i18next";
import { initReactI18next } from "react-i18next";
import { served } from "../instance/served";
import { readCopy, type Copy } from "./copy";
import { placed } from "./direction";
import en from "./locales/en.json";

declare const __HUSHFIRE_COPY__: Copy | null;

/** The words the instance has of its own, checked by vite.config.ts or by the server. */
export const copy: Copy = __HUSHFIRE_COPY__ ?? readCopy(served().copy, (source) => source);

/** The bundled locales. */
export const resources = { en: { translation: en } } as const;

/**
 * What's put in every message: numbers as its language writes them, such as 1,250 in English and 1.250 in
 * German, and words kept in their place if they're written the other way.
 */
const values: FormatterModule = {
  type: "formatter",
  init: () => undefined,
  add: () => undefined,
  addCached: () => undefined,
  format: (value: unknown, _format, language) =>
    typeof value === "number"
      ? new Intl.NumberFormat([language ?? "en", "en"]).format(value)
      : typeof value === "string"
        ? placed(value, language ?? "en")
        : (value as string),
};

/** The bundled messages, with an instance's own words in place of some of them. */
function messagesWith(own: Copy): Resource {
  const messages: Resource = structuredClone(resources);
  for (const [language, words] of Object.entries(own)) {
    for (const [key, value] of Object.entries(words)) {
      const path = ["translation", ...key.split(".")];
      const last = path.pop() ?? key;
      let at = (messages[language] ??= {});
      for (const part of path) at = (at[part] ??= {}) as ResourceKeys;
      at[last] = value;
    }
  }
  return messages;
}

interface ResourceKeys {
  [key: string]: string | ResourceKeys;
}

/** What the instance calls something, in the language it uses, such as `pt-BR`, or else `pt`. */
function called(own: Copy, locale: string, name: "narrator" | "space" | "group") {
  const tried = [locale, locale.split("-")[0] ?? locale, "en"];
  const found = tried.map((language) => own[language]).find((words) => words?.[`words.${name}`]);
  return {
    one: found?.[`words.${name}`] ?? en.words[name],
    several: found?.[`words.${name}s`] ?? en.words[`${name}s`],
  };
}

/** The words a message can put in. Those that start with a capital are for the start of a sentence. */
function wordsIn(own: Copy, locale: string) {
  const starting = (word: string) => word.replace(/^./u, (first) => first.toUpperCase());
  const narrator = called(own, locale, "narrator");
  const space = called(own, locale, "space");
  const group = called(own, locale, "group");
  return {
    narratorWord: narrator.one,
    narratorsWord: narrator.several,
    spaceWord: space.one,
    spacesWord: space.several,
    SpaceWord: starting(space.one),
    SpacesWord: starting(space.several),
    groupWord: group.one,
    groupsWord: group.several,
    GroupWord: starting(group.one),
    GroupsWord: starting(group.several),
  };
}

/**
 * Creates and initialises an i18next instance for one instance name and locale, with the words
 * the instance has of its own.
 */
export function createI18n(instanceName: string, locale: string, own: Copy = {}): i18n {
  const instance = i18next.createInstance();
  void instance
    .use(initReactI18next)
    .use(values)
    .init({
      resources: messagesWith(own),
      lng: locale,
      fallbackLng: "en",
      initAsync: false,
      interpolation: {
        escapeValue: false,
        alwaysFormat: true,
        defaultVariables: { instance: instanceName, ...wordsIn(own, locale) },
      },
      returnNull: false,
    });
  return instance;
}
