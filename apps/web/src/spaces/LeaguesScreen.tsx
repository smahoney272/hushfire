import { Button } from "@hushfire/ui";
import { Link, useParams } from "@tanstack/react-router";
import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import {
  fetchLeagues,
  joinLeague,
  leaveLeague,
  makeLeague,
  nextSeason,
  removeLeague,
  spaceAt,
} from "./api";
import type { LeagueView, Season } from "./generated/protocol";
import { MOST_IN_A_SPACE_NAME } from "./NameField";
import { NameForm } from "./NameForm";
import { Part } from "./Part";
import { SpaceProblem } from "./SpaceProblem";
import { Sure } from "./Sure";
import { usePlace, type Change } from "./usePlace";
import "../board/board.css";
import "./spaces.css";

/** What's at `/spaces/$space/leagues`. */
export function LeaguesRoute() {
  const space = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <LeaguesScreen key={space} space={space} />;
}

/** The leagues a space runs, for its members to join and for whoever changes its settings to run. */
function LeaguesScreen({ space }: { space: string }) {
  const { t } = useTranslation();
  usePageTitle(t("spaces.leagues.title"));
  const at = spaceAt(space);
  const { view, news, load, change } = usePlace(useCallback(() => fetchLeagues(at), [at]));
  const shown = view?.ok ? view.value : undefined;
  const done = () => Promise.resolve({ ok: true as const, value: null });
  return (
    <div className="board">
      <h1 className="hf-title">{t("spaces.leagues.title")}</h1>
      <p>{t("spaces.leagues.lead")}</p>
      {view && !view.ok ? <SpaceProblem reason={view.reason} onRetry={load} /> : null}
      {view ? null : <p role="status">{t("spaces.loading")}</p>}
      {shown?.leagues.length === 0 ? <p>{t("spaces.leagues.none")}</p> : null}
      {shown?.leagues.map((league) => (
        <Part key={league.id} at={`league-${league.id}`} news={news} title={league.name}>
          <League at={at} league={league} manages={shown.manages} change={change} />
        </Part>
      ))}
      {shown?.manages ? (
        <Part at="leagues" news={news} title={t("spaces.leagues.make")}>
          {shown.leagues.length >= shown.most ? (
            <p>{t("spaces.problem.too-many-leagues")}</p>
          ) : (
            <NameForm
              key={shown.leagues.length}
              label={t("spaces.leagues.name")}
              help={t("spaces.leagues.nameHelp")}
              go={t("spaces.leagues.go")}
              most={MOST_IN_A_SPACE_NAME}
              send={(name) => makeLeague(at, name)}
              onDone={(_, name) => {
                void change("leagues", done, t("spaces.leagues.made", { name }));
              }}
            />
          )}
        </Part>
      ) : null}
      <div className="board__buttons">
        <Link to="/spaces/$space" params={{ space }} className="hf-button hf-button--secondary">
          {t("spaces.leagues.back")}
        </Link>
      </div>
    </div>
  );
}

interface LeagueProps {
  at: string;
  league: LeagueView;
  manages: boolean;
  change: Change;
}

function League({ at, league, manages, change }: LeagueProps) {
  const { t } = useTranslation();
  const { id, name, season, joined, seasons } = league;
  const does = (asked: Parameters<Change>[1], said: string) =>
    void change(`league-${id}`, asked, said);
  const [now, ...before] = seasons;
  return (
    <>
      {now ? <Standings season={now} /> : null}
      {joined ? (
        <Sure
          lead={t("spaces.leagues.leaveLead")}
          ask={t("spaces.leagues.leave", { name })}
          sure={t("spaces.leagues.leaveSure")}
          onSure={() => does(() => leaveLeague(at, id), t("spaces.leagues.left"))}
        />
      ) : (
        <div className="board__buttons">
          <Button
            variant="primary"
            onClick={() => does(() => joinLeague(at, id), t("spaces.leagues.joined"))}
          >
            {t("spaces.leagues.join", { name })}
          </Button>
        </div>
      )}
      {before.length > 0 ? (
        <details className="spaces__manage">
          <summary>{t("spaces.leagues.before", { name })}</summary>
          {before.map((one) => (
            <Standings key={one.season} season={one} />
          ))}
        </details>
      ) : null}
      {manages ? (
        <details className="spaces__manage">
          <summary>{t("spaces.leagues.run", { name })}</summary>
          <div className="spaces__part">
            <Sure
              lead={t("spaces.leagues.nextLead")}
              ask={t("spaces.leagues.next", { season: season + 1 })}
              sure={t("spaces.leagues.nextSure")}
              onSure={() =>
                does(
                  () => nextSeason(at, id, season),
                  t("spaces.leagues.begun", { season: season + 1 }),
                )
              }
            />
            <Sure
              lead={t("spaces.leagues.removeLead")}
              ask={t("spaces.leagues.remove", { name })}
              sure={t("spaces.leagues.removeSure")}
              onSure={() =>
                void change(
                  "leagues",
                  () => removeLeague(at, id),
                  t("spaces.leagues.removed", { name }),
                )
              }
            />
          </div>
        </details>
      ) : null}
    </>
  );
}

const counts = ["points", "games", "wins"] as const;

function Standings({ season: { season, people } }: { season: Season }) {
  const { t } = useTranslation();
  if (people.length === 0) {
    return <p>{t("spaces.leagues.nobody", { season })}</p>;
  }
  return (
    <table className="spaces__standings">
      <caption>{t("spaces.leagues.season", { season })}</caption>
      <thead>
        <tr>
          <th scope="col">{t("spaces.leagues.head.place")}</th>
          <th scope="col">{t("spaces.leagues.head.name")}</th>
          {counts.map((head) => (
            <th key={head} scope="col">
              {t(`spaces.leagues.head.${head}`)}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {people.map((one) => (
          <tr key={one.name}>
            <td>{one.place}</td>
            <th scope="row">{one.me ? t("spaces.leagues.you", { name: one.name }) : one.name}</th>
            {counts.map((head) => (
              <td key={head}>{one[head]}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
