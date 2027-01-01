import { describe, expect, it } from "vitest";
import type { Channel, ChatMessage } from "../generated/protocol";
import { hearChat, messagesIn, piecesOf, type ChatState } from "./chat";

const square: Channel = { id: "square" };
const line: Channel = { id: "narrator", line: 2 };

const message = (id: string, channel: Channel): ChatMessage => ({
  id,
  channel,
  yours: false,
  at: 0,
  says: { words: { words: id, links: [] } },
});
const chat: ChatState = {
  channels: [square, line].map((channel) => ({
    channel,
    read_by: "members",
    write: true,
    unnamed: false,
  })),
  muted: [],
  silenced: false,
  rules: { filter: false },
  always_filtered: false,
  claims: [],
  messages: [message("c", square), message("d", line)],
  more: [square, line],
};
const ids = (state: ChatState | undefined, channel: Channel) =>
  messagesIn(state ?? chat, channel).map(({ id }) => id);

describe("what a device has of the chat", () => {
  it("adds each message to its own channel, in order", () => {
    const after = hearChat(chat, { message: message("e", square) });
    expect(ids(after, square)).toEqual(["c", "e"]);
    expect(ids(after, line)).toEqual(["d"]);
  });

  it("puts earlier messages before the rest, once each, until there are no more", () => {
    const messages = [message("a", square), message("b", square), message("c", square)];
    const after = hearChat(chat, { earlier: { channel: square, messages, more: false } });
    expect(ids(after, square)).toEqual(["a", "b", "c"]);
    expect(after?.more).toEqual([line]);
  });

  it("lists the latest whispers that were seen, until the game is over", () => {
    let after: ChatState | undefined = chat;
    for (const to of [1, 2, 3, 4, 5]) after = hearChat(after, { whispering: { from: 0, to } });
    expect(after?.whispering?.map(({ to }) => to)).toEqual([2, 3, 4, 5]);
    expect(new Set(after?.whispering?.map(({ id }) => id)).size).toBe(4);

    const { channels, muted, silenced, rules, always_filtered, claims } = chat;
    const now = { channels, muted, silenced, rules, always_filtered, claims };
    after = hearChat(after, { channels: now });
    expect(after?.whispering).toHaveLength(4);
    const over = channels.map((open) => ({ ...open, channel: {} }));
    expect(hearChat(after, { channels: { ...now, channels: over } })?.whispering).toEqual([]);
  });

  it("forgets the words of a message that's taken down", () => {
    const after = hearChat(chat, { unsaid: { message: "c", by: "narrator" } });
    expect(messagesIn(after ?? chat, square)[0]?.says).toEqual({ removed: "narrator" });
    expect(JSON.stringify(after)).not.toContain('"words":"c"');
  });

  it("takes in the reactions to a message, which go when it's taken down", () => {
    const reactions = [{ reaction: "agree" as const, count: 1, yours: false, names: ["Ben"] }];
    const after = hearChat(chat, { reacted: { message: "c", reactions } });
    expect(after?.messages[0]?.reactions).toEqual(reactions);
    expect(after?.messages[1]).toBe(chat.messages[1]);
    const gone = hearChat(after, { unsaid: { message: "c", by: "writer" } });
    expect(gone?.messages[0]?.reactions).toEqual([]);
  });

  it("puts a message's new words where the old ones were", () => {
    const edited = { ...message("c", square), edited: true };
    const after = hearChat(chat, { edited });
    expect(after?.messages).toEqual([edited, chat.messages[1]]);
  });

  it("starts again with everything it's sent when it comes back", () => {
    const fresh = { ...chat, messages: [] };
    expect(hearChat(chat, { chat: fresh })).toBe(fresh);
  });

  it("takes in the rules someone chooses, and keeps the messages", () => {
    const { channels, muted, silenced, claims } = chat;
    const rules = { slow: 30, filter: true };
    const after = hearChat(chat, { channels: { channels, muted, silenced, rules, claims } });
    expect(after?.rules).toEqual(rules);
    expect(after?.messages).toBe(chat.messages);
  });

  it("has nothing where there's no chat", () => {
    expect(hearChat(undefined, { message: message("e", square) })).toBeUndefined();
  });
});

describe("a message's links", () => {
  it.each([
    ["no links", [], ["no links"]],
    ["see https://a.example, now", ["https://a.example"], ["see ", "[https://a.example]", ", now"]],
    ["https://a.example", ["https://a.example"], ["[https://a.example]"]],
    [
      "https://a.example/b https://a.example",
      ["https://a.example/b", "https://a.example"],
      ["[https://a.example/b]", " ", "[https://a.example]"],
    ],
    ["https://b.example stays text", [], ["https://b.example stays text"]],
  ])("are cut out of %j", (words, links, pieces) => {
    const cut = piecesOf(words, links).map(({ text, link }) => (link ? `[${text}]` : text));
    expect(cut).toEqual(pieces);
  });
});
