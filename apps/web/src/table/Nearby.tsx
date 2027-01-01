import type { SeatId } from "@hushfire/engine";
import { Seat, type SeatProps } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { nearby, type TableModel, type TableSeat } from "./model";

interface NearbyProps {
  model: TableModel;
  seatProps: (seat: TableSeat) => SeatProps;
}

/** Only the players around one seat: the viewer's own at first, or anyone they choose. */
export function Nearby({ model, seatProps }: NearbyProps) {
  const { t } = useTranslation();
  const id = useId();
  const [chosen, setChosen] = useState<SeatId>();
  const known = model.seats.some((s) => s.seat === chosen);
  const around = known ? chosen : (model.you ?? model.seats[0]?.seat);
  if (around === undefined) return null;
  return (
    <div className="table__near">
      <div className="board__field">
        <label htmlFor={id}>{t("table.near.whom")}</label>
        <select id={id} value={around} onChange={(e) => setChosen(Number(e.target.value))}>
          {model.seats.map(({ seat, name }) => (
            <option key={seat} value={seat}>
              {seat === model.you ? t("table.near.you", { name }) : name}
            </option>
          ))}
        </select>
      </div>
      <ol className="table__list" aria-label={t("table.near.label")}>
        {nearby(model.seats, around).map(({ beside, seat }) => (
          <li
            key={seat.seat}
            className="table__row hf-paper"
            data-here={beside === "here" || undefined}
          >
            <span className="hf-small table__beside">{t(`table.near.${beside}`)}</span>
            <Seat layout="row" {...seatProps(seat)} />
          </li>
        ))}
      </ol>
    </div>
  );
}
