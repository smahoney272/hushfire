import { useMemo, type ReactNode } from "react";
import { NarratorsByName, YouNarrate } from "../board/twoNarrators";
import type { LobbyPerson, PersonId, WhichNarrator } from "./generated/protocol";

/** Both, in the order the server names who plays them. */
export const WHICH: readonly WhichNarrator[] = ["narrator-1", "narrator-2"];

interface TwoNarratorsProps {
  narrators: { you: PersonId; people: LobbyPerson[]; two?: PersonId[] } | undefined;
  children: ReactNode;
}

/** Puts the names of the two people who are the two Narrators into the game's words (ADR 0184). */
export function TwoNarrators({ narrators, children }: TwoNarratorsProps) {
  const [first, second] = (narrators?.two ?? []).map(
    (person) => narrators?.people.find(({ id }) => id === person)?.name,
  );
  const names = useMemo(
    () => ({
      ...(first !== undefined && { "narrator-1": first }),
      ...(second !== undefined && { "narrator-2": second }),
    }),
    [first, second],
  );
  const you = narrators && WHICH[narrators.two?.indexOf(narrators.you) ?? -1];
  return (
    <NarratorsByName.Provider value={names}>
      <YouNarrate.Provider value={you}>{children}</YouNarrate.Provider>
    </NarratorsByName.Provider>
  );
}
