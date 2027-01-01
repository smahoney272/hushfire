import { introduce } from "../room/api";
import type {
  Introduction,
  JoinError,
  QuickPlay,
  Refusal,
  WaitingToPlay,
} from "../room/generated/protocol";

/** What the server said of waiting to play: how it's going, nothing if they aren't, or why they can't. */
export type Told = { waiting: WaitingToPlay | null } | { refused: JoinError };

async function ask(path: string, body: QuickPlay | null): Promise<Told> {
  try {
    const response = await fetch(path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    });
    if (response.status === 204) return { waiting: null };
    const answer: unknown = await response.json();
    return response.ok
      ? { waiting: answer as WaitingToPlay | null }
      : { refused: (answer as Partial<Refusal>).reason ?? "unavailable" };
  } catch {
    // No connection, or something other than the server answered.
    return { refused: "unavailable" };
  }
}

/** Starts waiting for enough people to play a game. */
export const waitToPlay = (wants: QuickPlay) => ask("/api/quick-play", wants);
/** How waiting is going, which also tells the server they're still there. */
export const lookIfReady = () => ask("/api/quick-play/look", null);
/** Stops waiting, or gives up a game that's ready. */
export const stopWaiting = () => ask("/api/quick-play/leave", null);
/** Goes to the room of the people they were put together with. */
export const goToMatch = (who: Introduction) => introduce("/api/quick-play/room", who);
