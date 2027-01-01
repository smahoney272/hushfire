import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import { meaning, type SettingName } from "../safety/words";
import type { SafetySettings } from "./generated/protocol";

interface ConfirmLooserProps {
  /** What the server says the change loosens. */
  loosens: readonly SettingName[];
  from: SafetySettings;
  to: SafetySettings;
  onAgree: () => void;
  onBack: () => void;
}

/** What loosening settings exposes, before an operator agrees to it. */
export function ConfirmLooser({ loosens, from, to, onAgree, onBack }: ConfirmLooserProps) {
  const { t, i18n } = useTranslation();
  return (
    <>
      <h1 className="hf-title">{t("console.looser.title")}</h1>
      <p>{t("console.looser.lead")}</p>
      <ul className="console__list">
        {loosens.map((name) => (
          <li key={name} className="hf-paper console__looser">
            <h2 className="hf-subheading">{t(`safety.name.${name}`)}</h2>
            <p>{t(`console.exposes.${name}`)}</p>
            <dl>
              <dt>{t("console.looser.now")}</dt>
              <dd>{meaning(name, from, t, i18n.language)}</dd>
              <dt>{t("console.looser.after")}</dt>
              <dd>{meaning(name, to, t, i18n.language)}</dd>
            </dl>
          </li>
        ))}
      </ul>
      <p>{t("console.looser.logged")}</p>
      <div className="board__buttons">
        <Button onClick={onAgree}>{t("console.looser.go")}</Button>
        <Button variant="primary" onClick={onBack}>
          {t("console.looser.back")}
        </Button>
      </div>
    </>
  );
}
