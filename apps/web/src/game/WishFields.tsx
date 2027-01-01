import type { Wish } from "@hushfire/engine/board";
import { factsOf } from "./library";
import { useTranslation } from "react-i18next";
import { createWording } from "./wording";
import "./wishes.css";

interface WishFieldsProps {
  game: string;
  /** Who they're for, or what they are. */
  legend: string;
  wish: Wish;
  onChange: (wish: Wish) => void;
}

/** What someone would rather be dealt (ADR 0082): something simple, or not a team. */
export function WishFields({ game, legend, wish, onChange }: WishFieldsProps) {
  const { t, i18n } = useTranslation();
  const played = factsOf(game);
  if (!played) return null;
  const wording = createWording(() => "", game, i18n.language);
  const { simple = false, avoids = [] } = wish;
  return (
    <fieldset className="wishes">
      <legend className="wishes__name">{legend}</legend>
      <div className="wishes__row">
        {played.complex ? (
          <label className="board__check">
            <input
              type="checkbox"
              checked={simple}
              onChange={() => onChange({ simple: !simple, avoids })}
            />
            {t("game.wishes.simple")}
          </label>
        ) : null}
        {played.teams.map((team) => {
          const on = avoids.includes(team);
          const others = avoids.filter((other) => other !== team);
          return (
            <label key={team} className="board__check">
              <input
                type="checkbox"
                checked={on}
                onChange={() => onChange({ simple, avoids: on ? others : [...avoids, team] })}
              />
              {t("game.wishes.avoid", { team: wording.name("team", team) })}
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}
