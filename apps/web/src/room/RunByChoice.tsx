import type { NarratorUse } from "@hushfire/engine/games";
import { useId } from "react";
import { useTranslation } from "react-i18next";

interface RunByChoiceProps {
  /** Whether the game takes a Narrator. */
  narrator: NarratorUse;
  /** Whether the rules run the game. */
  rules: boolean;
  onChange: (rules: boolean) => void;
}

/** Who runs a new room's games: whoever opens it, or the rules. Only a game that can be played either way asks. */
export function RunByChoice({ narrator, rules, onChange }: RunByChoiceProps) {
  const { t } = useTranslation();
  const id = useId();
  if (narrator !== "optional") {
    return <p>{t(narrator === "never" ? "room.runBy.rulesHelp" : "room.runBy.narratorHelp")}</p>;
  }
  return (
    <fieldset className="room__run-by">
      <legend className="hf-label">{t("room.runBy.title")}</legend>
      <div className="room__run-by-options">
        {([false, true] as const).map((value) => {
          const way = value ? "rules" : "narrator";
          return (
            <div key={way} className="room__run-by-card">
              <label className="board__check">
                <input
                  type="radio"
                  name={`${id}-run-by`}
                  checked={rules === value}
                  aria-describedby={`${id}-${way}`}
                  onChange={() => onChange(value)}
                />
                {t(`room.runBy.${way}`)}
              </label>
              <p id={`${id}-${way}`} className="hf-small board__muted">
                {t(`room.runBy.${way}Help`)}
              </p>
            </div>
          );
        })}
      </div>
    </fieldset>
  );
}
