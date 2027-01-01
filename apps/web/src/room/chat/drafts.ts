/** What someone has written in a room's chat and not sent. It's kept in the tab, so an update doesn't lose it. */
import { useCallback, useState } from "react";

export const draftsKey = "hushfire.chat.drafts.v1";

/** By channel. */
type Drafts = Partial<Record<string, string>>;

function kept(about: string): Drafts {
  try {
    const found: unknown = JSON.parse(sessionStorage.getItem(draftsKey) ?? "null");
    if (typeof found !== "object" || found === null) return {};
    const { about: theirs, drafts } = found as { about?: unknown; drafts?: unknown };
    if (theirs !== about || typeof drafts !== "object" || drafts === null) return {};
    return Object.fromEntries(
      Object.entries(drafts).filter(([, words]) => typeof words === "string"),
    );
  } catch {
    return {};
  }
}

/** Forgets them, as when someone has left the room. */
export const forgetDrafts = () => sessionStorage.removeItem(draftsKey);

/** The drafts for one game in one room, which `about` names, and a way to change one. */
export function useDrafts(about: string): [Drafts, (channel: string, words: string) => void] {
  const [drafts, setDrafts] = useState(() => kept(about));
  const change = useCallback(
    (channel: string, words: string) =>
      setDrafts((all) => {
        const now = { ...all, [channel]: words };
        const some = Object.entries(now).filter(([, words]) => words);
        if (some.length === 0) forgetDrafts();
        else
          sessionStorage.setItem(
            draftsKey,
            JSON.stringify({ about, drafts: Object.fromEntries(some) }),
          );
        return now;
      }),
    [about],
  );
  return [drafts, change];
}
