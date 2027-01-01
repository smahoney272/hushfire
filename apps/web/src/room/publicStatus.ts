import type { Pick, Seat, Table } from "@hushfire/engine";
import type { SeatState } from "@hushfire/ui";
import type { TFunction } from "i18next";
import type { TableWords } from "../board/words";
import { statesInWords } from "../game/states";

/** Everything public about a seat, in words, a piece at a time. */
export function publicStatus(
  t: TFunction,
  seat: Seat,
  state: SeatState,
  table: Table,
  { wording, seatName }: TableWords,
): string[] {
  const revealed = seat.revealed.flatMap(({ fact, value }) =>
    fact !== "alive" && typeof value === "object" && "name" in value
      ? [wording.name(fact, value.name)]
      : [],
  );
  const voted = (pick: Pick) =>
    typeof pick === "object"
      ? t("room.vote.for", { name: seatName(pick.seat) })
      : t(`room.vote.${pick}`);
  const pick = table.vote?.ballots.find((b) => b.seat === seat.seat)?.pick;
  const life = seat.alive ? "status.alive" : "status.dead";
  return [
    t(state === "on-the-block" ? "status.on-the-block" : life),
    ...revealed,
    ...statesInWords(seat, wording),
    ...seat.badges.map(wording.say),
    ...(pick === undefined ? [] : [voted(pick)]),
  ];
}
