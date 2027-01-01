import { useEffect, useId } from "react";
import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import { fetchMyActions, fetchMyReports, seeAction } from "./api";
import { ReportOutcome } from "./ReportOutcome";
import { StatementText } from "./StatementText";
import { useFetched } from "./useFetched";
import "./moderation.css";

interface StandingProps {
  /** The account is banned. */
  banned: boolean;
  /** How many things its owner hasn't seen. */
  unseen: number;
  /** They've seen them now. */
  onSeen: () => Promise<void>;
}

/**
 * What moderators did to the signed-in account, and what became of the reports it made. Nothing,
 * if there's neither.
 */
export function Standing({ banned, unseen, onSeen }: StandingProps) {
  const { t } = useTranslation();
  const id = useId();
  const when = useWhen();
  const actions = useFetched(fetchMyActions).value;
  const reports = useFetched(fetchMyReports).value;

  // They're all on the screen, whole, so there's nothing more to press.
  useEffect(() => {
    if (unseen === 0 || !actions) return;
    void Promise.all(actions.map(({ action }) => seeAction(action))).then(onSeen);
  }, [actions, onSeen, unseen]);

  return (
    <>
      {banned ? (
        <p role="alert" className="board__problem">
          {t("moderation.standing.banned")}
        </p>
      ) : null}
      {actions && actions.length > 0 ? (
        <section className="account__section hf-paper" aria-labelledby={`${id}-actions`}>
          <h2 id={`${id}-actions`} className="hf-subheading">
            {t("moderation.standing.actions")}
          </h2>
          <ul className="moderation__list">
            {actions.map((statement) => (
              <li key={statement.action}>
                <StatementText statement={statement} />
                <a className="moderation__open" href={`/decision/${statement.action}`}>
                  {t("moderation.standing.open", { when: when(statement.given) })}
                </a>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {reports && reports.length > 0 ? (
        <section className="account__section hf-paper" aria-labelledby={`${id}-reports`}>
          <h2 id={`${id}-reports`} className="hf-subheading">
            {t("moderation.standing.reports")}
          </h2>
          <ul className="moderation__list">
            {reports.map((report) => (
              <li key={report.id}>
                <ReportOutcome report={report} />
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </>
  );
}
