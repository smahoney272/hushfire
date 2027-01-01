import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../instance";
import type { Category, ReportRefused } from "./generated/protocol";
import { ReportProgressLink } from "./ReportProgressLink";
import "../board/board.css";

const urgent: readonly Category[] = ["child-safety", "threats", "intimate-images"];

/** What became of a report: its id if it was kept, or why it wasn't. */
export type Reporting = { kept: string } | { refused: ReportRefused };

interface ReportFormProps {
  /** What can be wrong, in the order it's offered. */
  categories: readonly Category[];
  /** The most characters they can write. */
  most: number;
  /** Whether they have to say what happened. */
  needsWords: boolean;
  /** Sends it, and says what became of it. */
  send: (category: Category, words: string) => Promise<Reporting>;
  /** Fields before the others, such as whom it's about. */
  before?: ReactNode;
  /** Fields after the others. */
  after?: ReactNode;
  /** Buttons beside Send. */
  buttons?: ReactNode;
  /** Shown once it's sent. */
  children: ReactNode;
}

/** What's wrong and what happened, then what became of the report. */
export function ReportForm(props: ReportFormProps) {
  const { categories, most, needsWords, send, before, after, buttons, children } = props;
  const { t } = useTranslation();
  const id = useId();
  const [category, setCategory] = useState<Category | "">("");
  const [words, setWords] = useState("");
  const [problem, setProblem] = useState<ReportRefused | "no-category">();
  const [step, setStep] = useState<"writing" | "sending" | "sent">("writing");
  const [report, setReport] = useState("");
  const sent = useRef<HTMLParagraphElement>(null);
  // The button they pressed is gone.
  useEffect(() => {
    if (step === "sent") sent.current?.focus();
  }, [step]);

  if (step === "sent") {
    return (
      <>
        <p ref={sent} tabIndex={-1}>
          {t("report.sent", { name: instance.identity.name })}
        </p>
        <ReportProgressLink report={report} />
        {children}
      </>
    );
  }

  const submit = async () => {
    if (category === "") {
      setProblem("no-category");
      return;
    }
    if (needsWords && words.trim() === "") {
      setProblem("no-words");
      return;
    }
    setProblem(undefined);
    setStep("sending");
    const outcome = await send(category, words.trim());
    if ("kept" in outcome) {
      setReport(outcome.kept);
      setStep("sent");
      return;
    }
    setProblem(outcome.refused);
    setStep("writing");
  };

  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (step === "writing") void submit();
      }}
    >
      {before}
      <div className="board__field">
        <label htmlFor={`${id}-category`}>{t("report.category.label")}</label>
        <select
          id={`${id}-category`}
          value={category}
          required
          aria-invalid={problem === "no-category"}
          aria-describedby={problem === "no-category" ? `${id}-problem` : undefined}
          onChange={(event) => setCategory(event.target.value as Category | "")}
        >
          <option value="">{t("report.category.choose")}</option>
          {categories.map((value) => (
            <option key={value} value={value}>
              {t(`report.category.${value}`)}
            </option>
          ))}
        </select>
      </div>
      {/* Always there, so a screen reader hears what's put in it. */}
      <div role="status">
        {category !== "" && urgent.includes(category) ? <p>{t("report.urgent")}</p> : null}
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-words`}>
          {t(needsWords ? "report.words.label" : "report.words.optional")}
        </label>
        <p id={`${id}-words-help`} className="hf-small board__muted">
          {t("report.words.help", { most })}
        </p>
        <textarea
          id={`${id}-words`}
          rows={4}
          maxLength={most}
          value={words}
          required={needsWords}
          aria-invalid={problem === "no-words" || problem === "too-long"}
          aria-describedby={`${id}-words-help${problem === "no-words" || problem === "too-long" ? ` ${id}-problem` : ""}`}
          onChange={(event) => setWords(event.target.value)}
        />
      </div>
      {after}
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`report.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={step === "sending"}>
          {t(step === "sending" ? "report.sending" : "report.send")}
        </Button>
        {buttons}
      </div>
    </form>
  );
}
