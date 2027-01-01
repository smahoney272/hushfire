import { Button } from "@hushfire/ui";
import { Link, useParams } from "@tanstack/react-router";
import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchPlaceDesk } from "./api";
import { Appeals } from "./Appeals";
import { CaseList } from "./CaseSummary";
import { useFetched } from "./useFetched";
import "../board/board.css";
import "./moderation.css";

/** What's at `/spaces/$space/reports`. */
export function SpaceReportsRoute() {
  const id = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <PlaceDeskScreen key={id} id={id} group={false} />;
}

/** What's at `/groups/$group/reports`. */
export function GroupReportsRoute() {
  const id = useParams({
    strict: false,
    select: (params: { group?: string }) => params.group ?? "",
  });
  return <PlaceDeskScreen key={id} id={id} group />;
}

/** The reports and appeals waiting in a space or a group, for whoever moderates it. */
function PlaceDeskScreen({ id, group }: { id: string; group: boolean }) {
  const { t } = useTranslation();
  usePageTitle(t("moderation.place.title"));
  const ask = useCallback(() => fetchPlaceDesk({ id, group }), [id, group]);
  const { value: desk, problem, reload } = useFetched(ask);
  const back = "hf-button hf-button--secondary";
  return (
    <div className="board">
      <h1 className="hf-title">{t("moderation.place.title")}</h1>
      {problem ? (
        <p role="alert">
          {t(problem === "not-found" ? "moderation.place.none" : `moderation.problem.${problem}`)}
        </p>
      ) : null}
      {!desk && !problem ? <p role="status">{t("moderation.loading")}</p> : null}
      {desk && !problem ? (
        <>
          <p>{t("moderation.place.lead", { name: desk.place.name })}</p>
          <section aria-labelledby={`place-cases-${id}`} className="moderation__case">
            <h2 id={`place-cases-${id}`} className="hf-heading">
              {t("moderation.desk.cases", { count: desk.cases.length })}
            </h2>
            {desk.cases.length === 0 ? <p>{t("moderation.desk.none")}</p> : null}
            <CaseList rows={desk.cases} here={id} />
          </section>
          <Appeals rows={desk.appeals} onDecided={reload} />
        </>
      ) : null}
      <div className="board__buttons">
        <Button onClick={() => void reload()}>{t("moderation.desk.again")}</Button>
        {group ? (
          <Link to="/groups/$group" params={{ group: id }} className={back}>
            {t("moderation.place.back", { name: desk?.place.name ?? t("words.group") })}
          </Link>
        ) : (
          <Link to="/spaces/$space" params={{ space: id }} className={back}>
            {t("moderation.place.back", { name: desk?.place.name ?? t("words.space") })}
          </Link>
        )}
      </div>
    </div>
  );
}
