import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { askReview } from "./api";
import type { Part, ReportRefused } from "./generated/protocol";
import { ReportProgressLink } from "./ReportProgressLink";
import "../board/board.css";

/** The most characters they can say about it. */
const most = 1000;

/** Asks a moderator to allow a name or pronouns that were refused. They can carry on with another. */
export function NameReview({ part, text }: { part: Part; text: string }) {
  const { t } = useTranslation();
  const id = useId();
  const [words, setWords] = useState("");
  const [problem, setProblem] = useState<ReportRefused>();
  const [sending, setSending] = useState(false);
  const [report, setReport] = useState<string>();
  const sent = useRef<HTMLParagraphElement>(null);
  // The button they pressed is gone.
  useEffect(() => {
    if (report !== undefined) sent.current?.focus();
  }, [report]);

  if (report !== undefined) {
    return (
      <section>
        <p ref={sent} tabIndex={-1}>
          {t("report.name.sent")}
        </p>
        <ReportProgressLink report={report} />
      </section>
    );
  }

  const submit = async () => {
    setProblem(undefined);
    setSending(true);
    const outcome = await askReview({ part, text, words: words.trim() });
    setSending(false);
    if ("kept" in outcome) setReport(outcome.kept);
    else setProblem(outcome.refused);
  };

  return (
    <details className="board__more">
      <summary>{t("report.name.title")}</summary>
      <form
        className="board__start"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          if (!sending) void submit();
        }}
      >
        <p>{t("report.name.lead", { text })}</p>
        <div className="board__field">
          <label htmlFor={`${id}-words`}>{t("report.name.words")}</label>
          <p id={`${id}-help`} className="hf-small board__muted">
            {t("report.words.help", { most })}
          </p>
          <textarea
            id={`${id}-words`}
            rows={3}
            maxLength={most}
            value={words}
            aria-describedby={`${id}-help`}
            onChange={(event) => setWords(event.target.value)}
          />
        </div>
        {problem ? (
          <p role="alert" className="board__problem">
            {t(`report.problem.${problem}`)}
          </p>
        ) : null}
        <div className="board__buttons">
          <Button type="submit" aria-disabled={sending}>
            {t(sending ? "report.sending" : "report.name.go")}
          </Button>
        </div>
      </form>
    </details>
  );
}
