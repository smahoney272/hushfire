import { Button } from "@hushfire/ui";
import { useId, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { readBorn } from "./age";
import type { Born } from "../room/generated/protocol";

interface BornFormProps {
  /** What's kept of the answer. */
  help: string;
  /** Set when the server couldn't take the last answer. */
  problem?: boolean | undefined;
  onAnswer: (born: Born) => void;
  /** More buttons, after the one that sends it. */
  children?: ReactNode;
}

/**
 * Asks for a month and year of birth. Nothing in it hints at what age matters: no default, and the same words for
 * everyone (safety.md section 2).
 */
export function BornForm({ help, problem: rejected, onAnswer, children }: BornFormProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [month, setMonth] = useState("");
  const [year, setYear] = useState("");
  const [problem, setProblem] = useState(rejected ?? false);
  const months = useMemo(() => {
    const format = new Intl.DateTimeFormat(i18n.language, { month: "long", timeZone: "UTC" });
    return Array.from({ length: 12 }, (_, m) => format.format(Date.UTC(2000, m, 1)));
  }, [i18n.language]);

  const submit = () => {
    const born = readBorn(month, year);
    setProblem(born === undefined);
    if (born) onAnswer(born);
  };
  const described = `${id}-help${problem ? ` ${id}-problem` : ""}`;
  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <fieldset className="room__born">
        <legend className="hf-subheading">{t("room.age.question")}</legend>
        <p id={`${id}-help`} className="hf-small board__muted">
          {help}
        </p>
        <div className="room__born-fields">
          <div className="board__field">
            <label htmlFor={`${id}-month`}>{t("room.age.month")}</label>
            <select
              id={`${id}-month`}
              value={month}
              autoComplete="bday-month"
              aria-describedby={described}
              aria-invalid={problem}
              onChange={(event) => setMonth(event.target.value)}
            >
              <option value="">{t("room.age.choose")}</option>
              {months.map((name, m) => (
                <option key={name} value={m + 1}>
                  {name}
                </option>
              ))}
            </select>
          </div>
          <div className="board__field">
            <label htmlFor={`${id}-year`}>{t("room.age.year")}</label>
            <input
              id={`${id}-year`}
              value={year}
              inputMode="numeric"
              autoComplete="bday-year"
              maxLength={4}
              aria-describedby={described}
              aria-invalid={problem}
              onChange={(event) => setYear(event.target.value)}
            />
          </div>
        </div>
      </fieldset>
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t("room.age.problem")}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary">
          {t("room.age.go")}
        </Button>
        {children}
      </div>
    </form>
  );
}
