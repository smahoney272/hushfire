import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { usePageTitle } from "../shared/usePageTitle";
import { useWhen } from "../shared/useWhen";
import type { Conversation, MessageRefused } from "../spaces/generated/protocol";
import { fetchConversations } from "./api";
import { MessageProblem } from "./MessageProblem";
import "../board/board.css";
import "../spaces/spaces.css";
import "./messages.css";

/** What's at `/messages`: whom someone has written to or heard from, outside games (ADR 0135). */
export function MessagesScreen() {
  const { t } = useTranslation();
  usePageTitle(t("messages.title"));
  const [all, setAll] = useState<Conversation[]>();
  const [problem, setProblem] = useState<MessageRefused>();
  const [tries, setTries] = useState(0);
  useEffect(() => {
    let live = true;
    void fetchConversations().then((answer) => {
      if (!live) return;
      setProblem(answer.ok ? undefined : answer.reason);
      if (answer.ok) setAll(answer.value);
    });
    return () => {
      live = false;
    };
  }, [tries]);
  const known = all?.filter((one) => !one.waiting) ?? [];
  const waiting = all?.filter((one) => one.waiting) ?? [];
  return (
    <div className="board">
      <h1 className="hf-title">{t("messages.title")}</h1>
      <p>{t("messages.lead", { days: instance.rooms.keep_chat_days })}</p>
      {problem ? (
        <MessageProblem reason={problem} onRetry={() => setTries((count) => count + 1)} />
      ) : null}
      <p role="status">{all || problem ? "" : t("messages.loading")}</p>
      {all && known.length === 0 ? <p>{t("messages.none")}</p> : null}
      <List all={known} />
      {waiting.length > 0 ? (
        <section className="spaces__part" aria-labelledby="messages-waiting">
          <h2 id="messages-waiting" className="hf-heading">
            {t("messages.waiting.title")}
          </h2>
          <p>{t("messages.waiting.lead")}</p>
          <List all={waiting} />
        </section>
      ) : null}
      <div className="board__buttons">
        <Link to="/friends" className="hf-button hf-button--secondary">
          {t("friends.title")}
        </Link>
      </div>
    </div>
  );
}

function List({ all }: { all: Conversation[] }) {
  const { t } = useTranslation();
  const when = useWhen();
  if (all.length === 0) return null;
  return (
    <ul className="spaces__list">
      {all.map(({ id, name, team, unread, last, mine, at }) => (
        <li key={id}>
          <div className="messages__one">
            {team ? (
              <Link to="/team-messages/$thread" params={{ thread: id }}>
                {t("messages.team.from", { place: name })}
              </Link>
            ) : (
              <Link to="/messages/$conversation" params={{ conversation: id }}>
                {name}
              </Link>
            )}
            {unread ? <strong> {t("messages.unread")}</strong> : null}
            <p className="messages__last">
              {last === null
                ? t(mine ? "messages.takenBackByYou" : "messages.takenBack")
                : mine
                  ? t("messages.youSaid", { words: last })
                  : last}
            </p>
          </div>
          <span className="hf-small board__muted">{when(at)}</span>
        </li>
      ))}
    </ul>
  );
}
