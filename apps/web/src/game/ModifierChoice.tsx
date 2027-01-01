import type { GameModifier } from "@hushfire/engine/games";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { clashes } from "./modifiers";
import { createWording } from "./wording";
import "./modifiers.css";

interface ModifierChoiceProps {
  game: string;
  /** The modifiers the game can have. */
  modifiers: readonly GameModifier[];
  chosen: readonly string[];
  onChange: (chosen: string[]) => void;
}

/** Rule changes for the whole game, when it has any to offer. */
export function ModifierChoice({ game, modifiers, chosen, onChange }: ModifierChoiceProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  if (modifiers.length === 0) return null;
  const wording = createWording(() => "", game, i18n.language);
  return (
    <fieldset className="modifiers">
      <legend className="hf-subheading">{t("game.modifiers.legend")}</legend>
      <p className="hf-small board__muted">{t("game.modifiers.help")}</p>
      {modifiers.map((modifier) => {
        const on = chosen.includes(modifier.id);
        const against = on ? [] : clashes(modifier, chosen);
        const help = `${id}-${modifier.id}`;
        return (
          <div key={modifier.id}>
            <label className="board__check">
              <input
                type="checkbox"
                checked={on}
                // Still reachable by keyboard, so its reason can be read.
                aria-disabled={against.length > 0}
                aria-describedby={help}
                onChange={() => {
                  if (against.length > 0) return;
                  onChange(on ? chosen.filter((c) => c !== modifier.id) : [...chosen, modifier.id]);
                }}
              />
              {wording.name("modifier", modifier.id)}
            </label>
            <p id={help} className="hf-small board__muted">
              {wording.help("modifier", modifier.id)}
              {against.length > 0
                ? ` ${t("game.modifiers.clash", {
                    names: wording.list(against.map((c) => wording.name("modifier", c))),
                  })}`
                : null}
            </p>
          </div>
        );
      })}
    </fieldset>
  );
}
