import { Button } from "@hushfire/ui";
import { useRef, useState } from "react";
import type { SeatId } from "../generated/protocol";

interface TalkPrivatelyProps {
  title: string;
  send: string;
  /** Who can be chosen. */
  choices: SeatId[];
  seatName: (seat: SeatId) => string;
  offline: boolean;
  /** The fewest that can be chosen. */
  least?: number;
  onSend: (seats: SeatId[]) => void;
}

/** Choosing who to ask into a side room, or to talk to in private. */
export function TalkPrivately(props: TalkPrivatelyProps) {
  const { title, send, choices, seatName, offline, least = 1, onSend } = props;
  const [chosen, setChosen] = useState<SeatId[]>([]);
  const box = useRef<HTMLDetailsElement>(null);
  // Someone chosen may have died since.
  const still = chosen.filter((seat) => choices.includes(seat));
  return (
    <details ref={box} className="board__more">
      <summary>{title}</summary>
      <form
        className="board__fix"
        onSubmit={(event) => {
          event.preventDefault();
          if (still.length < least) return;
          onSend(still);
          setChosen([]);
          if (box.current) box.current.open = false;
        }}
      >
        <fieldset className="side__choices" aria-label={title}>
          {choices.map((seat) => (
            <label key={seat}>
              <input
                type="checkbox"
                checked={still.includes(seat)}
                onChange={({ target }) =>
                  setChosen(target.checked ? [...still, seat] : still.filter((s) => s !== seat))
                }
              />
              {seatName(seat)}
            </label>
          ))}
        </fieldset>
        <Button type="submit" variant="primary" disabled={offline || still.length < least}>
          {send}
        </Button>
      </form>
    </details>
  );
}
