/**
 * The room someone was in when they went to sign in, to keep their place there. It's kept for this
 * tab only, so it outlasts a trip to Discord's page and nothing longer.
 */
const returnKey = "hushfire.return.v1";

/** Notes the room to go back to. */
export function setReturnRoom(room: string, storage: Storage = sessionStorage): void {
  try {
    storage.setItem(returnKey, room);
  } catch {
    // No room on the device. They can go back by the room's link.
  }
}

/** The room to go back to, if they came from one. */
export function returnRoom(storage: Storage = sessionStorage): string | undefined {
  return storage.getItem(returnKey) ?? undefined;
}

/** Forgets it, once they're back. */
export function clearReturnRoom(storage: Storage = sessionStorage): void {
  storage.removeItem(returnKey);
}

const inviteKey = "hushfire.return-invite.v1";

/** Notes the invite to a space that someone was following when they went to sign in. */
export function setReturnInvite(invite: string, storage: Storage = sessionStorage): void {
  try {
    storage.setItem(inviteKey, invite);
  } catch {
    // No room on the device. They can follow the link again.
  }
}

/** The invite to go back to, if they came from one. */
export function returnInvite(storage: Storage = sessionStorage): string | undefined {
  return storage.getItem(inviteKey) ?? undefined;
}

/** Forgets it, once they're back. */
export function clearReturnInvite(storage: Storage = sessionStorage): void {
  storage.removeItem(inviteKey);
}
