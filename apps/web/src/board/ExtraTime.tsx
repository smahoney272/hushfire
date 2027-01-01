import type { SeatId } from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

/** How much longer someone can have, in percent. */
const amounts = [0, 50, 100, 200, 400, 900] as const;

/** A player who could have extra time. */
export interface Timed {
  seat: SeatId;
  name: string;
  /** What they have now, in percent, where that's known. */
  now?: number;
}

interface ExtraTimeProps {
  /** Whoever could have it. With one there's nobody to choose between. */
  players: Timed[];
  act: (action: Action) => void;
}

/** Gives a player longer to answer. The whole table's timers get longer, and nobody's told why. */
export function ExtraTime({ players, act }: ExtraTimeProps) {
  const { t } = useTranslation();
  const id = useId();
  const [seat, setSeat] = useState("");
  const only = players.length === 1 ? players[0] : undefined;
  const who = only ?? players.find((player) => String(player.seat) === seat);
  const [chosen, setChosen] = useState<string>();
  const [given, setGiven] = useState("");
  const amount = chosen ?? String(who?.now ?? 0);
  return (
    <form
      className="board__fix"
      onSubmit={(event) => {
        event.preventDefault();
        if (!who) return;
        act({ "extra-time": { seat: who.seat, percent: Number(amount) } });
        setGiven(t("board.extraTime.given", { name: who.name }));
      }}
    >
      {only ? null : (
        <div className="board__field">
          <label htmlFor={`${id}-who`}>{t("board.extraTime.who")}</label>
          <select id={`${id}-who`} value={seat} onChange={(event) => setSeat(event.target.value)}>
            <option value="">{t("room.narrators.choose")}</option>
            {players.map((player) => (
              <option key={player.seat} value={player.seat}>
                {player.name}
              </option>
            ))}
          </select>
        </div>
      )}
      <div className="board__field">
        <label htmlFor={`${id}-amount`}>
          {only ? t("board.extraTime.amountFor", { name: only.name }) : t("board.extraTime.amount")}
        </label>
        <select
          id={`${id}-amount`}
          aria-describedby={`${id}-help`}
          value={amount}
          onChange={(event) => setChosen(event.target.value)}
        >
          {amounts.map((percent) => (
            <option key={percent} value={percent}>
              {t(`board.extraTime.by.${percent}`)}
            </option>
          ))}
        </select>
        <p id={`${id}-help`} className="hf-small board__muted">
          {t("board.extraTime.help")}
        </p>
      </div>
      <Button type="submit" disabled={!who}>
        {t("board.extraTime.save")}
      </Button>
      <p role="status" className="hf-small">
        {given}
      </p>
    </form>
  );
}
