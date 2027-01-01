import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import type { Answer } from "../spaces/api";
import type { SpaceStats } from "../spaces/generated/protocol";
import { SpaceProblem } from "../spaces/SpaceProblem";
import { fetchSpaceStats } from "./api";
import { Part } from "./Part";
import { Rows } from "./Rows";
import { useGameNames } from "./useGameNames";
import "../board/board.css";
import "../spaces/spaces.css";
import "./history.css";

/** What's at `/spaces/$space/stats`: what a space's games add up to, for whoever moderates it. */
export function SpaceStatsRoute() {
  const space = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <SpaceStatsScreen key={space} space={space} />;
}

function SpaceStatsScreen({ space }: { space: string }) {
  const { t } = useTranslation();
  usePageTitle(t("spaceStats.title"));
  const [found, setFound] = useState<Answer<SpaceStats>>();
  const load = useCallback(() => void fetchSpaceStats(space).then(setFound), [space]);
  useEffect(load, [load]);
  return (
    <div className="board">
      <h1 className="hf-title">{t("spaceStats.title")}</h1>
      {found?.ok ? (
        <SpaceNumbers stats={found.value} />
      ) : !found ? (
        <p role="status">{t("spaceStats.loading")}</p>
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

/** Every number is in words beside its bar, and none of them is about one person. */
function SpaceNumbers({ stats }: { stats: SpaceStats }) {
  const { t, i18n } = useTranslation();
  const { weeks, games, members, joined, active, turnout } = stats;
  const names = useGameNames(games);
  const percent = new Intl.NumberFormat(i18n.language, { style: "percent" });
  const busiest = Math.max(1, ...weeks);
  const [most] = games;
  const seats = turnout ? turnout.came + turnout.gave_up + turnout.absent : 0;
  const came = [
    ["came", turnout?.came ?? 0],
    ["gaveUp", turnout?.gave_up ?? 0],
    ["absent", turnout?.absent ?? 0],
  ] as const;
  return (
    <>
      <p className="history__narrow">{t("spaceStats.who")}</p>
      <Part title={t("spaceStats.weeks")}>
        <Rows
          rows={weeks.map((count, ago) => ({
            key: String(ago),
            what: <p>{ago === 0 ? t("spaceStats.lately") : t("spaceStats.ago", { count: ago })}</p>,
            said: count === 0 ? t("history.monthsNone") : t("history.games", { count }),
            share: count / busiest,
          }))}
        />
      </Part>
      {most ? (
        <Part title={t("spaceStats.games")}>
          <Rows
            rows={games.map(({ game, setup, games: count }) => ({
              key: `${game} ${setup ?? ""}`,
              what: (
                <p>
                  {setup === null
                    ? names.title(game)
                    : t("history.inGame", { name: setup, game: names.title(game) })}
                </p>
              ),
              said: t("history.games", { count }),
              share: count / most.games,
            }))}
          />
        </Part>
      ) : null}
      <Part title={t("spaceStats.people")}>
        <ul className="spaces__list">
          <li>{t("spaceStats.members", { count: members })}</li>
          <li>{t("spaceStats.joined", { count: joined })}</li>
          <li>
            {active === null
              ? t("spaceStats.activeFew")
              : t("spaceStats.active", { count: active })}
          </li>
        </ul>
        <p className="hf-small board__muted">{t("spaceStats.activeHelp")}</p>
      </Part>
      <Part title={t("spaceStats.turnout")}>
        {turnout ? (
          <Rows
            rows={came.map(([key, count]) => ({
              key,
              what: <p>{t(`spaceStats.became.${key}`)}</p>,
              said: t("spaceStats.of", {
                times: count,
                seats,
                rate: percent.format(count / seats),
              }),
              share: count / seats,
            }))}
          />
        ) : (
          <p>{t("spaceStats.turnoutFew")}</p>
        )}
      </Part>
    </>
  );
}
