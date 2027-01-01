import type { SeatId } from "@hushfire/engine";
import { createContext, type ReactNode } from "react";

/** What someone chose to show beside their name. It says nothing about the game. */
export interface Seated {
  seat: SeatId;
  pronouns?: string;
  picture?: string;
  /** The id of their photo, if whoever is looking may see it. */
  photo?: string;
}

/** Who's in the seats, where they came in on their own devices. At a shared board nobody has said. */
export const SeatedPeople = createContext<readonly Seated[]>([]);

/** What to show in people's seats while their cameras are on. */
export type SeatFilms = ReadonlyMap<SeatId, ReactNode>;

/** No cameras at all. */
export const noFilms: SeatFilms = new Map();

/** The cameras this person can see now, by seat. */
export const FilmsInSeats = createContext(noFilms);
