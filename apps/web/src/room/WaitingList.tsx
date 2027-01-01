import type { SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { LobbyPerson, PersonId } from "./generated/protocol";

interface WaitingListProps {
  /** Who's waiting for a seat, in the order they came. */
  waiting: LobbyPerson[];
  /** The seats at the table now, in table order, with their names. */
  seats: { seat: SeatId; name: string; gone: boolean }[];
  /** Seats someone, after a seat or first. */
  onSeat: (person: PersonId, after: SeatId | null) => void;
  /** Gives someone the seat of a player who's gone. */
  onReplace: (person: PersonId, seat: SeatId) => void;
}

/** For the Narrator: who joined during the game, each to be given a seat where they choose. */
export function WaitingList({ waiting, seats, onSeat, onReplace }: WaitingListProps) {
  const { t } = useTranslation();
  if (waiting.length === 0) return null;
  return (
    <section aria-labelledby="room-waiting" className="board__section room__keep">
      <h2 id="room-waiting" className="hf-heading">
        {t("room.waiting.title")}
      </h2>
      <ul className="room__waiting">
        {waiting.map((person) => (
          <Waiting
            key={person.id}
            person={person}
            seats={seats}
            onSeat={onSeat}
            onReplace={onReplace}
          />
        ))}
      </ul>
    </section>
  );
}

interface WaitingProps {
  person: LobbyPerson;
  seats: WaitingListProps["seats"];
  onSeat: WaitingListProps["onSeat"];
  onReplace: WaitingListProps["onReplace"];
}

/** One person waiting, with where they'll sit. They sit last unless the Narrator says otherwise. */
function Waiting({ person, seats, onSeat, onReplace }: WaitingProps) {
  const { t } = useTranslation();
  const last = seats.at(-1)?.seat;
  const lastPlace = last === undefined ? "first" : `after-${last}`;
  const [chosen, setChosen] = useState(lastPlace);
  const gone = seats.filter((seat) => seat.gone);
  // Where each choice puts them. A player who was gone may be back, or have left the game.
  const places = new Map([
    ["first", () => onSeat(person.id, null)],
    ...seats.map(({ seat }) => [`after-${seat}`, () => onSeat(person.id, seat)] as const),
    ...gone.map(({ seat }) => [`in-${seat}`, () => onReplace(person.id, seat)] as const),
  ]);
  const place = places.has(chosen) ? chosen : lastPlace;
  const id = `room-waiting-${person.id}`;
  return (
    <li className="board__fix">
      <div className="board__field">
        <label htmlFor={id}>{t("room.waiting.after", { name: person.name })}</label>
        <select id={id} value={place} onChange={(event) => setChosen(event.target.value)}>
          <option value="first">{t("room.waiting.first")}</option>
          {seats.map(({ seat, name }) => (
            <option key={seat} value={`after-${seat}`}>
              {t("room.waiting.afterSeat", { name })}
            </option>
          ))}
          {gone.length > 0 ? (
            <optgroup label={t("room.waiting.gone")}>
              {gone.map(({ seat, name }) => (
                <option key={seat} value={`in-${seat}`}>
                  {t("room.waiting.inSeat", { name })}
                </option>
              ))}
            </optgroup>
          ) : null}
        </select>
        {place.startsWith("in-") ? (
          <p className="hf-small">{t("room.waiting.takesOver", { name: person.name })}</p>
        ) : null}
      </div>
      <Button variant="primary" onClick={() => places.get(place)?.()}>
        {t("room.waiting.seat", { name: person.name })}
      </Button>
    </li>
  );
}
