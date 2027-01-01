import { useTranslation } from "react-i18next";
import { useWhen } from "../shared/useWhen";
import type { AppealView, Statement } from "./generated/protocol";

/**
 * A statement of reasons: what was done, under which rule, why and for how long, and how any
 * appeal stands. It never says who reported it or which moderator decided.
 */
export function StatementText({ statement }: { statement: Statement }) {
  const { t } = useTranslation();
  const when = useWhen();
  const { kind, place, rule, reason, called, flagged, automatic, given, ends, lifted, appeals } =
    statement;
  return (
    <div className="moderation__statement">
      <p>
        <strong>
          {t(kind === "ban" && place ? "moderation.done.banHere" : `moderation.done.${kind}`)}
        </strong>
      </p>
      {place ? (
        <p>
          {place.name === null
            ? t("moderation.statement.placeGone")
            : t("moderation.statement.place", { name: place.name })}
        </p>
      ) : null}
      {called !== null ? <p>{t("moderation.statement.called", { name: called })}</p> : null}
      {rule ? (
        <p>{t("moderation.statement.rule", { rule: t(`report.category.${rule}`) })}</p>
      ) : null}
      <p>{t("moderation.statement.reason")}</p>
      <blockquote className="moderation__words">{reason}</blockquote>
      <p className="hf-small board__muted">
        {t("moderation.statement.given", { when: when(given) })}{" "}
        {t(automatic ? "moderation.statement.automatic" : "moderation.statement.person")}
        {flagged ? ` ${t("moderation.statement.flagged")}` : null}
      </p>
      {lifted !== null ? (
        <p>{t("moderation.statement.lifted", { when: when(lifted) })}</p>
      ) : ends !== null ? (
        <p>{t("moderation.statement.ends", { when: when(ends) })}</p>
      ) : null}
      {appeals.map((appeal) => (
        <AppealText key={appeal.made} appeal={appeal} />
      ))}
    </div>
  );
}

function AppealText({ appeal: { made, in_place, decision } }: { appeal: AppealView }) {
  const { t } = useTranslation();
  const when = useWhen();
  if (!decision) {
    return (
      <p>
        {t("moderation.appeal.waiting", { when: when(made) })}{" "}
        {t(in_place ? "moderation.appeal.byPlace" : "moderation.appeal.byTeam")}
      </p>
    );
  }
  return (
    <>
      <p>
        {t(decision.overturned ? "moderation.appeal.overturned" : "moderation.appeal.upheld", {
          when: when(decision.at),
        })}
      </p>
      <blockquote className="moderation__words">{decision.reason}</blockquote>
      {decision.same_person ? (
        <p className="hf-small board__muted">{t("moderation.appeal.samePerson")}</p>
      ) : null}
    </>
  );
}
