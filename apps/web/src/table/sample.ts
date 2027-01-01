/**
 * A made-up table for the sample screen, which shows the table views without a game. Names are
 * invented; statuses use the platform's neutral words.
 */
import type { SeatState } from "@hushfire/ui";
import type { TableSeat } from "./model";

/** What the sample table shows. */
export interface SampleTable {
  day: number;
  part: "dawn" | "morning" | "afternoon" | "dusk";
  timer: string;
  votesNeeded: number;
  /** Seats in order, clockwise from the viewer's, without their status in words. */
  seats: Omit<TableSeat, "status">[];
  /** The viewer's seat. */
  you: number;
}

const seat = (
  id: number,
  name: string,
  state: SeatState,
  more: Partial<Omit<TableSeat, "status">> = {},
): Omit<TableSeat, "status"> => ({ seat: id, name, state, ...more });

/** The sample table from the Hearthlight mockups, with twelve seats. */
export const sampleTable: SampleTable = {
  day: 2,
  part: "afternoon",
  timer: "4:12",
  votesNeeded: 5,
  you: 0,
  seats: [
    seat(0, "Sam", "alive", { pronouns: "they/them" }),
    seat(1, "Kofi", "alive", { pronouns: "he/him", faction: { kind: "town", suspected: false } }),
    seat(2, "Ana", "voted", { pronouns: "she/her" }),
    seat(3, "Theo", "on-the-block", {
      pronouns: "he/him",
      faction: { kind: "shadow", suspected: true },
    }),
    seat(4, "Jules", "dead"),
    seat(5, "Mara", "voted", { pronouns: "she/her" }),
    seat(6, "Rowan", "alive", { pronouns: "they/them" }),
    seat(7, "Priya", "alive", { pronouns: "she/her" }),
    seat(8, "Imani", "alive"),
    seat(9, "Wren", "alive", { pronouns: "she/her" }),
    seat(10, "Bo", "dead"),
    seat(11, "Lior", "dead", { pronouns: "he/him" }),
  ],
};
