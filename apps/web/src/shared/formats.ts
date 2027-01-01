/** Writing lists and numbers as a language does. Times are in useWhen.ts. */
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

/** How a list is joined: "a, b and c", "a, b or c", or side by side, "a, b, c". */
export type Joined = "and" | "or" | "beside";

const types = { and: "conjunction", or: "disjunction", beside: "unit" } as const;

/** Joins these as a list in a language. */
export const listIn = (language: string, items: readonly string[], joined: Joined): string =>
  new Intl.ListFormat([language, "en"], { type: types[joined] }).format(items);

/** Minutes and seconds left, such as 1:05, in a language's own digits. */
export function clockIn(language: string, seconds: number): string {
  const digits = (value: number, least: number) =>
    new Intl.NumberFormat([language, "en"], {
      minimumIntegerDigits: least,
      useGrouping: false,
    }).format(value);
  return `${digits(Math.floor(seconds / 60), 1)}:${digits(seconds % 60, 2)}`;
}

/** The two largest parts of a long time, such as "2 days, 3 hours" or "1 hour, 5 minutes". */
export function longIn(language: string, seconds: number): string {
  const parts = [
    ["day", Math.floor(seconds / 86_400)],
    ["hour", Math.floor(seconds / 3600) % 24],
    ["minute", Math.floor(seconds / 60) % 60],
  ] as const;
  const from = parts.findIndex(([, count]) => count > 0);
  const shown = parts.slice(Math.max(0, from), Math.max(0, from) + 2);
  const words = shown
    .filter(([, count]) => count > 0)
    .map(([unit, count]) =>
      new Intl.NumberFormat([language, "en"], {
        style: "unit",
        unit,
        unitDisplay: "long",
      }).format(count),
    );
  return listIn(language, words, "beside");
}

/** Joins lists in the app's language. */
export function useList(): (items: readonly string[], joined?: Joined) => string {
  const { i18n } = useTranslation();
  const { language } = i18n;
  return useMemo(
    () =>
      (items, joined = "and") =>
        listIn(language, items, joined),
    [language],
  );
}
