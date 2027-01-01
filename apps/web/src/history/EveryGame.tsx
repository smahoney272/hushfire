import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { YourGame } from "../spaces/generated/protocol";
import type { GameNames } from "./useGameNames";

/** How many more are shown at a time. */
const page = 10;

interface EveryGameProps {
  games: readonly YourGame[];
  names: GameNames;
  onLeave: (id: string) => void;
}

/** Each game, the latest first, with a way out of it. */
export function EveryGame({ games, names, onLeave }: EveryGameProps) {
  const { t, i18n } = useTranslation();
  const [shown, setShown] = useState(page);
  const day = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long" });
  const was = ({ game, ended }: YourGame) => {
    if (!ended) return t("history.each.ranIt");
    const { name } = names.wording(game);
    const role = ended.role === null ? null : name("role", ended.role);
    const side = ended.side === null ? null : name("team", ended.side);
    if (role !== null && side !== null) return t("history.each.wasOn", { role, side });
    if (role !== null) return t("history.each.was", { role });
    return side === null ? "" : t("history.each.on", { side });
  };
  const went = ({ ended, drawn }: YourGame) => {
    if (drawn) return t("history.each.drawn");
    if (!ended) return "";
    return t(ended.won ? "history.each.won" : "history.each.lost");
  };
  return (
    <section className="spaces__part">
      <h2 className="hf-heading">{t("history.each.title")}</h2>
      <ul className="history__rows">
        {games.slice(0, shown).map((each) => {
          const title = names.title(each.game);
          const on = day.format(each.started_at * 1000);
          return (
            <li key={each.id} className="history__each">
              <div>
                <p>
                  <strong>{title}</strong>
                </p>
                <p className="hf-small board__muted">{on}</p>
                <p>
                  {was(each)} {went(each)}
                </p>
                <p className="hf-small board__muted">
                  {t("history.each.size", {
                    people: t("history.each.players", { count: each.players }),
                    minutes: t("history.each.minutes", { count: Math.max(1, each.minutes) }),
                  })}
                </p>
              </div>
              <div className="board__buttons">
                {each.recap ? (
                  <Link
                    to="/you/games/$game"
                    params={{ game: each.id }}
                    className="hf-button hf-button--secondary"
                    aria-label={t("recap.openOne", { game: title, day: on })}
                  >
                    {t("recap.open")}
                  </Link>
                ) : null}
                <Button
                  aria-label={t("history.each.leaveOne", { game: title, day: on })}
                  onClick={() => onLeave(each.id)}
                >
                  {t("history.each.leave")}
                </Button>
              </div>
            </li>
          );
        })}
      </ul>
      {games.length > shown ? (
        <div className="board__buttons">
          <Button onClick={() => setShown(shown + page)}>{t("history.each.more")}</Button>
        </div>
      ) : null}
    </section>
  );
}
