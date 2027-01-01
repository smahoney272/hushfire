import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { RolePicture } from "../role-sheet/RolePicture";
import type { YourGame } from "../spaces/generated/protocol";
import { Part } from "./Part";
import { Rows, type RowData } from "./Rows";
import { statsOf, type Counted, type InGame, type Stats } from "./stats";
import type { GameNames } from "./useGameNames";

/** The most of anything listed. The rest are in the list of every game. */
const most = 10;

interface DashboardProps {
  games: readonly YourGame[];
  people: readonly string[];
  names: GameNames;
}

/** What someone's games add up to. Every number is in words, and none of it scores or ranks them. */
export function Dashboard({ games, people, names }: DashboardProps) {
  const { t, i18n } = useTranslation();
  const stats = statsOf(games);
  const month = new Intl.DateTimeFormat(i18n.language, { month: "long", year: "numeric" });
  const percent = new Intl.NumberFormat(i18n.language, { style: "percent" });
  const counted = (count: number) => t("history.games", { count });
  const several = new Set(games.map(({ game }) => game)).size > 1;
  /** A role or side, with its game's name when they're looking at more than one. */
  const named = (kind: string, { game, name }: InGame) => {
    const word = names.wording(game).name(kind, name);
    return several ? t("history.inGame", { name: word, game: names.title(game) }) : word;
  };
  const rows = <T,>(all: readonly Counted<T>[], what: (one: T) => string): RowData[] =>
    all.slice(0, most).map((each) => ({
      key: what(each.what),
      what: <p>{what(each.what)}</p>,
      said: counted(each.games),
      share: each.games / (all[0]?.games ?? 1),
    }));
  const busiest = Math.max(1, ...stats.months.map((each) => each.games));
  return (
    <>
      <Summary stats={stats} names={names} />
      <Part title={t("history.months")}>
        <Rows
          rows={stats.months.map(({ what, games: count }) => ({
            key: what.toISOString(),
            what: <p>{month.format(what)}</p>,
            said: count === 0 ? t("history.monthsNone") : counted(count),
            share: count / busiest,
          }))}
        />
      </Part>
      {stats.sides.length > 0 ? (
        <Part title={t("history.sides")}>
          {stats.sides.some(({ rate }) => rate === undefined) ? (
            <p className="hf-small board__muted">{t("history.sidesHelp")}</p>
          ) : null}
          <Rows
            rows={stats.sides.map((side) => ({
              key: `${side.game} ${side.name}`,
              what: <p>{named("team", side)}</p>,
              said:
                side.rate === undefined
                  ? t("history.few", { games: counted(side.games) })
                  : t("history.won", {
                      wins: side.wins,
                      games: side.games,
                      rate: percent.format(side.rate / 100),
                    }),
              share: side.rate === undefined ? undefined : side.rate / 100,
            }))}
          />
        </Part>
      ) : null}
      {stats.roles.length > 0 ? (
        <Part title={t("history.roles")}>
          <Rows
            rows={stats.roles.map(({ what, games: count }) => ({
              key: `${what.game} ${what.name}`,
              what: (
                <>
                  <RolePicture
                    game={what.game}
                    role={what.name}
                    wording={names.wording(what.game)}
                  />
                  <p>{named("role", what)}</p>
                </>
              ),
              said: t("history.times", { count }),
              share: count / (stats.roles[0]?.games ?? 1),
            }))}
          />
        </Part>
      ) : null}
      {stats.games.length > 1 ? (
        <Part title={t("history.gamesPlayed")}>
          <Rows rows={rows(stats.games, names.title)} />
        </Part>
      ) : null}
      {stats.setups.length > 0 ? (
        <Part title={t("history.setups")}>
          <Rows
            rows={rows(stats.setups, ({ game, name }) =>
              several ? t("history.inGame", { name, game: names.title(game) }) : name,
            )}
          />
        </Part>
      ) : null}
      {stats.people.length > 0 ? (
        <Part title={t("history.people")}>
          <p className="hf-small board__muted">{t("history.peopleHelp")}</p>
          <Rows
            rows={stats.people.slice(0, most).map(({ what, games: count }) => ({
              key: String(what),
              what: <p>{people[what]}</p>,
              said: counted(count),
              share: count / (stats.people[0]?.games ?? 1),
            }))}
          />
        </Part>
      ) : null}
      {stats.ran > 0 ? (
        <Part title={t("history.ranTitle")}>
          <p>{t("history.ranLead")}</p>
          <div className="board__buttons">
            <Link to="/you/games/ran" className="hf-button hf-button--secondary">
              {t("ran.title")}
            </Link>
          </div>
        </Part>
      ) : null}
    </>
  );
}

/** The whole of it in a sentence or two. */
function Summary({ stats, names }: { stats: Stats; names: GameNames }) {
  const { t } = useTranslation();
  const { played, ran, days, roles } = stats;
  const evenings = t("history.evenings", { count: days });
  const games = (count: number) => t("history.games", { count });
  const [top, next] = roles;
  // With two level, neither is what they've been most.
  const clear = top !== undefined && top.games > 1 && top.games > (next?.games ?? 0);
  return (
    <p className="history__sum">
      {played > 0 && ran > 0
        ? t("history.both", { played: games(played), ran: games(ran), evenings })
        : t(ran > 0 ? "history.ran" : "history.played", { games: games(ran || played), evenings })}
      {clear
        ? ` ${t("history.most", {
            role: names.wording(top.what.game).name("role", top.what.name),
            times: t("history.times", { count: top.games }),
          })}`
        : null}
    </p>
  );
}
