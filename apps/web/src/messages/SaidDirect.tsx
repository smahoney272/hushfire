import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import { piecesOf } from "../room/chat/chat";
import { useWhen } from "../shared/useWhen";
import type { DirectMessage } from "../spaces/generated/protocol";

interface SaidDirectProps {
  message: DirectMessage;
  /** What the other is called. */
  name: string;
  onTakeBack: () => void;
  onReport: () => void;
}

/** One direct message, and what can be done about it. */
export function SaidDirect({ message, name, onTakeBack, onReport }: SaidDirectProps) {
  const { t } = useTranslation();
  const when = useWhen();
  const { mine, words, links, at } = message;
  const writer = mine ? t("messages.you") : name;
  return (
    <li className="chat__message" data-yours={mine}>
      <p className="chat__by hf-small">
        <strong>{writer}</strong> <span className="board__muted">{when(at)}</span>
      </p>
      {words === null ? (
        <p className="board__muted">{t(mine ? "messages.takenBackByYou" : "messages.takenBack")}</p>
      ) : (
        <p className="chat__words">
          {piecesOf(words, links).map(({ text, link }, n) =>
            link ? (
              <a key={n} href={text} target="_blank" rel="noopener noreferrer nofollow">
                {text}
              </a>
            ) : (
              text
            ),
          )}
        </p>
      )}
      {!mine || words !== null ? (
        <details className="chat__more">
          <summary>
            {t("chat.more")}
            <span className="hf-visually-hidden"> {t("chat.moreAbout", { name: writer })}</span>
          </summary>
          <div className="board__buttons">
            {mine ? (
              <Button onClick={onTakeBack}>{t("messages.takeBack")}</Button>
            ) : (
              <Button onClick={onReport}>{t("chat.report")}</Button>
            )}
          </div>
        </details>
      ) : null}
    </li>
  );
}
