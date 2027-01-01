/** What the server has told this device of the room's chat (ADR 0064). */
import type {
  Channel,
  Chat,
  ChatMessage,
  RoomMessage,
  SayRefused,
  SeatId,
} from "../generated/protocol";

/** The chat as this device has it: every message it's been sent, the oldest first in each channel. */
export interface ChatState extends Chat {
  /** Who was seen whispering to whom, the latest last. */
  whispering?: Whispering[];
}

/** One player seen whispering to another. */
export interface Whispering {
  /** Tells it from the rest. */
  id: number;
  from: SeatId;
  to: SeatId;
}

/** How many whispers are listed. */
const WHISPERS = 4;

/** The most letters a message can have, as the server has it. */
export const MOST_LETTERS = 500;

/** The most lines. */
export const MOST_LINES = 12;

/** What became of a message someone wrote. */
export type Saying = "sent" | SayRefused;

/** Tells one channel from another. */
export const channelKey = ({ id, line, among }: Channel) =>
  JSON.stringify([id ?? null, line ?? null, among ?? null]);

const same = (one: Channel, other: Channel) => channelKey(one) === channelKey(other);

/** Whether it's the room's own channel, for the lobby and once a game is over. */
export const isRoomsOwn = (channel: Channel) => same(channel, {});

/** Only what everyone in the room can read, for a screen other people can see. */
export function openToAll(chat: ChatState): ChatState {
  const channels = chat.channels.filter(
    ({ channel, read_by, overheard }) =>
      read_by === "everyone" &&
      !overheard &&
      channel.line === undefined &&
      channel.among === undefined,
  );
  const open = new Set(channels.map(({ channel }) => channelKey(channel)));
  const messages = chat.messages.filter(({ channel }) => open.has(channelKey(channel)));
  return { ...chat, channels, messages, pages: [] };
}

/** The messages in a channel, the oldest first. */
export const messagesIn = (chat: ChatState, channel: Channel) =>
  chat.messages.filter((message) => same(message.channel, channel));

/** The chat after a message from the server, or as it was if the message isn't about it. */
export function hearChat(chat: ChatState | undefined, heard: RoomMessage): ChatState | undefined {
  if ("chat" in heard) return heard.chat;
  if (!chat) return chat;
  if ("channels" in heard) {
    // What was seen goes with its game.
    const playing = heard.channels.channels.some(({ channel }) => channel.id !== undefined);
    const { pages = [] } = heard.channels;
    return {
      ...chat,
      ...heard.channels,
      pages,
      whispering: playing ? (chat.whispering ?? []) : [],
    };
  }
  if ("whispering" in heard) {
    const seen = chat.whispering ?? [];
    const id = (seen.at(-1)?.id ?? 0) + 1;
    return { ...chat, whispering: [...seen, { id, ...heard.whispering }].slice(-WHISPERS) };
  }
  if ("message" in heard) return { ...chat, messages: [...chat.messages, heard.message] };
  if ("edited" in heard) {
    const { edited } = heard;
    const now = (message: ChatMessage) => (message.id === edited.id ? edited : message);
    return { ...chat, messages: chat.messages.map(now) };
  }
  if ("reacted" in heard) {
    const { message: id, reactions } = heard.reacted;
    const now = (message: ChatMessage) => (message.id === id ? { ...message, reactions } : message);
    return { ...chat, messages: chat.messages.map(now) };
  }
  if ("unsaid" in heard) {
    const { message: id, by } = heard.unsaid;
    const gone = (message: ChatMessage): ChatMessage =>
      message.id === id ? { ...message, says: { removed: by }, reactions: [] } : message;
    return { ...chat, messages: chat.messages.map(gone) };
  }
  if ("earlier" in heard) {
    const { channel, messages, more } = heard.earlier;
    const known = new Set(chat.messages.map(({ id }) => id));
    const others = chat.more.filter((other) => !same(other, channel));
    return {
      ...chat,
      messages: [...messages.filter(({ id }) => !known.has(id)), ...chat.messages],
      more: more ? [...others, channel] : others,
    };
  }
  return chat;
}

/** A message's words, cut where its links are, in order. */
export function piecesOf(words: string, links: string[]): { text: string; link: boolean }[] {
  const pieces: { text: string; link: boolean }[] = [];
  let rest = words;
  while (rest !== "") {
    // The first to come, and the longest if one starts another.
    const found = links
      .map((link) => ({ link, at: rest.indexOf(link) }))
      .filter(({ at }) => at >= 0)
      .sort((a, b) => a.at - b.at || b.link.length - a.link.length)[0];
    if (!found) break;
    if (found.at > 0) pieces.push({ text: rest.slice(0, found.at), link: false });
    pieces.push({ text: found.link, link: true });
    rest = rest.slice(found.at + found.link.length);
  }
  return rest === "" ? pieces : [...pieces, { text: rest, link: false }];
}
