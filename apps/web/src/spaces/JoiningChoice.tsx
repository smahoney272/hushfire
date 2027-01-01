import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { Joining } from "./generated/protocol";

const ways: readonly Joining[] = ["open", "by-link"];

interface JoiningChoiceProps {
  chosen: Joining;
  onChoose: (joining: Joining) => void;
}

/** How people get into a group. */
export function JoiningChoice({ chosen, onChoose }: JoiningChoiceProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <fieldset className="spaces__choice">
      <legend className="hf-subheading">{t("spaces.joining.title")}</legend>
      {ways.map((way) => (
        <label key={way} className="board__check">
          <input
            type="radio"
            name={`${id}-joining`}
            checked={chosen === way}
            onChange={() => onChoose(way)}
          />
          {t(`spaces.joining.${way}`)}
        </label>
      ))}
    </fieldset>
  );
}
