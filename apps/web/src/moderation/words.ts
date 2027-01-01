import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchWords } from "./api";
import type { Category, MeasureKind, StatementWords } from "./generated/protocol";

/** The app's own words for something. A name and a photo have the same whatever the rule. */
const own = (kind: MeasureKind | null, rule: Category) =>
  kind === "force-rename"
    ? "moderation.usual.name"
    : kind === "remove-photo"
      ? "moderation.usual.photo"
      : (`moderation.usual.${rule}` as const);

/** What a moderator can start a statement from: an operator's words for just this, then for the rule, or the app's own. */
export function wordsFor(
  saved: readonly StatementWords[],
  kind: MeasureKind | null,
  rule: Category,
): { words: string } | { key: ReturnType<typeof own> } {
  const chosen = (of: MeasureKind | null) =>
    saved.find((one) => one.kind === of && one.rule === rule);
  const special = kind === "force-rename" || kind === "remove-photo";
  const found = chosen(kind) ?? (special ? undefined : chosen(null));
  return found ? { words: found.words } : { key: own(kind, rule) };
}

/** Finds the words to start a statement from, in the app's language. Until they've come, they're the app's own. */
export function useWords(): (kind: MeasureKind | null, rule: Category) => string {
  const { t, i18n } = useTranslation();
  const { language } = i18n;
  const [saved, setSaved] = useState<StatementWords[]>([]);
  useEffect(() => {
    let live = true;
    void fetchWords(language).then((answer) => {
      if (live && answer.ok) setSaved(answer.value);
    });
    return () => {
      live = false;
    };
  }, [language]);
  return (kind, rule) => {
    const found = wordsFor(saved, kind, rule);
    return "words" in found ? found.words : t(found.key);
  };
}
