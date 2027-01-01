import { Link, useParams } from "@tanstack/react-router";
import { useCallback, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePageTitle } from "../shared/usePageTitle";
import { useStepFocus } from "../shared/useStepFocus";
import { useWhen } from "../shared/useWhen";
import { fetchStatement, sendAppeal } from "./api";
import { ReasonForm } from "./ReasonForm";
import { StatementText } from "./StatementText";
import { useFetched } from "./useFetched";
import "../board/board.css";
import "./moderation.css";

/** The page an action's link opens. */
export function DecisionRoute() {
  const action = useParams({
    strict: false,
    select: (params: { action?: string }) => params.action ?? "",
  });
  return <DecisionScreen key={action} action={action} />;
}

/** What was decided about someone, and appealing against it, with or without an account. */
export function DecisionScreen({ action }: { action: string }) {
  const { t } = useTranslation();
  const id = useId();
  const when = useWhen();
  usePageTitle(t("moderation.decision.title"));
  const { value, problem, put } = useFetched(useCallback(() => fetchStatement(action), [action]));
  const [contact, setContact] = useState("");
  // Once the appeal is sent its form is gone, and the statement says so.
  const [sent, setSent] = useState(false);
  const screen = useStepFocus<HTMLDivElement>(sent ? "appealed" : "reading");
  const again = value?.appeals.length === 1;
  return (
    <div className="board" ref={screen}>
      <h1 className="hf-title">{t("moderation.decision.title")}</h1>
      {problem ? (
        <p role="alert">
          {t(
            problem === "not-found"
              ? "moderation.decision.missing"
              : `moderation.problem.${problem}`,
          )}
        </p>
      ) : null}
      {!value && !problem ? <p role="status">{t("moderation.loading")}</p> : null}
      {value ? <StatementText statement={value} /> : null}
      {value?.can_appeal ? (
        <section className="board__section" aria-labelledby={`${id}-appeal`}>
          <h2 id={`${id}-appeal`} className="hf-heading">
            {t(again ? "moderation.appeal.againTitle" : "moderation.appeal.title")}
          </h2>
          <p>
            {t(again ? "moderation.appeal.againLead" : "moderation.appeal.lead", {
              when: when(value.appeal_by),
            })}
          </p>
          <ReasonForm
            label={t("moderation.appeal.words")}
            help={t("moderation.appeal.help")}
            go={t("moderation.appeal.go")}
            most={4000}
            after={
              <div className="board__field">
                <label htmlFor={`${id}-contact`}>{t("report.contact.label")}</label>
                <p id={`${id}-contact-help`} className="hf-small board__muted">
                  {t("moderation.appeal.contact")}
                </p>
                <input
                  id={`${id}-contact`}
                  value={contact}
                  maxLength={300}
                  autoComplete="email"
                  aria-describedby={`${id}-contact-help`}
                  onChange={(event) => setContact(event.target.value)}
                />
              </div>
            }
            send={async (words) => {
              const answer = await sendAppeal(action, {
                words,
                ...(contact.trim() ? { contact: contact.trim() } : {}),
              });
              if (!answer.ok) return answer.reason;
              put(answer.value);
              setSent(true);
              return undefined;
            }}
          />
        </section>
      ) : null}
      {value ? <p className="hf-small">{t("moderation.decision.keep")}</p> : null}
      <div className="board__buttons">
        <Link to="/" className="hf-button hf-button--secondary">
          {t("nav.home")}
        </Link>
      </div>
    </div>
  );
}
