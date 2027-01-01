import { useTranslation } from "react-i18next";
import { liftAction } from "../moderation/api";
import { ReasonForm } from "../moderation/ReasonForm";
import { useWhen } from "../shared/useWhen";
import type { BanView } from "./generated/protocol";
import type { SpaceNews } from "./News";
import { Part } from "./Part";
import type { Change } from "./usePlace";

interface BansPartProps {
  /** Nothing for someone who doesn't deal with reports. */
  bans: BanView[] | null;
  news: SpaceNews | undefined;
  change: Change;
}

/** Who is banned from a space or a group, and ending a ban early. */
export function BansPart({ bans, news, change }: BansPartProps) {
  const { t } = useTranslation();
  const when = useWhen();
  if (bans === null) return null;
  return (
    <Part at="bans" news={news} title={t("spaces.bans.title")}>
      {bans.length === 0 ? <p>{t("spaces.bans.none")}</p> : null}
      <ul className="spaces__list">
        {bans.map(({ action, name: called, reason, given, ends }) => {
          const name = called ?? t("spaces.bans.gone");
          return (
            <li key={action}>
              <strong>{name}</strong>
              <blockquote className="moderation__words">{reason}</blockquote>
              <p className="hf-small board__muted">
                {t("moderation.statement.given", { when: when(given) })}{" "}
                {ends === null
                  ? t("spaces.bans.forGood")
                  : t("moderation.statement.ends", { when: when(ends) })}
              </p>
              <details className="spaces__manage">
                <summary>{t("spaces.bans.end", { name })}</summary>
                <ReasonForm
                  label={t("moderation.case.liftReason")}
                  help={t("moderation.case.liftHelp")}
                  go={t("moderation.case.liftGo")}
                  send={async (why) => {
                    const answer = await liftAction(action, why);
                    if (!answer.ok) return answer.reason;
                    const done = () => Promise.resolve({ ok: true as const, value: null });
                    await change("bans", done, t("spaces.bans.ended", { name }));
                    return undefined;
                  }}
                />
              </details>
            </li>
          );
        })}
      </ul>
    </Part>
  );
}
