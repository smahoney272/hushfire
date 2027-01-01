import { useTranslation } from "react-i18next";

/** Where to see what's decided about a report. It opens beside the room, which they may be playing in. */
export function ReportProgressLink({ report }: { report: string }) {
  const { t } = useTranslation();
  return (
    <p>
      {t("report.progress.lead")}{" "}
      <a href={`/report/${report}`} target="_blank" rel="noopener noreferrer">
        {t("report.progress.link")}
      </a>
    </p>
  );
}
