import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import { answerAge } from "./api";
import type { AgeRequest } from "./generated/protocol";
import { ReasonForm } from "./ReasonForm";

/** People who say they're older than their account does, each with a way to answer (ADR 0174). */
export function Ages({
  rows,
  onAnswered,
}: {
  rows: AgeRequest[];
  onAnswered: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <section aria-labelledby={id} className="moderation__case">
      <h2 id={id} className="hf-heading">
        {t("moderation.ages.title", { count: rows.length })}
      </h2>
      <p>{t("moderation.ages.lead")}</p>
      <ul className="moderation__list">
        {rows.map((row) => (
          <li key={row.account} className="hf-paper">
            <Age row={row} onAnswered={onAnswered} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function Age({ row, onAnswered }: { row: AgeRequest; onAnswered: () => Promise<void> }) {
  const { t } = useTranslation();
  const when = useWhen();
  const id = useId();
  const [agree, setAgree] = useState<boolean>();
  const band = (which: string) => t(`account.age.band.${which}`, { defaultValue: which });
  const [from, to] = [band(row.from), band(row.to)];
  return (
    <div className="moderation__case">
      <h3 className="hf-subheading">{row.name ?? t("moderation.ages.unnamed")}</h3>
      <p>
        {row.from === row.to
          ? t("moderation.ages.same", { from })
          : t("moderation.ages.from", { from, to })}
      </p>
      <p className="hf-small board__muted">
        {t("moderation.ages.when", { asked: when(row.asked), made: when(row.made) })}
      </p>
      <ReasonForm
        label={t("moderation.ages.why")}
        help={t("moderation.act.told")}
        go={t("moderation.ages.go")}
        before={
          <fieldset className="moderation__choice">
            <legend>{t("moderation.ages.choose")}</legend>
            {[true, false].map((value) => (
              <label key={String(value)} className="board__check">
                <input
                  type="radio"
                  name={`${id}-agree`}
                  checked={agree === value}
                  onChange={() => setAgree(value)}
                />
                {t(value ? "moderation.ages.agree" : "moderation.ages.refuse")}
              </label>
            ))}
          </fieldset>
        }
        send={async (reason) => {
          if (agree === undefined) return "not-offered";
          const answer = await answerAge(row.account, { agree, reason });
          if (!answer.ok) return answer.reason;
          await onAnswered();
          return undefined;
        }}
      />
    </div>
  );
}
