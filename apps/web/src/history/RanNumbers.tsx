import { useTranslation } from "react-i18next";
import type { YourGame } from "../spaces/generated/protocol";
import { Outcomes } from "./Outcomes";
import { Part } from "./Part";
import { ranStatsOf, type SetupRan } from "./ran";
import { Rows } from "./Rows";
import type { GameNames } from "./useGameNames";

/** The most setups or people listed. */
const most = 10;

interface RanNumbersProps {
  /** Only those they ran, and at least one. */
  games: readonly YourGame[];
  people: readonly string[];
  names: GameNames;
}

/** Each number is in words beside its bar, as on the page of someone's own games. */
export function RanNumbers({ games, people, names }: RanNumbersProps) {
  const { t } = useTranslation();
  const stats = ranStatsOf(games);
  const counted = (count: number) => t("history.games", { count });
  const setups = stats.setups.filter(({ outcomes }) => outcomes.length > 0).slice(0, most);
  const largest = Math.max(...stats.sizes.map((each) => each.games));
  return (
    <>
      <p className="history__sum">
        {t("history.ran", {
          games: counted(stats.ran),
          evenings: t("history.evenings", { count: stats.days }),
        })}
      </p>
      {stats.games.length > 1 ? (
        <Part title={t("ran.games")}>
          <Rows
            rows={stats.games.map(({ what, games: count }) => ({
              key: what,
              what: <p>{names.title(what)}</p>,
              said: counted(count),
              share: count / (stats.games[0]?.games ?? 1),
            }))}
          />
        </Part>
      ) : null}
      {setups.length > 0 ? (
        <Part title={t("ran.setups")}>
          <p className="hf-small board__muted history__narrow">{t("ran.setupsHelp")}</p>
          {setups.map((setup) => (
            <CameOut key={`${setup.game} ${setup.setup ?? ""}`} ran={setup} names={names} />
          ))}
        </Part>
      ) : null}
      <Part title={t("ran.sizes")}>
        <Rows
          rows={stats.sizes.map(({ what, games: count }) => ({
            key: String(what),
            what: <p>{t("ran.players", { count: what })}</p>,
            said: counted(count),
            share: count / largest,
          }))}
        />
      </Part>
      {stats.regulars.length > 0 ? (
        <Part title={t("ran.regulars")}>
          <p className="hf-small board__muted history__narrow">{t("history.peopleHelp")}</p>
          <Rows
            rows={stats.regulars.slice(0, most).map(({ what, games: count }) => ({
              key: String(what),
              what: <p>{people[what]}</p>,
              said: counted(count),
              share: count / stats.ran,
            }))}
          />
        </Part>
      ) : null}
    </>
  );
}

/** How the games with one setup came out. */
function CameOut({ ran, names }: { ran: SetupRan; names: GameNames }) {
  const { t } = useTranslation();
  const { game, setup, decided, outcomes } = ran;
  const title = names.title(game);
  return (
    <section className="history__setup">
      <h3 className="hf-label">
        {setup === null ? title : t("history.inGame", { name: setup, game: title })}
      </h3>
      <Outcomes game={game} decided={decided} outcomes={outcomes} names={names} />
    </section>
  );
}
