import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { CheckedName, ModerationRefused } from "./generated/protocol";
import { ReasonForm } from "./ReasonForm";

interface NameCheckedProps {
  name: CheckedName;
  /** Allows it, or no longer does. Without this, someone else has the case. */
  send: ((allow: boolean, reason: string) => Promise<ModerationRefused | undefined>) | undefined;
}

/** What the name check found, and letting everyone here use it. */
export function NameChecked({ name, send }: NameCheckedProps) {
  const { t } = useTranslation();
  const id = useId();
  const { allowed, checked } = name;
  return (
    <section aria-labelledby={id} className="moderation__case">
      <h2 id={id} className="hf-heading">
        {t("moderation.name.title")}
      </h2>
      <p>{t(`moderation.name.${checked.outcome}.${checked.part}`, { text: checked.text })}</p>
      <p>{t(allowed ? "moderation.name.allowed" : "moderation.name.notAllowed")}</p>
      {send ? (
        <details className="board__more">
          <summary>{t(allowed ? "moderation.name.stop" : "moderation.name.allow")}</summary>
          <ReasonForm
            key={String(allowed)}
            label={t("moderation.name.reason")}
            help={t("moderation.name.help")}
            go={t(allowed ? "moderation.name.stopGo" : "moderation.name.allowGo")}
            send={(reason) => send(!allowed, reason)}
          />
        </details>
      ) : null}
    </section>
  );
}
