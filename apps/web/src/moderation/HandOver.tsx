import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { saveJson } from "../shared/save";
import { useWhen } from "../shared/useWhen";
import { downloadEvidence } from "./api";
import type { Authority, ModerationRefused, Referral, Referring } from "./generated/protocol";
import { ReasonForm } from "./ReasonForm";

const authorities: readonly Authority[] = ["police", "nca", "ncmec", "other"];

interface HandOverProps {
  /** The case. */
  id: string;
  /** Whom it's been reported to already, the latest first. */
  referrals: Referral[];
  /** Records whom it was reported to, and says why it couldn't, if it couldn't. */
  refer: (referring: Referring) => Promise<ModerationRefused | undefined>;
}

/** Taking a case to the police or a reporting centre: its evidence, and a record of doing it. */
export function HandOver({ id, referrals, refer }: HandOverProps) {
  const { t } = useTranslation();
  const when = useWhen();
  const [saved, setSaved] = useState(false);
  return (
    <>
      {referrals.length > 0 ? (
        <>
          <h3 className="hf-subheading">{t("moderation.handOver.done")}</h3>
          <ul className="moderation__list">
            {referrals.map((referral, at) => (
              <li key={at} className="hf-paper">
                <p>
                  <strong>{t(`moderation.handOver.to.${referral.to}`)}</strong>
                </p>
                <p>{when(referral.at)}</p>
                {referral.reference ? (
                  <p>{t("moderation.handOver.known", { reference: referral.reference })}</p>
                ) : null}
              </li>
            ))}
          </ul>
        </>
      ) : null}
      <details className="board__more">
        <summary>{t("moderation.handOver.title")}</summary>
        <p>{t("moderation.handOver.danger")}</p>
        <p>{t("moderation.handOver.lead")}</p>
        <ReasonForm
          label={t("moderation.handOver.reason")}
          help={t("moderation.handOver.help")}
          go={t("moderation.handOver.download")}
          send={async (reason) => {
            setSaved(false);
            const answer = await downloadEvidence(id, reason);
            if (!answer.ok) return answer.reason;
            saveJson(answer.value, t("moderation.handOver.file", { id }));
            setSaved(true);
            return undefined;
          }}
        />
        <p role="status">{saved ? t("moderation.handOver.saved") : ""}</p>
        <ReferForm refer={refer} />
      </details>
    </>
  );
}

function ReferForm({ refer }: Pick<HandOverProps, "refer">) {
  const { t } = useTranslation();
  const id = useId();
  const [to, setTo] = useState<Authority>("police");
  const [reference, setReference] = useState("");
  const [at, setAt] = useState("");
  const [problem, setProblem] = useState<ModerationRefused>();
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    setBusy(true);
    // The field gives a time on this device's clock.
    const seconds = at === "" ? undefined : Math.floor(new Date(at).getTime() / 1000);
    const refused = await refer({
      to,
      ...(reference.trim() === "" ? {} : { reference: reference.trim() }),
      ...(seconds === undefined ? {} : { at: seconds }),
    });
    setBusy(false);
    setProblem(refused);
    if (!refused) {
      setReference("");
      setAt("");
    }
  };

  return (
    <form
      className="board__start"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy) void submit();
      }}
    >
      <h3 className="hf-subheading">{t("moderation.handOver.record")}</h3>
      <p>{t("moderation.handOver.holds")}</p>
      <div className="board__field">
        <label htmlFor={`${id}-to`}>{t("moderation.handOver.whom")}</label>
        <select
          id={`${id}-to`}
          value={to}
          onChange={(event) => setTo(event.target.value as Authority)}
        >
          {authorities.map((value) => (
            <option key={value} value={value}>
              {t(`moderation.handOver.to.${value}`)}
            </option>
          ))}
        </select>
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-reference`}>{t("moderation.handOver.reference")}</label>
        <p id={`${id}-reference-help`} className="hf-small board__muted">
          {t("moderation.handOver.referenceHelp")}
        </p>
        <input
          id={`${id}-reference`}
          type="text"
          autoComplete="off"
          maxLength={200}
          value={reference}
          aria-describedby={`${id}-reference-help`}
          onChange={(event) => setReference(event.target.value)}
        />
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-at`}>{t("moderation.handOver.when")}</label>
        <p id={`${id}-at-help`} className="hf-small board__muted">
          {t("moderation.handOver.whenHelp")}
        </p>
        <input
          id={`${id}-at`}
          type="datetime-local"
          value={at}
          aria-invalid={problem === "not-yet"}
          aria-describedby={`${id}-at-help${problem ? ` ${id}-problem` : ""}`}
          onChange={(event) => setAt(event.target.value)}
        />
      </div>
      {problem ? (
        <p id={`${id}-problem`} role="alert" className="board__problem">
          {t(`moderation.problem.${problem}`)}
        </p>
      ) : null}
      <div className="board__buttons">
        <Button type="submit" variant="primary" aria-disabled={busy}>
          {t("moderation.handOver.go")}
        </Button>
      </div>
    </form>
  );
}
