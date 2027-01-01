import { useTranslation } from "react-i18next";
import type { PrivateTalk } from "../generated/protocol";

/** What limits players' talking in private in this game, and whether the Narrator reads it (ADR 0095). */
export function PrivateTalkRules({ talk }: { talk: PrivateTalk }) {
  const { t, i18n } = useTranslation();
  const { a_day, seconds, not_while_voting, narrator_reads } = talk;
  const long = (most: number) => {
    const [value, unit] = most % 60 === 0 ? [most / 60, "minute"] : [most, "second"];
    const style = { style: "unit", unit, unitDisplay: "long" } as const;
    return new Intl.NumberFormat(i18n.language, style).format(value);
  };
  return (
    <ul className="side__rules">
      {narrator_reads ? (
        <li>
          <strong>{t("side.rules.read")}</strong>
        </li>
      ) : null}
      {not_while_voting ? <li>{t("side.rules.voting")}</li> : null}
      {a_day === undefined ? null : <li>{t("side.rules.aDay", { count: a_day })}</li>}
      {seconds === undefined ? null : <li>{t("side.rules.long", { long: long(seconds) })}</li>}
    </ul>
  );
}
