import { useSyncExternalStore } from "react";

const NARROW = "(max-width: 699px)";

function follow(changed: () => void) {
  const query = window.matchMedia(NARROW);
  query.addEventListener("change", changed);
  return () => query.removeEventListener("change", changed);
}

/** Whether this is a phone's width, where things that sit side by side elsewhere take turns. */
export function useNarrow(): boolean {
  return useSyncExternalStore(follow, () => window.matchMedia(NARROW).matches);
}
