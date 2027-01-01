import type { SeatId, Table } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useTranslation } from "react-i18next";
import { useList } from "../shared/formats";

/** Who has asked to pause, or to carry on if the game is paused. */
export interface Asks {
  seats: SeatId[];
  /** How many have to ask. */
  needed: number;
  /** How many more times this person can ask to pause in this game. */
  left: number;
}

interface AskPauseProps {
  table: Table;
  asks: Asks;
  /** This person's seat. */
  you: SeatId;
  names: string[];
  /** Whether they host, so they can pause without asking and only see who has asked. */
  hosting: boolean;
  /** Asks for the game to be paused or to carry on, or takes that back. */
  onAsk: (paused: boolean, asks: boolean) => void;
}

/** A player's way to pause a game the rules run: it happens once most of the players have asked. */
export function AskPause({ table, asks, you, names, hosting, onAsk }: AskPauseProps) {
  const { t } = useTranslation();
  const list = useList();
  if (table.status !== "playing") return null;
  const { seats, needed, left } = asks;
  const wanted = table.paused === undefined;
  const asked = seats.includes(you);
  const spent = wanted && !asked && left === 0;
  const who = seats.map((seat) => names[seat] ?? t("table.seatNumber", { n: seat + 1 }));
  return (
    <div className="board__fix">
      <p role="status" className="hf-small">
        {seats.length > 0
          ? t(wanted ? "room.askPause.pausing" : "room.askPause.resuming", {
              count: seats.length,
              needed,
              names: list(who, "beside"),
            })
          : null}
      </p>
      {hosting ? null : spent ? (
        <p className="hf-small board__muted">{t("room.askPause.spent")}</p>
      ) : (
        <Button onClick={() => onAsk(wanted, !asked)}>
          {asked
            ? t("room.askPause.takeBack")
            : t(wanted ? "room.askPause.pause" : "room.askPause.resume")}
        </Button>
      )}
      {!hosting && wanted && !asked && !spent ? (
        <p className="hf-small board__muted">{t("room.askPause.help", { count: left, needed })}</p>
      ) : null}
    </div>
  );
}
