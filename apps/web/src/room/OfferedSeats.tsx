import type { SeatId } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId } from "react";
import { useTranslation } from "react-i18next";

interface OfferedSeatsProps {
  seats: SeatId[];
  names: string[];
  onTake: (seat: SeatId) => void;
}

/** The seats of players who have gone, for someone who's waiting to take one (ADR 0179). */
export function OfferedSeats({ seats, names, onTake }: OfferedSeatsProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <>
      <p role="status">
        {seats.length > 0 ? t("room.offered.title", { count: seats.length }) : null}
      </p>
      {seats.length > 0 ? (
        <div className="board__fix">
          <p id={id} className="hf-small board__muted">
            {t("room.offered.help")}
          </p>
          <div className="board__buttons">
            {seats.map((seat) => (
              <Button key={seat} aria-describedby={id} onClick={() => onTake(seat)}>
                {t("room.offered.take", {
                  name: names[seat] ?? t("table.seatNumber", { n: seat + 1 }),
                })}
              </Button>
            ))}
          </div>
        </div>
      ) : null}
    </>
  );
}
