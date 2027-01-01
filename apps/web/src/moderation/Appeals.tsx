import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { decideAppeal } from "./api";
import { Due } from "./CaseSummary";
import type { AppealRow } from "./generated/protocol";
import { ReasonForm } from "./ReasonForm";
import { StatementText } from "./StatementText";

/** The appeals waiting for someone, each with a way to decide it. */
export function Appeals({
  rows,
  onDecided,
}: {
  rows: AppealRow[];
  onDecided: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <section aria-labelledby={id} className="moderation__case">
      <h2 id={id} className="hf-heading">
        {t("moderation.desk.appeals", { count: rows.length })}
      </h2>
      {rows.length === 0 ? <p>{t("moderation.desk.noAppeals")}</p> : null}
      <ul className="moderation__list">
        {rows.map((row) => (
          <li key={row.statement.action} className="hf-paper">
            <AppealItem row={row} onDecided={onDecided} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function AppealItem({ row, onDecided }: { row: AppealRow; onDecided: () => Promise<void> }) {
  const { t } = useTranslation();
  const id = useId();
  const [overturn, setOverturn] = useState<boolean>();
  const { statement, words, contact, due, someone_else } = row;
  return (
    <div className="moderation__case">
      <StatementText statement={statement} />
      <p>{t("moderation.appeal.says")}</p>
      <blockquote className="moderation__words">{words}</blockquote>
      {contact ? <p>{t("moderation.evidence.contact", { contact })}</p> : null}
      <p className="hf-small board__muted">
        <Due due={due} />
      </p>
      {someone_else ? (
        <p>{t("moderation.appeal.someoneElse")}</p>
      ) : (
        <ReasonForm
          label={t("moderation.appeal.decision")}
          help={t("moderation.act.told")}
          go={t("moderation.appeal.decide")}
          before={
            <fieldset className="moderation__choice">
              <legend>{t("moderation.appeal.choose")}</legend>
              {[false, true].map((value) => (
                <label key={String(value)} className="board__check">
                  <input
                    type="radio"
                    name={`${id}-overturn`}
                    checked={overturn === value}
                    onChange={() => setOverturn(value)}
                  />
                  {t(value ? "moderation.appeal.undo" : "moderation.appeal.keep")}
                </label>
              ))}
            </fieldset>
          }
          send={async (reason) => {
            if (overturn === undefined) return "not-offered";
            const answer = await decideAppeal(statement.action, { overturn, reason });
            if (!answer.ok) return answer.reason;
            await onDecided();
            return undefined;
          }}
        />
      )}
    </div>
  );
}
