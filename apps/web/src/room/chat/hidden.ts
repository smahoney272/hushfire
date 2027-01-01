/** Whose words someone would rather not see in a room. It's kept in the tab, and nobody is told. */
import { useCallback, useState } from "react";
import type { ChatMessage, Reported } from "../generated/protocol";

export const hiddenKey = "hushfire.chat.hidden.v1";

/**
 * Everyone they've hidden, and a way to hide someone or see them again. Someone blocked from their seat in a
 * game is known by the seat, so whoever takes it over is hidden too until they're shown again.
 */
export interface Hiding {
  hidden: ReadonlySet<string>;
  hide: (whom: Reported[], on: boolean) => void;
}

const keyOf = (whom: Reported) =>
  "person" in whom ? `person-${whom.person}` : `seat-${whom.seat}`;

/** Everything a message says of who wrote it. The chat may not name them, and then it can't be hidden, or it would tell who it is. */
export const writerOf = ({ from }: ChatMessage): Reported[] => {
  if (!from) return [];
  const { person, seat } = from;
  return [{ person }, ...(typeof seat === "number" ? [{ seat }] : [])];
};

/** Whether a message's words are hidden. */
export const isHidden = (hidden: Hiding["hidden"], message: ChatMessage) =>
  !message.yours && writerOf(message).some((one) => hidden.has(keyOf(one)));

function kept(room: string): ReadonlySet<string> {
  try {
    const found: unknown = JSON.parse(sessionStorage.getItem(hiddenKey) ?? "null");
    if (typeof found !== "object" || found === null) return new Set();
    const { room: theirs, people } = found as { room?: unknown; people?: unknown };
    if (theirs !== room || !Array.isArray(people)) return new Set();
    return new Set(people.filter((one): one is string => typeof one === "string"));
  } catch {
    return new Set();
  }
}

/** Whom they've hidden in one room. */
export function useHiding(room: string): Hiding {
  const [hidden, setHidden] = useState(() => kept(room));
  const hide = useCallback(
    (whom: Reported[], on: boolean) =>
      setHidden((all) => {
        const now = new Set(all);
        for (const key of whom.map(keyOf)) {
          if (on) now.add(key);
          else now.delete(key);
        }
        sessionStorage.setItem(hiddenKey, JSON.stringify({ room, people: [...now] }));
        return now;
      }),
    [room],
  );
  return { hidden, hide };
}
