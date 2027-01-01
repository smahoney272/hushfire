import type { Line } from "@hushfire/engine";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TableWords } from "../../board/words";

/** How long news stays on a stream after the last of it, in milliseconds. */
export const stays = 15_000;
/** The most of it at once, the latest. */
const most = 5;

/** What everyone has just been told, such as who died in the night, on a card that goes away (ADR 0167). */
export function Lately({ lines, words }: { lines: readonly Line[]; words: TableWords }) {
  const { t } = useTranslation();
  const open = lines.filter(({ to }) => to.length === 0);
  // Whatever there was when the overlay opened is old news.
  const [seen, setSeen] = useState(open.length);
  const { length } = open;
  useEffect(() => {
    if (length === seen) return;
    const gone = setTimeout(() => setSeen(length), length > seen ? stays : 0);
    return () => clearTimeout(gone);
  }, [length, seen]);
  const news = open.slice(seen).slice(-most);
  if (news.length === 0) return null;
  return (
    <section
      key={seen}
      className="overlay__part overlay__news hf-paper"
      aria-label={t("overlay.parts.news")}
    >
      {news.map(({ text }, at) => (
        <p key={seen + at} className="hf-heading">
          {words.wording.say(text)}
        </p>
      ))}
    </section>
  );
}
