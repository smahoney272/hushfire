import { useInstanceNow, type InstanceNow } from "../instance/useInstanceNow";
import { usePacks } from "./library";

/** What's in force on this instance, with the games of its packs in use as soon as they've arrived. */
export function useGamesNow(): InstanceNow {
  const now = useInstanceNow();
  usePacks(now.content.packs ?? []);
  return now;
}
