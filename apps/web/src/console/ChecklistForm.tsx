import { Button } from "@hushfire/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { saveChecklist } from "./api";
import type { Checklist } from "./generated/protocol";

const MOST_IN_LEAD = 160;

interface ChecklistFormProps {
  /** What's in force. */
  checklist: Checklist;
  onSaved: () => Promise<void>;
}

/** The safeguarding lead, how fast urgent reports are looked at, and going without. */
export function ChecklistForm({ checklist, onSaved }: ChecklistFormProps) {
  const { t } = useTranslation();
  const id = useId();
  const [lead, setLead] = useState(checklist.lead ?? "");
  const [hours, setHours] = useState(checklist.response_hours?.toString() ?? "");
  const [waived, setWaived] = useState(checklist.waived);
  const [asking, setAsking] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [done, setDone] = useState("");
  const busy = useRef(false);
  const sure = useRef<HTMLHeadingElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (asking) sure.current?.focus();
  }, [asking]);

  const save = async (agreed: boolean) => {
    if (busy.current) return;
    busy.current = true;
    setProblem(undefined);
    setDone("");
    const answer = await saveChecklist({
      lead,
      response_hours: hours === "" ? null : Number(hours),
      waived,
      agreed,
    });
    busy.current = false;
    // Waiving it needs an answer to what that means first.
    if (!answer.ok && answer.refusal.reason === "loosens" && !agreed) {
      setAsking(true);
      return;
    }
    if (asking) {
      setAsking(false);
      heading.current?.focus();
    }
    if (answer.ok) {
      await onSaved();
      setDone(t("console.safeguarding.saved"));
    } else setProblem(t(`console.problem.${answer.refusal.reason}`));
  };

  return (
    <form
      className="board__start"
      noValidate
      aria-labelledby={`${id}-title`}
      onSubmit={(event) => {
        event.preventDefault();
        void save(false);
      }}
    >
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1} className="hf-heading">
        {t("console.safeguarding.checklist")}
      </h2>
      <p>{t("console.safeguarding.public")}</p>
      <div className="board__field">
        <label htmlFor={`${id}-lead`}>{t("console.safeguarding.who")}</label>
        <p id={`${id}-lead-help`} className="hf-small board__muted">
          {t("console.safeguarding.whoHelp")}
        </p>
        <input
          id={`${id}-lead`}
          type="text"
          autoComplete="off"
          maxLength={MOST_IN_LEAD}
          value={lead}
          aria-describedby={`${id}-lead-help`}
          onChange={(event) => setLead(event.target.value)}
        />
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-hours`}>{t("console.safeguarding.hours")}</label>
        <p id={`${id}-hours-help`} className="hf-small board__muted">
          {t("console.safeguarding.hoursHelp")}
        </p>
        <input
          id={`${id}-hours`}
          inputMode="numeric"
          autoComplete="off"
          maxLength={2}
          value={hours}
          aria-describedby={`${id}-hours-help`}
          onChange={(event) => setHours(event.target.value.replace(/\D/g, ""))}
        />
      </div>
      <label className="board__check">
        <input
          type="checkbox"
          checked={waived}
          onChange={(event) => {
            setWaived(event.target.checked);
            setAsking(false);
          }}
        />
        {t("console.safeguarding.waive")}
      </label>
      {problem ? (
        <p role="alert" className="board__problem">
          {problem}
        </p>
      ) : null}
      {asking ? (
        <div className="hf-paper console__looser">
          <h3 ref={sure} tabIndex={-1} className="hf-subheading">
            {t("console.safeguarding.sure")}
          </h3>
          <p>{t("console.safeguarding.sureLead")}</p>
          <p>{t("console.safeguarding.sureLogged")}</p>
          <div className="board__buttons">
            <Button onClick={() => void save(true)}>{t("console.safeguarding.sureGo")}</Button>
            <Button
              variant="primary"
              onClick={() => {
                setWaived(false);
                setAsking(false);
                heading.current?.focus();
              }}
            >
              {t("console.looser.back")}
            </Button>
          </div>
        </div>
      ) : (
        <div className="board__buttons">
          <Button type="submit" variant="primary">
            {t("console.safeguarding.save")}
          </Button>
        </div>
      )}
      <p role="status">{done}</p>
    </form>
  );
}
