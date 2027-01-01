import { useTranslation } from "react-i18next";
import { useTableWords } from "../board/words";
import { useChannelName } from "../board/useChannelName";
import { useClaim } from "../board/useClaim";
import type { ChatMessage } from "../room/generated/protocol";
import { useWhen } from "../shared/useWhen";
import type { QuotedChat } from "./evidence";
import { useList } from "../shared/formats";

interface ChatShownProps {
  chat: QuotedChat;
  /** Who was in each seat. */
  names: string[];
  /** The game being played, such as `werewolf`, for its words. */
  game: string | undefined;
}

/** A reported message among those round it, to read and not to answer. */
export function ChatShown({ chat, names, game }: ChatShownProps) {
  const { t } = useTranslation();
  const when = useWhen();
  const list = useList();
  // As the Narrator has them, so a private line says whose it is.
  const table = useTableWords(names, game);
  const channelName = useChannelName(table, true);
  const inFull = useClaim(table.wording);
  // They were all in the one channel.
  const [first] = chat.messages;
  const said = ({ id, says }: ChatMessage) => {
    if ("words" in says) return inFull(says.words.words, says.words.claim);
    const gone = t(`moderation.evidence.removed.${says.removed}`);
    return id === chat.message ? `${inFull(chat.words, chat.claim)} (${gone})` : gone;
  };
  return (
    <>
      <h3 className="hf-subheading">{t("moderation.evidence.chat")}</h3>
      {first ? (
        <p>{t("moderation.evidence.channel", { channel: channelName(first.channel) })}</p>
      ) : null}
      <ol className="moderation__chat">
        {chat.messages.map((message) => (
          <li key={message.id}>
            <p className="hf-small">
              {message.id === chat.message ? (
                <strong>{t("moderation.evidence.reportedMessage")} </strong>
              ) : null}
              {message.from
                ? (message.from.name ?? t("moderation.evidence.gone"))
                : t("moderation.evidence.unnamed")}{" "}
              <span className="board__muted">{when(message.at)}</span>
            </p>
            {message.with?.length ? (
              <p className="hf-small">
                {t("moderation.evidence.sideRoom", { names: list(message.with) })}
              </p>
            ) : null}
            <p className="moderation__said">{said(message)}</p>
            {message.id === chat.message && chat.earlier_words?.length ? (
              <>
                <p className="hf-small">{t("moderation.evidence.saidBefore")}</p>
                <ol className="moderation__chat">
                  {chat.earlier_words.map((words, n) => (
                    <li key={n} className="moderation__said">
                      {words}
                    </li>
                  ))}
                </ol>
              </>
            ) : null}
          </li>
        ))}
      </ol>
    </>
  );
}
