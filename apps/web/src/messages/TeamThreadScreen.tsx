import { Button, useAnnounce } from "@hushfire/ui";
import { Link, useParams } from "@tanstack/react-router";
import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import { Messages } from "../room/chat/Messages";
import { usePageTitle } from "../shared/usePageTitle";
import { useWhen } from "../shared/useWhen";
import {
  fetchTeamThread,
  reportTeamMessage,
  sayTeamRead,
  sendTeamMessage,
  takeTeamMessageBack,
} from "./api";
import { MessageProblem } from "./MessageProblem";
import { ReportDirect } from "./ReportDirect";
import { useThread, type Source } from "./useThread";
import { WriteDirect } from "./WriteDirect";
import type { MessageRefused, TeamMessage, TeamThreadView } from "../spaces/generated/protocol";
import "../board/board.css";
import "../room/chat/chat.css";
import "../spaces/spaces.css";
import "./messages.css";

/** What's at `/team-messages/$thread`. */
export function TeamThreadRoute() {
  const id = useParams({
    strict: false,
    select: (params: { thread?: string }) => params.thread ?? "",
  });
  return <TeamThreadScreen key={id} id={id} />;
}

/** What a space's moderators and a member wrote to each other, as either side sees it (ADR 0141). */
function TeamThreadScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const source = useMemo<Source<TeamMessage, TeamThreadView>>(
    () => ({
      fetch: (before) => fetchTeamThread(id, before),
      read: (to) => sayTeamRead(id, { to }),
      theirs: ({ from_team }, { team }) => from_team !== team,
      came: ({ team, member, space }) =>
        team
          ? t("messages.team.answered", { name: member ?? t("messages.team.left") })
          : t("messages.team.came", { place: space }),
    }),
    [id, t],
  );
  const { view, problem, look, earlier } = useThread(source);
  const [reported, setReported] = useState<TeamMessage>();
  const [refused, setRefused] = useState<MessageRefused>();
  const heading = useRef<HTMLHeadingElement>(null);
  const place = view?.space ?? "";
  const name = view?.member ?? t("messages.team.left");
  const title = !view
    ? t("messages.title")
    : view.team
      ? t("messages.team.with", { name, place })
      : t("messages.team.from", { place });
  usePageTitle(title);
  const take = async (message: string) => {
    const answer = await takeTeamMessageBack(id, message);
    setRefused(answer.ok ? undefined : answer.reason);
    if (!answer.ok) return;
    announce(t("messages.tookBack"));
    await look();
    // The button they pressed is gone.
    heading.current?.focus();
  };
  const writer = (message: TeamMessage) =>
    message.mine
      ? t("messages.you")
      : message.from_team
        ? (message.by ?? t(view?.team ? "messages.team.formerly" : "messages.team.one"))
        : name;
  return (
    <div className="board messages">
      <p>
        {view?.team ? (
          <Link to="/spaces/$space/messages" params={{ space: view.scope }}>
            {t("messages.team.back")}
          </Link>
        ) : (
          <Link to="/messages">{t("messages.back")}</Link>
        )}
      </p>
      <h1 ref={heading} tabIndex={-1} className="hf-title">
        {title}
      </h1>
      {problem ? <MessageProblem reason={problem} onRetry={() => void look()} /> : null}
      <p role="status">{view || problem ? "" : t("messages.loadingOne")}</p>
      {view ? (
        <>
          <p>
            {view.team
              ? t("messages.team.leadTeam", { name })
              : t("messages.team.leadMember", { place })}
          </p>
          <Messages
            messages={view.messages}
            label={
              view.team
                ? t("messages.team.said", { name })
                : t("messages.team.saidMember", { place })
            }
            earlier={view.earlier ? earlier : undefined}
          >
            {(message) => (
              <SaidByTeam
                key={message.id}
                message={message}
                writer={writer(message)}
                onTakeBack={message.mine ? () => void take(message.id) : undefined}
                onReport={!view.team && message.from_team ? () => setReported(message) : undefined}
              />
            )}
          </Messages>
          {refused ? (
            <p role="alert" className="board__problem">
              {t(`messages.problem.${refused}`)}
            </p>
          ) : null}
          {reported ? (
            <ReportDirect
              message={reported}
              title={t("messages.team.report")}
              send={(category, words) => reportTeamMessage(id, reported.id, category, words)}
              onClose={() => {
                setReported(undefined);
                heading.current?.focus();
              }}
            />
          ) : null}
          {view.team && view.member === null ? (
            <p>{t("messages.team.gone")}</p>
          ) : (
            <WriteDirect
              label={
                view.team
                  ? t("messages.team.write", { name })
                  : t("messages.team.answer", { place })
              }
              help={t(view.team ? "messages.team.helpTeam" : "messages.team.help", {
                days: instance.rooms.keep_chat_days,
                place,
              })}
              send={(words) => sendTeamMessage(id, { words })}
              onSent={look}
            />
          )}
        </>
      ) : null}
    </div>
  );
}

interface SaidByTeamProps {
  message: TeamMessage;
  writer: string;
  onTakeBack: (() => void) | undefined;
  onReport: (() => void) | undefined;
}

/** One message, and what can be done about it. */
function SaidByTeam({ message, writer, onTakeBack, onReport }: SaidByTeamProps) {
  const { t } = useTranslation();
  const when = useWhen();
  const { mine, words, at } = message;
  return (
    <li className="chat__message" data-yours={mine}>
      <p className="chat__by hf-small">
        <strong>{writer}</strong> <span className="board__muted">{when(at)}</span>
      </p>
      {words === null ? (
        <p className="board__muted">{t(mine ? "messages.takenBackByYou" : "messages.takenBack")}</p>
      ) : (
        <p className="chat__words">{words}</p>
      )}
      {onReport || (onTakeBack && words !== null) ? (
        <details className="chat__more">
          <summary>
            {t("chat.more")}
            <span className="hf-visually-hidden"> {t("chat.moreAbout", { name: writer })}</span>
          </summary>
          <div className="board__buttons">
            {onTakeBack ? <Button onClick={onTakeBack}>{t("messages.takeBack")}</Button> : null}
            {onReport ? <Button onClick={onReport}>{t("chat.report")}</Button> : null}
          </div>
        </details>
      ) : null}
    </li>
  );
}
