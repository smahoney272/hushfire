import { useCallback, useEffect, useState } from "react";
import type { Phones } from "../storage";

/** A game being moved here by its link: the end of its room's link, and its backup code. */
export interface Arriving {
  room: string;
  code: string;
}

/**
 * The address that moves a game to whichever device opens it. The room and the backup code are in its fragment, which a
 * browser never sends to a server (ADR 0168).
 */
export const movingLink = ({ room, code }: Pick<Phones, "room" | "code">) =>
  `${window.location.origin}/in-person#move=${room}.${code}`;

/** Reads the end of such an address. */
export function arrivingIn(hash: string): Arriving | undefined {
  const [, room, code] = /^#move=([0-9a-f]{32})\.([0-9A-Za-z-]+)$/.exec(hash) ?? [];
  return room !== undefined && code !== undefined ? { room, code } : undefined;
}

/** The game that this page's address moves here, and a way to say that it has come, which takes it out of the address. */
export function useArriving(): [Arriving | undefined, () => void] {
  const [arriving, setArriving] = useState(() => arrivingIn(window.location.hash));
  useEffect(() => {
    const look = () => setArriving(arrivingIn(window.location.hash));
    window.addEventListener("hashchange", look);
    return () => window.removeEventListener("hashchange", look);
  }, []);
  const arrived = useCallback(() => {
    if (arrivingIn(window.location.hash))
      window.history.replaceState(window.history.state, "", window.location.pathname);
    setArriving(undefined);
  }, []);
  return [arriving, arrived];
}
