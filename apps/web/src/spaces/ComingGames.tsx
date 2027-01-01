import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import { fetchComing, spaceAt } from "./api";
import type { ComingGame } from "./generated/protocol";

/** The listed games a space has coming up, with those it features first. */
export function ComingGames({ space }: { space: string }) {
  const { t } = useTranslation();
  const when = useWhen();
  const [games, setGames] = useState<ComingGame[]>([]);
  useEffect(() => {
    let gone = false;
    void fetchComing(spaceAt(space)).then((answer) => {
      if (!gone && answer.ok) setGames(answer.value);
    });
    return () => {
      gone = true;
    };
  }, [space]);
  if (games.length === 0) return null;
  return (
    <>
      <h3 className="hf-subheading">{t("spaces.games.coming.title")}</h3>
      <ul className="spaces__list">
        {games.map((game) => (
          <li key={game.id}>
            <span>
              <Link to="/games/$listing" params={{ listing: game.id }} lang={game.language}>
                {game.title}
              </Link>
              {game.featured ? <strong> · {t("spaces.games.coming.featured")}</strong> : null}
              {game.live ? <strong> · {t("directory.stream.live")}</strong> : null}
              <span className="hf-small board__muted">
                {" "}
                {t("spaces.games.coming.about", {
                  when: when(game.starts_at),
                  name: game.by,
                  count: game.free,
                })}
              </span>
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}
