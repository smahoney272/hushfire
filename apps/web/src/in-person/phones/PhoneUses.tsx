import { PHONE_USES, type PhoneUse } from "@hushfire/engine";
import { useId } from "react";
import { useTranslation } from "react-i18next";

interface PhoneUsesProps {
  uses: readonly PhoneUse[];
  onChange: (uses: PhoneUse[]) => void;
}

/** What players' phones are for. The Narrator does whatever is left off by hand, for everyone alike. */
export function PhoneUses({ uses, onChange }: PhoneUsesProps) {
  const { t } = useTranslation();
  const help = useId();
  return (
    <fieldset className="board__field" aria-describedby={help}>
      <legend>{t("inPerson.phones.uses.legend")}</legend>
      <p id={help} className="hf-small board__muted">
        {t("inPerson.phones.uses.help")}
      </p>
      {PHONE_USES.map((use) => (
        <label key={use} className="board__check">
          <input
            type="checkbox"
            checked={uses.includes(use)}
            onChange={({ target }) =>
              onChange(
                PHONE_USES.filter((each) => (each === use ? target.checked : uses.includes(each))),
              )
            }
          />
          <span>{t(`inPerson.phones.uses.${use}`)}</span>
        </label>
      ))}
    </fieldset>
  );
}
