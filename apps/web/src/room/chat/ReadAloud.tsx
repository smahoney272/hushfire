import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Channel, ChatMessage } from "../generated/protocol";
import { channelKey, type ChatState } from "./chat";
import { isHidden, type Hiding } from "./hidden";
import { isMentioned, type Mentionable } from "./mentions";

/** How many of the latest stay for a screen reader that's still reading. */
const KEPT = 5;

/**
 * Reads new messages out: those in the open channel whole, and only that there's one in any other. It has a
 * live region of its own, so neither the chat nor the game cuts the other off.
 */
export function ReadAloud({
  chat,
  open,
  nameOf,
  writer,
  people,
  hidden,
  inFull,
}: {
  chat: ChatState;
  open: Channel | undefined;
  nameOf: (channel: Channel) => string;
  writer: (message: ChatMessage) => string;
  people: Mentionable;
  /** Whose words this person would rather not see. */
  hidden: Hiding["hidden"];
  /** What a message says in full. */
  inFull: (words: string, claim: string | undefined) => string;
}) {
  const { t } = useTranslation();
  const known = useRef(new Set(chat.messages.map(({ id }) => id)));
  const [aloud, setAloud] = useState<{ id: string; text: string }[]>([]);
  useEffect(() => {
    // Earlier messages they asked for come before one they had, and new ones after all of those.
    const last = chat.messages.findLastIndex(({ id }) => known.current.has(id));
    const fresh = chat.messages.slice(last + 1);
    for (const { id } of chat.messages) known.current.add(id);
    const said = fresh.flatMap((message) => {
      const { id, says, yours, channel } = message;
      if (yours || !("words" in says) || isHidden(hidden, message)) return [];
      const here = open !== undefined && channelKey(channel) === channelKey(open);
      const { words, claim } = says.words;
      const you = isMentioned(words, people);
      const text = here
        ? t(you ? "chat.aloudYou" : "chat.aloud", {
            name: writer(message),
            words: inFull(words, claim),
          })
        : t(you ? "chat.elsewhereYou" : "chat.elsewhere", { channel: nameOf(channel) });
      return [{ id, text }];
    });
    if (said.length > 0) setAloud((before) => [...before, ...said].slice(-KEPT));
  }, [chat.messages, hidden, inFull, nameOf, open, people, t, writer]);
  // What's been taken down can't be read back from here either.
  const up = new Set(
    chat.messages
      .filter((message) => "words" in message.says && !isHidden(hidden, message))
      .map(({ id }) => id),
  );
  return (
    <div className="hf-visually-hidden" role="log" aria-label={t("chat.news")}>
      {aloud
        .filter(({ id }) => up.has(id))
        .map(({ id, text }) => (
          <p key={id}>{text}</p>
        ))}
    </div>
  );
}
