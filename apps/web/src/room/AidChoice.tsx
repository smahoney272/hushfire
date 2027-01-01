import type { Aid } from "@hushfire/engine";
import { useId } from "react";
import { useTranslation } from "react-i18next";

const AIDS: readonly Aid[] = ["notes", "claims"];

interface AidChoiceProps {
  /** The aids the room's players do without. */
  without: readonly Aid[];
  onChange: (without: Aid[]) => void;
}

/** What helps a room's players keep track: everything, unless whoever opens it turns some off. */
export function AidChoice({ without, onChange }: AidChoiceProps) {
  const { t } = useTranslation();
  const help = useId();
  return (
    <fieldset className="board__field" aria-describedby={help}>
      <legend>{t("room.aids.legend")}</legend>
      <p id={help} className="hf-small board__muted">
        {t("room.aids.help")}
      </p>
      {AIDS.map((aid) => (
        <label key={aid} className="board__check">
          <input
            type="checkbox"
            checked={!without.includes(aid)}
            onChange={({ target }) =>
              onChange(
                AIDS.filter((each) => (each === aid ? !target.checked : without.includes(each))),
              )
            }
          />
          <span>{t(`room.aids.${aid}`)}</span>
        </label>
      ))}
    </fieldset>
  );
}
