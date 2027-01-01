import type { Clock } from "../board/Countdown";
import type { RoomState } from "./connection";

/** The running timer that ends first, or a paused one if none is running, by this device's clock. */
export function clockOf({ game, table }: RoomState): Clock | undefined {
  const deadlines = game?.view.table.deadlines ?? [];
  if (!table) return undefined;
  const ends = table.room.deadlines.filter((end) =>
    deadlines.some((d) => d.id === end.id && !d.paused),
  );
  const soonest = ends.reduce<(typeof ends)[number] | undefined>(
    (first, end) => (first && first.endsAt <= end.endsAt ? first : end),
    undefined,
  );
  if (soonest) {
    const seconds = deadlines.find((d) => d.id === soonest.id)?.seconds;
    const endsAt = soonest.endsAt - table.room.now + table.receivedAt;
    return { id: soonest.id, left: seconds, endsAt };
  }
  const paused = deadlines.find((d) => d.paused);
  return paused && { id: paused.id, left: undefined, endsAt: null };
}
