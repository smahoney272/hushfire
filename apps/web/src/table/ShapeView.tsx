import type { TableShape } from "@hushfire/engine/games";
import { Seat, type SeatProps } from "@hushfire/ui";
import type { CSSProperties, ReactNode } from "react";
import type { TableSeat } from "./model";

interface ShapeViewProps {
  shape: Exclude<TableShape, "circle">;
  seats: readonly TableSeat[];
  label: string;
  /** What a circle has in its middle, such as the phase. */
  centre: ReactNode;
  seatProps: (seat: TableSeat) => SeatProps;
}

/** Where a seat goes with two sides: down one and back up the other, so neighbours stay neighbours. */
function acrossTheTable(i: number, seats: number): CSSProperties {
  const down = Math.ceil(seats / 2);
  return i < down ? { gridColumn: 1, gridRow: i + 1 } : { gridColumn: 2, gridRow: seats - i };
}

/** The seats in a row, as cards or on two sides, in the same order as every other view. */
export function ShapeView({ shape, seats, label, centre, seatProps }: ShapeViewProps) {
  return (
    <div className="shape">
      {centre ? (
        <div className="shape__centre" aria-hidden="true">
          {centre}
        </div>
      ) : null}
      <ol className="shape__seats" data-shape={shape} aria-label={label}>
        {seats.map((seat, i) => (
          <li
            key={seat.seat}
            className={shape === "cards" ? "shape__seat hf-paper" : "shape__seat"}
            style={shape === "sides" ? acrossTheTable(i, seats.length) : undefined}
          >
            <Seat layout={shape === "sides" ? "row" : "circle"} {...seatProps(seat)} />
          </li>
        ))}
      </ol>
    </div>
  );
}
