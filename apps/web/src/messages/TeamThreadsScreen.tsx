import { Link, useParams } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { useWhen } from "../shared/useWhen";
import type { MessageRefused, TeamThread } from "../spaces/generated/protocol";
import { fetchTeamThreads } from "./api";
import { MessageProblem } from "./MessageProblem";
import "../board/board.css";
import "../spaces/spaces.css";
import "./messages.css";

/** What's at `/spaces/$space/messages`: whom the space's moderators have written to (ADR 0141). */
export function TeamThreadsRoute() {
  const space = useParams({
    strict: false,
    select: (params: { space?: string }) => params.space ?? "",
  });
  return <TeamThreadsScreen key={space} space={space} />;
}

function TeamThreadsScreen({ space }: { space: string }) {
  const { t } = useTranslation();
  const when = useWhen();
  usePageTitle(t("messages.team.title"));
  const [all, setAll] = useState<TeamThread[]>();
  const [problem, setProblem] = useState<MessageRefused>();
  const [tries, setTries] = useState(0);
  useEffect(() => {
    let live = true;
    void fetchTeamThreads(space).then((answer) => {
      if (!live) return;
      setProblem(answer.ok ? undefined : answer.reason);
      if (answer.ok) setAll(answer.value);
    });
    return () => {
      live = false;
    };
  }, [space, tries]);
  return (
    <div className="board">
      <p>
        <Link to="/spaces/$space" params={{ space }}>
          {t("messages.team.toSpace")}
        </Link>
      </p>
      <h1 className="hf-title">{t("messages.team.title")}</h1>
      <p>{t("messages.team.lead")}</p>
      {problem ? (
        <MessageProblem reason={problem} onRetry={() => setTries((count) => count + 1)} />
      ) : null}
      <p role="status">{all || problem ? "" : t("messages.loading")}</p>
      {all?.length === 0 ? <p>{t("messages.team.none")}</p> : null}
      {all && all.length > 0 ? (
        <ul className="spaces__list">
          {all.map(({ id, member, unread, last, from_team, at }) => (
            <li key={id}>
              <div className="messages__one">
                <Link to="/team-messages/$thread" params={{ thread: id }}>
                  {member ?? t("messages.team.left")}
                </Link>
                {unread ? <strong> {t("messages.unread")}</strong> : null}
                <p className="messages__last">
                  {last === null
                    ? t("messages.team.takenBack")
                    : from_team
                      ? t("messages.team.teamSaid", { words: last })
                      : last}
                </p>
              </div>
              <span className="hf-small board__muted">{when(at)}</span>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
