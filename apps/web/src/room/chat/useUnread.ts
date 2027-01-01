import { useState } from "react";
import type { Channel } from "../generated/protocol";
import { isHidden, type Hiding } from "./hidden";
import { channelKey, messagesIn, type ChatState } from "./chat";

const lastIn = (chat: ChatState, channel: Channel) => messagesIn(chat, channel).at(-1)?.id ?? "";

/**
 * The channel open until they choose one: the game's first that everyone reads, or its first that isn't a
 * line to the Narrator or a private talk, or the room's own. It doesn't depend on where they can write, so
 * nobody's words land in another channel at nightfall.
 */
function firstOf({ channels }: ChatState) {
  const shared = channels.filter(
    ({ channel }) => channel.line === undefined && channel.among === undefined,
  );
  const ofGame = shared.filter(({ channel }) => channel.id !== undefined);
  return (
    ofGame.find(({ read_by }) => read_by === "everyone") ?? ofGame[0] ?? shared[0] ?? channels[0]
  );
}

/** Which channel is open, and how many messages from others have come in each of the rest since it was. */
export function useUnread(chat: ChatState | undefined, hidden: Hiding["hidden"]) {
  const [chosen, setChosen] = useState<string>();
  /** The last message they've had in front of them in each channel, once there's a chat. */
  const [seen, setSeen] = useState<ReadonlyMap<string, string>>();
  const open =
    chat?.channels.find(({ channel }) => channelKey(channel) === chosen) ?? (chat && firstOf(chat));

  if (chat && !seen) {
    // What was there when they came counts as read.
    setSeen(
      new Map(chat.channels.map(({ channel }) => [channelKey(channel), lastIn(chat, channel)])),
    );
  } else if (chat && open) {
    const [key, last] = [channelKey(open.channel), lastIn(chat, open.channel)];
    if (seen?.get(key) !== last) setSeen(new Map(seen).set(key, last));
  }

  const unread = (channel: Channel) => {
    if (!chat || !seen || (open && channelKey(channel) === channelKey(open.channel))) return 0;
    const messages = messagesIn(chat, channel);
    const last = seen.get(channelKey(channel));
    const after = messages.slice(messages.findIndex(({ id }) => id === last) + 1);
    return after.filter(
      (message) => !message.yours && "words" in message.says && !isHidden(hidden, message),
    ).length;
  };
  const choose = (channel: Channel) => setChosen(channelKey(channel));
  return { open, choose, unread };
}
