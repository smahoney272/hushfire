import { Link } from "@tanstack/react-router";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchOwnSeats } from "./api";
import type { ListingView } from "./generated/protocol";
import { useListingWords } from "./words";

const short = ({ mine, seat, stands_by, still_coming }: ListingView) => {
  if (mine || seat === null || seat === "refused" || seat === "declined") return "mine";
  if (still_coming === false) return "check";
  return stands_by && seat === "waiting" ? "standby" : seat;
};

/** The games someone runs, has a chair in, waits for or asked for one. */
export function YourGames() {
  const { t } = useTranslation();
  const words = useListingWords();
  const id = useId();
  const [found, setFound] = useState<{ games: ListingView[]; now: number }>();
  // Nothing is said if they can't be fetched: the games below say what's wrong.
  useEffect(() => {
    void fetchOwnSeats().then((answer) => {
      if (answer.ok) setFound({ games: answer.value, now: Date.now() / 1000 });
    });
  }, []);
  if (!found || found.games.length === 0) return null;
  return (
    <section className="directory__saved" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-heading">
        {t("directory.seat.yours")}
      </h2>
      <ul>
        {found.games.map((game) => (
          <li key={game.id}>
            <Link to="/games/$listing" params={{ listing: game.id }} lang={game.says.language}>
              {game.says.title}
            </Link>
            <p>
              {t(`directory.seat.short.${short(game)}`, {
                when: words.starts(game.starts_at, found.now),
                until: words.at(game.until ?? found.now, found.now),
                count: game.turn ?? 1,
              })}
              {game.room === null ? null : <> {t("directory.room.now.open")}</>}
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}
