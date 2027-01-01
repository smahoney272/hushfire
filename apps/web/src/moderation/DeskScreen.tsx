import { Button } from "@hushfire/ui";
import { Link } from "@tanstack/react-router";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { useWhen } from "../shared/useWhen";
import { fetchDesk } from "./api";
import { Ages } from "./Ages";
import { Appeals } from "./Appeals";
import { CaseList } from "./CaseSummary";
import type { CaseRow } from "./generated/protocol";
import { useFetched } from "./useFetched";
import "../board/board.css";
import "./moderation.css";

/** What's waiting for the instance's team: reports, appeals, then ages to agree to. */
export function DeskScreen() {
  const { t } = useTranslation();
  const id = useId();
  usePageTitle(t("moderation.desk.title"));
  const { value: desk, problem, reload } = useFetched(fetchDesk);
  return (
    <div className="board">
      <h1 className="hf-title">{t("moderation.desk.title")}</h1>
      {problem ? <p role="alert">{t(`moderation.problem.${problem}`)}</p> : null}
      {problem === "signed-out" ? (
        <div className="board__buttons">
          <Link to="/sign-in" className="hf-button hf-button--primary">
            {t("nav.signIn")}
          </Link>
        </div>
      ) : null}
      {!desk && !problem ? <p role="status">{t("moderation.loading")}</p> : null}
      {desk && !problem ? (
        <>
          <p>{t("moderation.desk.lead")}</p>
          <section aria-labelledby={`${id}-cases`} className="moderation__case">
            <h2 id={`${id}-cases`} className="hf-heading">
              {t("moderation.desk.cases", { count: desk.cases.length })}
            </h2>
            {desk.cases.length === 0 ? <p>{t("moderation.desk.none")}</p> : null}
            <CaseList rows={desk.cases} />
          </section>
          <Appeals rows={desk.appeals} onDecided={reload} />
          {desk.ages.length > 0 ? <Ages rows={desk.ages} onAnswered={reload} /> : null}
          {desk.elsewhere.length > 0 ? (
            <section aria-labelledby={`${id}-elsewhere`} className="moderation__case">
              <h2 id={`${id}-elsewhere`} className="hf-heading">
                {t("moderation.place.elsewhere", { count: desk.elsewhere.length })}
              </h2>
              <p>{t("moderation.place.elsewhereLead")}</p>
              <CaseList rows={desk.elsewhere} />
            </section>
          ) : null}
          {desk.held.length > 0 ? (
            <section aria-labelledby={`${id}-held`} className="moderation__case">
              <h2 id={`${id}-held`} className="hf-heading">
                {t("moderation.desk.held", { count: desk.held.length })}
              </h2>
              <p>{t("moderation.desk.heldLead")}</p>
              <ul className="moderation__list">
                {desk.held.map((row) => (
                  <li key={row.id} className="hf-paper">
                    <HeldCase row={row} />
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
          <div className="board__buttons">
            <Button onClick={() => void reload()}>{t("moderation.desk.again")}</Button>
          </div>
        </>
      ) : null}
    </div>
  );
}

/** A closed case that's being kept. */
function HeldCase({ row }: { row: CaseRow }) {
  const { t } = useTranslation();
  const when = useWhen();
  return (
    <>
      <Link to="/moderation/$case" params={{ case: row.id }} className="moderation__open">
        {t(`report.category.${row.category}`)}
      </Link>
      <p className="hf-small board__muted">
        {t("moderation.desk.opened", { when: when(row.opened) })}
      </p>
    </>
  );
}
