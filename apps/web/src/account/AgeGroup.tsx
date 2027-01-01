import { Button, useAnnounce } from "@hushfire/ui";
import { useNavigate } from "@tanstack/react-router";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Born } from "../room/generated/protocol";
import { useAccount } from "./AccountProvider";
import { turnAway } from "./age";
import { correctAge } from "./api";
import { BornForm } from "./BornForm";
import type { AccountView } from "./generated/protocol";
import { problemOf, type Problem } from "./problem";
import { ProblemText } from "./ProblemText";

type Step = "closed" | "asking" | Born;

/**
 * The age group an account has, and correcting the month and year of birth behind it (ADR 0174). It says everything that
 * can follow before sending, and to everyone alike, so nothing hints at what age matters.
 */
export function AgeGroup({ account }: { account: AccountView }) {
  const { t, i18n } = useTranslation();
  const announce = useAnnounce();
  const navigate = useNavigate();
  const { signedIn, signedOut } = useAccount();
  const [step, setStep] = useState<Step>("closed");
  const [problem, setProblem] = useState<Problem | null>(null);
  const id = useId();
  const asked = account.age_asked;

  const send = async (born: Born) => {
    const answer = await correctAge(born);
    if (!answer.ok) {
      setProblem(problemOf(answer));
      return;
    }
    const { account: now, decision } = answer.value;
    if (now) {
      setProblem(null);
      setStep("closed");
      signedIn(now);
      announce(t(now.age_asked ? "account.age.asked" : "account.age.done"));
      return;
    }
    turnAway();
    signedOut();
    if (decision) await navigate({ to: "/decision/$action", params: { action: decision } });
  };

  const month = (born: Born) =>
    new Intl.DateTimeFormat(i18n.language, {
      month: "long",
      year: "numeric",
      timeZone: "UTC",
    }).format(Date.UTC(born.year, born.month - 1, 1));

  return (
    <section className="account__section hf-paper" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`} className="hf-subheading">
        {t("account.age.title")}
      </h2>
      <p>
        {t("account.age.now", {
          band: t(`account.age.band.${account.age_band}`, { defaultValue: account.age_band }),
        })}
      </p>
      {asked?.refused === null ? <p>{t("account.age.waiting")}</p> : null}
      {asked?.refused ? (
        <>
          <p>{t("account.age.refused")}</p>
          <blockquote>{asked.refused}</blockquote>
        </>
      ) : null}
      {step === "closed" ? (
        <>
          <p>{t("account.age.wrong")}</p>
          <div className="board__buttons">
            <Button onClick={() => setStep("asking")}>{t("account.age.change")}</Button>
          </div>
        </>
      ) : null}
      {step === "asking" ? (
        <BornForm help={t("account.age.help")} onAnswer={setStep}>
          <Button onClick={() => setStep("closed")}>{t("account.age.cancel")}</Button>
        </BornForm>
      ) : null}
      {typeof step === "object" ? (
        <div role="group" aria-labelledby={`${id}-check`}>
          <p id={`${id}-check`} role="alert">
            {t("account.age.check", { when: month(step) })}
          </p>
          <p>{t("account.age.younger")}</p>
          <p>{t("account.age.older")}</p>
          <ProblemText id={`${id}-problem`} problem={problem} />
          <div className="board__buttons">
            <Button variant="primary" onClick={() => void send(step)}>
              {t("account.age.yes")}
            </Button>
            <Button
              onClick={() => {
                setProblem(null);
                setStep("asking");
              }}
            >
              {t("account.age.back")}
            </Button>
          </div>
        </div>
      ) : null}
    </section>
  );
}
