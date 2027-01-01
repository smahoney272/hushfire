import { Seat, type SeatProps } from "@hushfire/ui";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { TableSeat } from "./model";

interface PinnedProps {
  /** Who's pinned, in the order they sit. */
  seats: readonly TableSeat[];
  seatProps: (seat: TableSeat) => SeatProps;
}

/** The players this viewer keeps at the top, whichever view is open. Nobody else is told. */
export function Pinned({ seats, seatProps }: PinnedProps) {
  const { t } = useTranslation();
  const id = useId();
  if (seats.length === 0) return null;
  return (
    <div className="table__pinned">
      <p id={id} className="hf-label">
        {t("table.pin.title")}
      </p>
      <ul className="table__strip" aria-labelledby={id}>
        {seats.map((seat) => (
          <li key={seat.seat} className="table__row hf-paper">
            <Seat layout="row" {...seatProps(seat)} />
          </li>
        ))}
      </ul>
    </div>
  );
}
