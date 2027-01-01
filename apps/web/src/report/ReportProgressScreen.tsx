import { Link, useParams } from "@tanstack/react-router";
import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { fetchProgress } from "../moderation/api";
import { ReportOutcome } from "../moderation/ReportOutcome";
import { useFetched } from "../moderation/useFetched";
import { usePageTitle } from "../shared/usePageTitle";
import "../board/board.css";

/** The page a report's own link opens, with or without an account. */
export function ReportProgressRoute() {
  const report = useParams({
    strict: false,
    select: (params: { report?: string }) => params.report ?? "",
  });
  return <ReportProgressScreen key={report} report={report} />;
}

function ReportProgressScreen({ report }: { report: string }) {
  const { t } = useTranslation();
  usePageTitle(t("moderation.progress.title"));
  const { value, problem } = useFetched(useCallback(() => fetchProgress(report), [report]));
  return (
    <div className="board">
      <h1 className="hf-title">{t("moderation.progress.title")}</h1>
      {problem ? (
        <p role="alert">
          {t(
            problem === "not-found"
              ? "moderation.progress.missing"
              : `moderation.problem.${problem}`,
          )}
        </p>
      ) : null}
      {!value && !problem ? <p role="status">{t("moderation.loading")}</p> : null}
      {value ? <ReportOutcome report={value} /> : null}
      <div className="board__buttons">
        <Link to="/" className="hf-button hf-button--secondary">
          {t("nav.home")}
        </Link>
      </div>
    </div>
  );
}
