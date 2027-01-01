import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import type { Answer } from "../spaces/api";
import type { GameThere } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { fetchGamesThere } from "./api";
import { useGameNames } from "./useGameNames";
import "../board/board.css";
import "../spaces/spaces.css";
import "./history.css";

/** What's at `/spaces/$space/games`: the games its members can look back on. */
export function GamesThereRoute() {
  const space = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <GamesThereScreen key={space} space={space} />;
}

function GamesThereScreen({ space }: { space: string }) {
  const { t } = useTranslation();
  usePageTitle(t("recap.there.title"));
  const [found, setFound] = useState<Answer<GameThere[]>>();
  const load = useCallback(() => void fetchGamesThere(space).then(setFound), [space]);
  useEffect(load, [load]);
  return (
    <div className="board">
      <h1 className="hf-title">{t("recap.there.title")}</h1>
      {found?.ok ? (
        <Games space={space} games={found.value} />
      ) : !found ? (
        <p role="status">{t("recap.there.loading")}</p>
      ) : (
        <SpaceProblem reason={found.reason} onRetry={load} />
      )}
      <div className="board__buttons">
        <Link to="/spaces/$space" params={{ space }} className="hf-button hf-button--secondary">
          {t("person.toSpace")}
        </Link>
      </div>
    </div>
  );
}

function Games({ space, games }: { space: string; games: GameThere[] }) {
  const { t, i18n } = useTranslation();
  const { title } = useGameNames(games);
  const day = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long" });
  if (games.length === 0) return <p>{t("recap.there.none")}</p>;
  return (
    <ul className="history__rows">
      {games.map(({ id, game, group, players, minutes, started_at }) => {
        const on = day.format(started_at * 1000);
        return (
          <li key={id} className="history__each">
            <div>
              <p>
                <strong>{title(game)}</strong>
              </p>
              <p className="hf-small board__muted">{on}</p>
              {group === null ? null : <p>{t("recap.there.group", { name: group })}</p>}
              <p className="hf-small board__muted">
                {t("history.each.size", {
                  people: t("history.each.players", { count: players }),
                  minutes: t("history.each.minutes", { count: Math.max(1, minutes) }),
                })}
              </p>
            </div>
            <Link
              to="/spaces/$space/games/$game"
              params={{ space, game: id }}
              className="hf-button hf-button--secondary"
              aria-label={t("recap.openOne", { game: title(game), day: on })}
            >
              {t("recap.open")}
            </Link>
          </li>
        );
      })}
    </ul>
  );
}
