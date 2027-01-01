import { useEffect, useState } from "react";
import { askServer } from "../shared/ask";
import { instance } from ".";
import type { InstanceConfig } from "./schema";

/** The parts an operator can change in the console, without building the app again. */
export type InstanceNow = Pick<InstanceConfig, "rooms" | "safety" | "content">;

/** Where the games last offered are kept, if any of them don't come with the app. */
export const contentKey = "hushfire.content.v1";

/**
 * What's known without the server: what the app was built with, and the games last offered, so that those
 * from fetched packs are still there offline (docs/adr/0099-storing-packs.md).
 */
export function lastKnown(): InstanceNow {
  try {
    const kept = JSON.parse(localStorage.getItem(contentKey) ?? "null") as unknown;
    const { enabled_games, packs } = (kept ?? {}) as Partial<InstanceNow["content"]>;
    if (Array.isArray(enabled_games) && Array.isArray(packs))
      return { ...instance, content: { ...instance.content, enabled_games, packs } };
  } catch {
    // Damaged, or this browser keeps nothing.
  }
  return instance;
}

function remember({ enabled_games, packs }: InstanceNow["content"]) {
  try {
    if (packs?.length) localStorage.setItem(contentKey, JSON.stringify({ enabled_games, packs }));
    else localStorage.removeItem(contentKey);
  } catch {
    // They're asked for again next time.
  }
}

/** Asks the server what's in force. Nothing if it can't be reached. */
export async function askInstance(): Promise<InstanceNow | undefined> {
  const answer = await askServer<Partial<InstanceNow> | null, unknown>("/api/instance");
  // Something else on the network can answer in the server's place.
  const { rooms, safety, content } = (answer.ok ? answer.value : null) ?? {};
  if (!rooms || !safety || !content) return undefined;
  remember(content);
  return { rooms, safety, content };
}

/**
 * What's in force, which an operator may have changed since the app was built. It's what was last known
 * until the server answers, and offline. The server decides either way.
 */
export function useInstanceNow(): InstanceNow {
  const [now, setNow] = useState<InstanceNow>(lastKnown);
  useEffect(() => {
    let live = true;
    void askInstance().then((answer) => {
      if (live && answer) setNow(answer);
    });
    return () => {
      live = false;
    };
  }, []);
  return now;
}
