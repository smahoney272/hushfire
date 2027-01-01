import { Button } from "@hushfire/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ChatMessage, PersonId } from "../generated/protocol";
import { ChangeWords } from "./ChangeWords";
import { piecesOf, type Saying } from "./chat";
import { ChooseReaction, Reactions, WhoReacted, type React } from "./Reactions";
import { writerOf, type Hiding } from "./hidden";
import { cutMentions, isMentioned, type Mentionable } from "./mentions";

/** What can be done about a message. Each is left out where it can't. */
export interface MessageActions {
  unsay: (message: string) => void;
  edit: (message: string, words: string) => Promise<Saying>;
  report: (message: ChatMessage) => void;
  /** Where they could write what they think instead. */
  react?: React | undefined;
  /** Stops whoever wrote it writing where other players read, or lets them again. */
  mute?: ((person: PersonId, muted: boolean) => void) | undefined;
  /** Hides what someone writes from this person alone, or shows it again. */
  hide: Hiding["hide"];
}

interface SaidProps {
  message: ChatMessage;
  /** Who wrote it, as this person knows them. */
  writer: string;
  /** In a side room, who else was there, if that is not the same as for the message before. */
  company: string | undefined;
  /** Whether this person runs the game. */
  narrator: boolean;
  /** Whether the Narrator has muted whoever wrote it. */
  muted: boolean;
  /** Whether this person would rather not see what they write. */
  hidden: boolean;
  time: (seconds: number) => string;
  people: Mentionable;
  /** What a role is called. */
  roleName: (role: string) => string;
  actions: MessageActions;
}

/** Whether a message can still be changed, from how many more seconds the server said it can be. */
function useEditable(message: ChatMessage): boolean {
  const { editable } = message;
  const [over, setOver] = useState<ChatMessage>();
  useEffect(() => {
    if (editable === undefined) return;
    const timer = setTimeout(() => setOver(message), editable * 1000);
    return () => clearTimeout(timer);
  }, [editable, message]);
  return editable !== undefined && over !== message;
}

/** Words, with whoever they mention standing out. */
function Mentions({ words, people }: { words: string; people: Mentionable }) {
  return cutMentions(words, people.names).map(({ text, mentions }, n) =>
    mentions === undefined ? (
      text
    ) : (
      <strong key={n} className="chat__mention" data-you={mentions === people.you}>
        {text}
      </strong>
    ),
  );
}

/** One message, and what can be done about it. */
export function Said(props: SaidProps) {
  const { message, writer, company, narrator, muted, hidden, time, people, roleName, actions } =
    props;
  const { t } = useTranslation();
  const { id, from, yours, at, says } = message;
  const [peeks, setPeeks] = useState(false);
  const there = "words" in says;
  const covered = there && hidden && !peeks;
  const { mute, hide, react } = actions;
  // What's found with the dead is headed by whose death it was.
  const person = message.found ? (from?.name ?? writer) : writer;
  // Hidden, it's as if it weren't there, but for the ways to see and report it.
  const up = there && !covered;
  const reactions = message.reactions ?? [];
  const editable = useEditable(message);
  const [editing, setEditing] = useState(false);
  const more = useRef<HTMLElement>(null);
  const stop = useCallback(() => {
    setEditing(false);
    more.current?.focus();
  }, []);
  return (
    <li className="chat__message" data-yours={yours}>
      {company === undefined ? null : (
        <p className="hf-small">{t("chat.with", { names: company })}</p>
      )}
      <p className="chat__by hf-small">
        <strong>{writer}</strong>{" "}
        <span className="board__muted">
          {time(at)}
          {message.edited && up ? ` · ${t("chat.edited")}` : null}
        </span>
        {up && !yours && isMentioned(says.words.words, people) ? (
          <strong> · {t("chat.mention.you")}</strong>
        ) : null}
      </p>
      {up && says.words.claim ? (
        <p className="chat__claim">{t("chat.claim.said", { role: roleName(says.words.claim) })}</p>
      ) : null}
      {up && says.words.words === "" ? null : up ? (
        <p className="chat__words">
          {piecesOf(says.words.words, says.words.links).map(({ text, link }, n) =>
            link ? (
              <a key={n} href={text} target="_blank" rel="noopener noreferrer nofollow">
                {text}
              </a>
            ) : (
              <Mentions key={n} words={text} people={people} />
            ),
          )}
        </p>
      ) : covered ? (
        <p className="board__muted">{t("chat.hide.now")}</p>
      ) : "removed" in says ? (
        <p className="board__muted">{t(`chat.removed.${says.removed}`)}</p>
      ) : null}
      {up && editing ? (
        <ChangeWords
          words={says.words.words}
          save={(words) => actions.edit(id, words)}
          onDone={stop}
        />
      ) : null}
      {up ? <Reactions message={message} react={react} /> : null}
      {there || !yours ? (
        <details className="chat__more">
          <summary ref={more}>
            {t("chat.more")}
            <span className="hf-visually-hidden"> {t("chat.moreAbout", { name: writer })}</span>
          </summary>
          {up && react ? <ChooseReaction message={message} react={react} /> : null}
          {up && reactions.length > 0 ? <WhoReacted reactions={reactions} /> : null}
          <div className="board__buttons">
            {up && editable && !editing ? (
              <Button onClick={() => setEditing(true)}>{t("chat.edit.open")}</Button>
            ) : null}
            {there && (yours || narrator) ? (
              <Button onClick={() => actions.unsay(id)}>{t("chat.unsay")}</Button>
            ) : null}
            {covered ? <Button onClick={() => setPeeks(true)}>{t("chat.hide.show")}</Button> : null}
            {from && !yours ? (
              <Button
                onClick={() => {
                  setPeeks(false);
                  // By who they are alone, so that whoever has their seat later isn't hidden.
                  hide(hidden ? writerOf(message) : [{ person: from.person }], !hidden);
                }}
              >
                {t(hidden ? "chat.hide.stop" : "chat.hide.start", { name: person })}
              </Button>
            ) : null}
            {yours ? null : (
              <Button onClick={() => actions.report(message)}>{t("chat.report")}</Button>
            )}
            {mute && from && !yours ? (
              <Button onClick={() => mute(from.person, !muted)}>
                {t(muted ? "chat.unmute" : "chat.mute", { name: person })}
              </Button>
            ) : null}
          </div>
        </details>
      ) : null}
    </li>
  );
}
