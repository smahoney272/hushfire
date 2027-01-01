/** The roles players have claimed in chat, from the messages this device was sent (ADR 0089). */
import { channelKey, type ChatState } from "../chat/chat";
import type { Channel, SeatId } from "../generated/protocol";

/** One role a player said they are. */
export interface Claim {
  /** The message it was made in. */
  id: string;
  seat: SeatId;
  role: string;
  channel: Channel;
  whispered: boolean;
}

/**
 * Each player's claims, the oldest first. Saying the same thing in the same place again adds nothing, and one that's been taken
 * down is gone. A claim without a name on it is nobody's.
 */
export function claimsIn(chat: ChatState): Claim[] {
  const seen = new Set<string>();
  // Each channel's messages are in order, but one channel's can come after another's.
  const messages = [...chat.messages].sort((a, b) => a.at - b.at);
  return messages.flatMap(({ id, from, says, channel, with: others }) => {
    if (!("words" in says) || !says.words.claim || from?.seat === undefined) return [];
    const claim = {
      id,
      seat: from.seat,
      role: says.words.claim,
      channel,
      whispered: others !== undefined && channel.among === undefined,
    };
    const key = JSON.stringify([claim.seat, claim.role, channelKey(channel), claim.whispered]);
    if (seen.has(key)) return [];
    seen.add(key);
    return [claim];
  });
}
