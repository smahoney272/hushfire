import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SeatId, SideRooms } from "../generated/protocol";
import { newsOf } from "./news";

/** How many of the latest stay for a screen reader that's still reading. */
const KEPT = 3;

/** Reads out what happens in side rooms that concerns this person. The screen shows it too. */
export function SideNewsLog({
  side,
  namesOf,
}: {
  side: SideRooms;
  namesOf: (seats: SeatId[]) => string;
}) {
  const { t } = useTranslation();
  const last = useRef(side);
  const [aloud, setAloud] = useState<{ id: number; text: string }[]>([]);
  useEffect(() => {
    const news = newsOf(last.current, side);
    last.current = side;
    if (news.length === 0) return;
    const texts = news.map((it) => {
      const { what } = it;
      switch (what) {
        case "back":
        case "closing":
        case "ending":
          return t(`side.news.${what}`);
        case "waiting":
        case "turnedAway":
          return t(`side.news.${what}`, { room: it.room });
        case "asked":
        case "inside":
        case "knocks":
        case "came":
        case "went":
          return t(`side.news.${what}`, { names: namesOf(it.who), count: it.who.length });
      }
    });
    setAloud((before) => {
      const from = (before.at(-1)?.id ?? 0) + 1;
      return [...before, ...texts.map((text, n) => ({ id: from + n, text }))].slice(-KEPT);
    });
  }, [namesOf, side, t]);
  return (
    <div className="hf-visually-hidden" role="log" aria-label={t("side.news.title")}>
      {aloud.map(({ id, text }) => (
        <p key={id}>{text}</p>
      ))}
    </div>
  );
}
