import type {
  Admission,
  Introduction,
  JoinError,
  Joining as Join,
  Opening,
  Refusal,
} from "./generated/protocol";

/** What became of opening or joining a room. */
export type Joining = { joined: Admission } | { refused: JoinError };

/** Sends who someone is to an address that lets them into a room. */
export async function introduce(
  path: string,
  who: Join | Opening | Introduction,
): Promise<Joining> {
  try {
    const response = await fetch(path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(who),
    });
    const body: unknown = await response.json();
    return response.ok
      ? { joined: body as Admission }
      : { refused: (body as Partial<Refusal>).reason ?? "unavailable" };
  } catch {
    // No connection, or something other than the server answered.
    return { refused: "unavailable" };
  }
}

/** Opens a room, as its Narrator or its host. */
export const openRoom = (opening: Opening) => introduce("/api/rooms", opening);

/** Joins a room's lobby. */
export const joinRoom = (room: string, joining: Join) =>
  introduce(`/api/rooms/${encodeURIComponent(room)}/people`, joining);

/** Watches a room, from the end of its watch link. */
export const watchRoom = (link: string, joining: Join) =>
  introduce(`/api/watch/${encodeURIComponent(link)}/people`, joining);
