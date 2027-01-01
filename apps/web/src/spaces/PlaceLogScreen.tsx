import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { fetchPlaceLog } from "../console/api";
import { LogEntries } from "../console/LogEntries";
import { usePageTitle } from "../shared/usePageTitle";
import { groupAt, spaceAt } from "./api";
import "../board/board.css";

/** What's at `/spaces/$space/log`. */
export function SpaceLogRoute() {
  const id = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <PlaceLogScreen key={id} id={id} group={false} />;
}

/** What's at `/groups/$group/log`. */
export function GroupLogRoute() {
  const id = useParams({
    strict: false,
    select: (params: { group?: string }) => params.group ?? "",
  });
  return <PlaceLogScreen key={id} id={id} group />;
}

/** What's been done in a space or a group by those who run it, for its owners and admins. */
function PlaceLogScreen({ id, group }: { id: string; group: boolean }) {
  const { t } = useTranslation();
  usePageTitle(t("console.log.title"));
  const [name, setName] = useState<string>();
  const at = group ? groupAt(id) : spaceAt(id);
  const ask = useCallback(
    async (before?: number) => {
      const answer = await fetchPlaceLog(at, before);
      if (!answer.ok) return answer;
      setName(answer.value.name);
      return { ok: true as const, value: answer.value.page };
    },
    [at],
  );
  const back = "hf-button hf-button--secondary";
  return (
    <div className="board">
      <h1 className="hf-title">{t("console.log.title")}</h1>
      {name === undefined ? null : <p>{t("console.log.leadPlain", { name })}</p>}
      <LogEntries ask={ask} notAllowed={t("console.log.notAllowedPlain")} plain />
      <div className="board__buttons">
        {group ? (
          <Link to="/groups/$group" params={{ group: id }} className={back}>
            {name === undefined ? t("console.back") : t("spaces.groups.back", { name })}
          </Link>
        ) : (
          <Link to="/spaces/$space" params={{ space: id }} className={back}>
            {name === undefined ? t("console.back") : t("spaces.groups.back", { name })}
          </Link>
        )}
      </div>
    </div>
  );
}
