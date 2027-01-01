import type { Table } from "@hushfire/engine";
import type { Wording } from "../game/wording";

/** How the vote stands. */
export function Leading({ table: { leading }, wording }: { table: Table; wording: Wording }) {
  if (!leading || leading.seats.length === 0) return null;
  const seats = { list: leading.seats.map((seat) => ({ seat })) };
  return (
    <p>{wording.say({ key: "leading", details: { votes: { number: leading.votes }, seats } })}</p>
  );
}
