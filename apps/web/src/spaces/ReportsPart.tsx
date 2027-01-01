import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import type { SpaceNews } from "./News";
import { Part } from "./Part";

interface ReportsPartProps {
  place: { space: string } | { group: string };
  /** How many cases are waiting, or nothing for someone who doesn't deal with reports. */
  waiting: number | null;
  /** Whether they moderate it by a role in it, so write to its members and see its stats. */
  writes?: boolean;
  /** Whether they can read what's been done here too. */
  readsLog: boolean;
  news: SpaceNews | undefined;
}

/** The way to a space's reports or a group's, for whoever deals with them. */
export function ReportsPart({ place, waiting, writes, readsLog, news }: ReportsPartProps) {
  const { t } = useTranslation();
  if (waiting === null) return null;
  const look = "hf-button hf-button--secondary";
  return (
    <Part at="reports" news={news} title={t("spaces.reports.title")}>
      <p>{t("spaces.reports.waiting", { count: waiting })}</p>
      <div className="board__buttons">
        {"group" in place ? (
          <Link to="/groups/$group/reports" params={place} className={look}>
            {t("spaces.reports.look")}
          </Link>
        ) : (
          <Link to="/spaces/$space/reports" params={place} className={look}>
            {t("spaces.reports.look")}
          </Link>
        )}
        {writes && "space" in place ? (
          <Link to="/spaces/$space/messages" params={place} className={look}>
            {t("spaces.reports.messages")}
          </Link>
        ) : null}
        {writes && "space" in place ? (
          <Link to="/spaces/$space/stats" params={place} className={look}>
            {t("spaceStats.title")}
          </Link>
        ) : null}
        {!readsLog ? null : "group" in place ? (
          <Link to="/groups/$group/log" params={place} className={look}>
            {t("console.log.title")}
          </Link>
        ) : (
          <Link to="/spaces/$space/log" params={place} className={look}>
            {t("console.log.title")}
          </Link>
        )}
      </div>
    </Part>
  );
}
