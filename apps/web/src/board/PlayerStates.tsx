import type { Seat } from "@hushfire/engine";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { statesFor, statesOf } from "../game/states";
import type { BoardTools } from "./NarratorBoard";

interface PlayerStatesProps {
  seat: Seat;
  tools: BoardTools;
}

/** What a player can't do for now, which the Narrator can change. Everyone is told. */
export function PlayerStates({ seat, tools }: PlayerStatesProps) {
  const { t } = useTranslation();
  const id = useId();
  const { act, game, seatName, wording } = tools;
  const now = statesOf(seat);
  return (
    <fieldset className="board__fix">
      <legend>{t("board.states.title", { name: seatName(seat.seat) })}</legend>
      <p className="hf-small board__muted">{t("board.states.everyone")}</p>
      {statesFor(game).map((state) => {
        const on = now.includes(state);
        return (
          <div key={state}>
            <label className="board__check">
              <input
                type="checkbox"
                checked={on}
                aria-describedby={`${id}-${state}`}
                onChange={() => act({ "set-state": { seat: seat.seat, state, on: !on } })}
              />
              {wording.name("state", state)}
            </label>
            <p id={`${id}-${state}`} className="hf-small board__muted">
              {wording.help("state", state)}
            </p>
          </div>
        );
      })}
    </fieldset>
  );
}
