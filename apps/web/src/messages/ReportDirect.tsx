import { Button } from "@hushfire/ui";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { ReportForm } from "../report/ReportForm";
import { categories } from "../room/ReportPanel";
import type { Category } from "../report/generated/protocol";
import type { Reporting } from "../report/ReportForm";

interface ReportDirectProps {
  message: { id: string; words: string | null };
  /** Its heading. */
  title: string;
  send: (category: Category, words: string) => Promise<Reporting>;
  onClose: () => void;
}

/** Reporting a direct message. Whoever wrote it isn't told. */
export function ReportDirect({ message, title, send, onClose }: ReportDirectProps) {
  const { t } = useTranslation();
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), [message]);
  return (
    <section className="board__section" aria-labelledby="messages-report">
      <h2 id="messages-report" ref={heading} tabIndex={-1} className="hf-heading">
        {title}
      </h2>
      <p>{t("messages.report.lead")}</p>
      <blockquote className="chat__quote">{message.words ?? t("messages.takenBack")}</blockquote>
      <ReportForm
        key={message.id}
        categories={categories}
        most={1000}
        needsWords={false}
        send={send}
        buttons={<Button onClick={onClose}>{t("report.room.cancel")}</Button>}
      >
        <div className="board__buttons">
          <Button variant="primary" onClick={onClose}>
            {t("messages.report.close")}
          </Button>
        </div>
      </ReportForm>
    </section>
  );
}
