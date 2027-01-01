import { Button, useAnnounce } from "@hushfire/ui";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { BlockPerson } from "../room/BlockPerson";
import { Messages } from "../room/chat/Messages";
import { usePageTitle } from "../shared/usePageTitle";
import { doTo, report, sendMessage, takeBack, type Answer } from "./api";
import { MessageProblem } from "./MessageProblem";
import { ReportDirect } from "./ReportDirect";
import { SaidDirect } from "./SaidDirect";
import { useConversation } from "./useConversation";
import { WriteDirect } from "./WriteDirect";
import type { DirectMessage, MessageRefused } from "../spaces/generated/protocol";
import "../board/board.css";
import "../room/chat/chat.css";
import "../spaces/spaces.css";
import "./messages.css";

/** What's at `/messages/$conversation`. */
export function ConversationRoute() {
  const id = useParams({
    strict: false,
    select: (params: { conversation?: string }) => params.conversation ?? "",
  });
  return <ConversationScreen key={id} id={id} />;
}

/** What two people wrote to each other, and writing more (ADR 0135). */
function ConversationScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const navigate = useNavigate();
  const { view, problem, look, earlier } = useConversation(id);
  const name = view?.name ?? "";
  usePageTitle(view ? t("messages.with", { name }) : t("messages.title"));
  const [reported, setReported] = useState<DirectMessage>();
  const [refused, setRefused] = useState<MessageRefused>();
  const heading = useRef<HTMLHeadingElement>(null);
  const change = async (doing: Promise<Answer<null>>, said: string) => {
    const answer = await doing;
    setRefused(answer.ok ? undefined : answer.reason);
    if (!answer.ok) return false;
    announce(said);
    await look();
    return true;
  };
  return (
    <div className="board messages">
      <p>
        <Link to="/messages">{t("messages.back")}</Link>
      </p>
      <h1 ref={heading} tabIndex={-1} className="hf-title">
        {view ? t("messages.with", { name }) : t("messages.title")}
      </h1>
      {problem ? <MessageProblem reason={problem} onRetry={() => void look()} /> : null}
      <p role="status">{view || problem ? "" : t("messages.loadingOne")}</p>
      {view ? (
        <>
          <Messages
            messages={view.messages}
            label={t("messages.said", { name })}
            earlier={view.earlier ? earlier : undefined}
          >
            {(message) => (
              <SaidDirect
                key={message.id}
                message={message}
                name={name}
                onTakeBack={() =>
                  void change(takeBack(id, message.id), t("messages.tookBack")).then((done) => {
                    // The button they pressed is gone.
                    if (done) heading.current?.focus();
                  })
                }
                onReport={() => setReported(message)}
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
              title={t("messages.report.title", { name })}
              send={(category, words) => report(id, reported.id, category, words)}
              onClose={() => {
                setReported(undefined);
                heading.current?.focus();
              }}
            />
          ) : null}
          {view.waiting ? (
            <section className="spaces__part" aria-labelledby="messages-stranger">
              <h2 id="messages-stranger" className="hf-heading">
                {t("messages.stranger.title", { name })}
              </h2>
              <p>{t("messages.stranger.lead")}</p>
              <div className="board__buttons">
                <Button
                  variant="primary"
                  onClick={() =>
                    void change(doTo(id, "answer"), t("messages.stranger.done", { name })).then(
                      (done) => {
                        if (done) heading.current?.focus();
                      },
                    )
                  }
                >
                  {t("messages.stranger.yes", { name })}
                </Button>
              </div>
            </section>
          ) : (
            <WriteDirect
              label={t("messages.writeTo", { name })}
              help={t("messages.help")}
              send={(words) => sendMessage(id, { words })}
              onSent={look}
            />
          )}
          <details className="board__more">
            <summary>{t("messages.more")}</summary>
            <p>{t("messages.clear.lead", { name })}</p>
            <div className="board__buttons">
              <Button
                onClick={() =>
                  void change(doTo(id, "clear"), t("messages.clear.done")).then((done) =>
                    done ? navigate({ to: "/messages" }) : undefined,
                  )
                }
              >
                {t("messages.clear.go")}
              </Button>
            </div>
            <BlockPerson
              name={name}
              block={async () => ((await doTo(id, "block")).ok ? "blocked" : "unavailable")}
            />
          </details>
        </>
      ) : null}
    </div>
  );
}
