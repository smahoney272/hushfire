import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import type { ReportProgress } from "./generated/protocol";
import "./moderation.css";

/** What became of a report, as whoever made it is told. */
export function ReportOutcome({ report }: { report: ReportProgress }) {
  const { t } = useTranslation();
  const when = useWhen();
  const { category, made, decision } = report;
  return (
    <div className="moderation__statement">
      <p>
        <strong>{t(`report.category.${category}`)}</strong>
      </p>
      <p className="hf-small board__muted">{t("moderation.progress.made", { when: when(made) })}</p>
      {decision ? (
        <>
          <p>
            {t(decision.acted ? "moderation.progress.acted" : "moderation.progress.nothing", {
              when: when(decision.at),
            })}
          </p>
          <blockquote className="moderation__words">{decision.reason}</blockquote>
        </>
      ) : (
        <p>{t("moderation.progress.waiting")}</p>
      )}
    </div>
  );
}
