import type { Table } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";

interface PausedProps {
  table: Table;
  /** Pauses the game or carries on, for whoever runs it. Without it, only says that it's paused. */
  onPause?: ((pause: boolean) => void) | undefined;
  /** Whether the rules run the game, so the players carry on by themselves. */
  rules?: boolean;
}

/** Whether the game is paused and why. The story reads out when it stops and starts. */
export function Paused({ table, onPause, rules = false }: PausedProps) {
  const { t } = useTranslation();
  if (table.status !== "playing") return null;
  const { paused } = table;
  if (paused === undefined) {
    return onPause ? (
      <div className="board__buttons">
        <Button onClick={() => onPause(true)}>{t("board.pause.go")}</Button>
      </div>
    ) : null;
  }
  const away = paused === "narrator-away";
  return (
    <div className="board__paused">
      <p>
        <strong>{t("board.pause.on")}</strong>{" "}
        {rules
          ? t(paused === "everyone-away" ? "board.pause.everyoneAway" : "board.pause.table")
          : onPause
            ? t(away ? "board.pause.wereAway" : "board.pause.fix")
            : t(away ? "board.pause.away" : "board.pause.wait")}
      </p>
      {onPause ? (
        <Button variant="primary" onClick={() => onPause(false)}>
          {t("board.pause.resume")}
        </Button>
      ) : null}
    </div>
  );
}
