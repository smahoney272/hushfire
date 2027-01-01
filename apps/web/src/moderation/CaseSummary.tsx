import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import type { CaseRow } from "./generated/protocol";

/** Whether a time in seconds since 1970 has gone by, as of when the screen was drawn. */
function useIsPast(due: number): boolean {
  const [now] = useState(() => Date.now() / 1000);
  return due < now;
}

/** When something should be done by, and whether that's gone by, in words. */
export function Due({ due }: { due: number }) {
  const { t } = useTranslation();
  const when = useWhen();
  const late = useIsPast(due);
  return <>{t(late ? "moderation.desk.late" : "moderation.desk.due", { when: when(due) })}</>;
}

/** Cases waiting for someone, each with a link to it. */
export function CaseList({ rows, here }: { rows: CaseRow[]; here?: string }) {
  return (
    <ul className="moderation__list">
      {rows.map((row) => (
        <li key={row.id} className="hf-paper">
          <CaseSummary row={row} here={here} />
        </li>
      ))}
    </ul>
  );
}

/** One of them. It says which space or group it's in, unless that's the page they're `here` on. */
function CaseSummary({ row, here }: { row: CaseRow; here: string | undefined }) {
  const { t } = useTranslation();
  return (
    <>
      <Link to="/moderation/$case" params={{ case: row.id }} className="moderation__open">
        {t(`report.category.${row.category}`)}
      </Link>
      {row.urgent ? <p className="moderation__urgent">{t("moderation.desk.urgent")}</p> : null}
      {row.place && row.place.id !== here ? (
        <p>{t("moderation.place.in", { name: row.place.name })}</p>
      ) : null}
      <p className="hf-small board__muted">
        {t("moderation.desk.reports", { count: row.reports })} · <Due due={row.due} /> ·{" "}
        {t(row.mine ? "moderation.status.mine" : `moderation.status.${row.status}`)}
      </p>
    </>
  );
}
