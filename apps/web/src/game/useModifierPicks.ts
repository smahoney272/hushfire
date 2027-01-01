import { useState } from "react";

/**
 * The modifiers picked for a game before it starts. Each game keeps its own while someone looks at others, and
 * another's can be set.
 */
export function useModifierPicks(game: string): [string[], (next: string[], of?: string) => void] {
  const [picks, setPicks] = useState<Partial<Record<string, string[]>>>({});
  return [picks[game] ?? [], (next, of = game) => setPicks({ ...picks, [of]: next })];
}
