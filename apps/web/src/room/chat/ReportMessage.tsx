import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ReportForm, type Reporting } from "../../report/ReportForm";
import { useTableWords } from "../../board/words";
import type { Category, ChatMessage } from "../generated/protocol";
import { categories } from "../ReportPanel";
import { useClaim } from "../../board/useClaim";

const nobody: string[] = [];

interface ReportMessageProps {
  message: ChatMessage;
  /** The game being played, such as `werewolf`, for its roles' names. */
  game: string | undefined;
  send: (message: string, category: Category, words: string) => Promise<Reporting>;
  onClose: () => void;
  /** A way out of the room, offered once it's sent. */
  leave: ReactNode;
}

/** Reporting something written in the chat. As with reporting someone, nobody else is told. */
export function ReportMessage({ message, game, send, onClose, leave }: ReportMessageProps) {
  const { t } = useTranslation();
  const id = useId();
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => title.current?.focus(), []);
  const inFull = useClaim(useTableWords(nobody, game).wording);
  const { from, says } = message;
  return (
    <section className="board__section room__keep" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} ref={title} tabIndex={-1} className="hf-subheading">
        {t("chat.reportTitle")}
      </h2>
      <p>{t("chat.reportLead")}</p>
      <p>{t("chat.reportFrom", { name: from?.name ?? t(from ? "chat.gone" : "chat.unnamed") })}</p>
      <blockquote className="chat__quote">
        {"words" in says
          ? inFull(says.words.words, says.words.claim)
          : t(`chat.removed.${says.removed}`)}
      </blockquote>
      <ReportForm
        categories={categories}
        most={1000}
        needsWords={false}
        send={(category, words) => send(message.id, category, words)}
        buttons={<Button onClick={onClose}>{t("report.room.cancel")}</Button>}
      >
        <p>{t("report.room.after")}</p>
        <div className="board__buttons">
          <Button variant="primary" onClick={onClose}>
            {t("report.room.done")}
          </Button>
          {leave}
        </div>
      </ReportForm>
    </section>
  );
}
