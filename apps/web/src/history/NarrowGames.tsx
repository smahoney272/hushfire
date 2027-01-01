import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { YourGame } from "../spaces/generated/protocol";
import { periods, type Period } from "./stats";
import type { GameNames } from "./useGameNames";

interface NarrowGamesProps {
  games: readonly YourGame[];
  names: GameNames;
  game: string;
  period: Period;
  onGame: (game: string) => void;
  onPeriod: (period: Period) => void;
}

/** Which games to look at: one kind or all, and since when. */
export function NarrowGames({ games, names, game, period, onGame, onPeriod }: NarrowGamesProps) {
  const { t } = useTranslation();
  const id = useId();
  const kinds = [...new Set(games.map((each) => each.game))];
  return (
    <fieldset className="room__run-by history__narrow">
      <legend className="hf-label">{t("history.look")}</legend>
      {kinds.length > 1 ? (
        <div className="board__field">
          <label htmlFor={`${id}-game`}>{t("history.game")}</label>
          <select id={`${id}-game`} value={game} onChange={(event) => onGame(event.target.value)}>
            <option value="">{t("history.allGames")}</option>
            {kinds.map((kind) => (
              <option key={kind} value={kind}>
                {names.title(kind)}
              </option>
            ))}
          </select>
        </div>
      ) : null}
      <div className="board__field">
        <label htmlFor={`${id}-when`}>{t("history.when")}</label>
        <select
          id={`${id}-when`}
          value={period}
          onChange={(event) => {
            const chosen = periods.find((each) => each === event.target.value);
            if (chosen) onPeriod(chosen);
          }}
        >
          {periods.map((each) => (
            <option key={each} value={each}>
              {t(`history.period.${each}`)}
            </option>
          ))}
        </select>
      </div>
    </fieldset>
  );
}
