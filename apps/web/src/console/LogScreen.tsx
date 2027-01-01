import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { fetchLog } from "./api";
import { LogEntries } from "./LogEntries";
import "../board/board.css";

/** The audit log, for operators and the auditors who check them. */
export function LogScreen() {
  const { t } = useTranslation();
  usePageTitle(t("console.log.title"));
  return (
    <div className="board">
      <h1 className="hf-title">{t("console.log.title")}</h1>
      <p>{t("console.log.lead")}</p>
      <LogEntries ask={fetchLog} notAllowed={t("console.log.notAllowed")} />
    </div>
  );
}
