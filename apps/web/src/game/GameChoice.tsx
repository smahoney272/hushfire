import { useId } from "react";
import { useTranslation } from "react-i18next";
import { GameNote } from "./GameNote";
import { gameTitle } from "./wording";

interface GameChoiceProps {
  /** The games on offer, by id. */
  games: readonly string[];
  game: string;
  onChange: (game: string) => void;
}

/**
 * Which game to play, when the instance offers more than one, and what to know about it first. With one,
 * there's nothing to ask.
 */
export function GameChoice({ games, game, onChange }: GameChoiceProps) {
  const { t, i18n } = useTranslation();
  const id = useId();
  if (games.length < 2) return <GameNote game={game} />;
  return (
    <div className="board__field">
      <label htmlFor={id}>{t("game.choice.legend")}</label>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("game.choice.help")}
      </p>
      <select
        id={id}
        value={game}
        aria-describedby={`${id}-help`}
        onChange={(event) => onChange(event.target.value)}
      >
        {games.map((value) => (
          <option key={value} value={value}>
            {gameTitle(value, i18n.language)}
          </option>
        ))}
      </select>
      <GameNote game={game} />
    </div>
  );
}
