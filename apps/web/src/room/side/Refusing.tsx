import { useId } from "react";
import type { SeatId, SideAsk } from "../generated/protocol";

interface RefusingProps {
  /** What it's called, and what it does. */
  title: string;
  help: string;
  others: SeatId[];
  /** Who they've turned down for the rest of the game. */
  refusing: SeatId[];
  seatName: (seat: SeatId) => string;
  offline: boolean;
  go: (ask: SideAsk) => void;
}

/** Turning someone down for the rest of the game, which they aren't told. */
export function Refusing(props: RefusingProps) {
  const { title, help, others, refusing, seatName, offline, go } = props;
  const id = useId();
  return (
    <details className="board__more">
      <summary>{title}</summary>
      <p id={id} className="hf-small">
        {help}
      </p>
      <fieldset className="side__choices" aria-label={title} aria-describedby={id}>
        {others.map((seat) => (
          <label key={seat}>
            <input
              type="checkbox"
              checked={refusing.includes(seat)}
              disabled={offline}
              onChange={({ target }) => go({ refuse: { seat, on: target.checked } })}
            />
            {seatName(seat)}
          </label>
        ))}
      </fieldset>
    </details>
  );
}
