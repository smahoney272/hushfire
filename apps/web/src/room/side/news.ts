import type { SeatId, SideRooms } from "../generated/protocol";

/** Something to tell someone about side rooms, which their screen also shows. */
export type SideNews =
  | { what: "asked"; room: number; who: SeatId[] }
  | { what: "knocks" | "came" | "went"; who: SeatId[] }
  | { what: "inside"; who: SeatId[] }
  | { what: "waiting" | "turnedAway"; room: number }
  | { what: "back" | "closing" | "ending" };

const roomOf = (side: SideRooms | undefined) => side?.rooms.find(({ you }) => you === "inside");

const without = (some: SeatId[], others: SeatId[]) => some.filter((seat) => !others.includes(seat));

/** What's happened between two tellings of the side rooms that concerns whoever they were told to. */
export function newsOf(before: SideRooms | undefined, now: SideRooms | undefined): SideNews[] {
  const news: SideNews[] = [];
  if (now?.closing && !before?.closing) news.push({ what: "closing" });
  const [was, is] = [roomOf(before), roomOf(now)];
  if (is && was?.number !== is.number) {
    news.push({ what: "inside", who: is.seats });
  } else if (was && !is) {
    news.push({ what: "back" });
  } else if (was && is) {
    const [came, went] = [without(is.seats, was.seats), without(was.seats, is.seats)];
    if (came.length > 0) news.push({ what: "came", who: came });
    if (went.length > 0) news.push({ what: "went", who: went });
  }
  if (is?.ending && !(was?.number === is.number && was.ending)) news.push({ what: "ending" });
  const knocking = (room: typeof is) => (room?.knocks ?? []).map(({ seat }) => seat);
  const knocks = without(knocking(is), was?.number === is?.number ? knocking(was) : []);
  if (knocks.length > 0) news.push({ what: "knocks", who: knocks });
  for (const { number, seats, you } of now?.rooms ?? []) {
    if (you === before?.rooms.find((room) => room.number === number)?.you) continue;
    if (you === "asked") news.push({ what: "asked", room: number, who: seats });
    if (you === "waiting") news.push({ what: "waiting", room: number });
    if (you === "turned-away") news.push({ what: "turnedAway", room: number });
  }
  return news;
}
