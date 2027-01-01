import { createContext } from "react";
import type { SeatId } from "../generated/protocol";

/** Who this player can whisper to now, and how to start. */
export interface Whispering {
  seats: readonly SeatId[];
  start: (seat: SeatId) => void;
}

/** For the rest of the table, which has no whispers where there's no chat. */
export const WhisperTo = createContext<Whispering | undefined>(undefined);
