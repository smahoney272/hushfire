import { axeViolations } from "@hushfire/ui/testing";
import { AnnouncerProvider } from "@hushfire/ui";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { I18nextProvider } from "react-i18next";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createI18n } from "../../i18n";
import type {
  Channel,
  ChatMessage,
  OpenChannel,
  SayRefused,
  SideRooms,
} from "../generated/protocol";
import { hearChat, type ChatState, type Saying } from "./chat";
import type { ChatAsks } from "./ChatPanel";
import { useHiding } from "./hidden";
import { WhisperTo } from "./whispering";
import { Streaming } from "../../shared/Cover";
import { WithChat } from "./WithChat";

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
});

const square: Channel = { id: "square" };
const pack: Channel = { id: "werewolves" };
const line: Channel = { id: "narrator", line: 1 };
const open = (channel: Channel, change: Partial<OpenChannel> = {}): OpenChannel => ({
  channel,
  read_by: channel === square ? "everyone" : "members",
  write: true,
  unnamed: false,
  ...change,
});
let next = 0;
const said = (words: string, change: Partial<ChatMessage> = {}): ChatMessage => ({
  id: `m${++next}`,
  channel: square,
  from: { person: 2, name: "Ben", seat: 1 },
  yours: false,
  at: 0,
  says: { words: { words, links: [] } },
  ...change,
});
const chatOf = (change: Partial<ChatState> = {}): ChatState => ({
  channels: [open(square), open(pack), open(line)],
  muted: [],
  silenced: false,
  rules: { filter: false },
  always_filtered: false,
  claims: [],
  messages: [],
  more: [],
  ...change,
});

/** The chat round a game, and a way for the server to change it. */
function room(
  first: ChatState,
  narrator = false,
  leads = narrator,
  side?: SideRooms,
  watches = false,
  streaming = false,
) {
  const asks = {
    say: vi.fn<ChatAsks["say"]>(() => Promise.resolve<Saying>("sent")),
    unsay: vi.fn<ChatAsks["unsay"]>(),
    react: vi.fn<ChatAsks["react"]>(),
    edit: vi.fn<ChatAsks["edit"]>(() => Promise.resolve<Saying>("sent")),
    keep: vi.fn<ChatAsks["keep"]>(() => Promise.resolve<Saying>("sent")),
    earlier: vi.fn<ChatAsks["earlier"]>(),
    mute: vi.fn<ChatAsks["mute"]>(),
    setChatRules: vi.fn<ChatAsks["setChatRules"]>(),
    switchChannel: vi.fn<ChatAsks["switchChannel"]>(),
    goSide: vi.fn<ChatAsks["goSide"]>(),
    talk: vi.fn<ChatAsks["talk"]>(),
  };
  const onReport = vi.fn();
  let change: (chat: ChatState) => void = () => undefined;
  function Room() {
    const [chat, setChat] = useState(first);
    const hiding = useHiding("abc");
    change = setChat;
    return (
      <WithChat
        about="abc.1"
        chat={chat}
        side={side}
        narrator={narrator}
        leads={leads}
        watches={watches}
        rules={false}
        names={["Ana", "Ben", "Cai"]}
        seats={[0, 1, 2]}
        game="werewolf"
        offline={false}
        people={{ names: ["Ana", "Ben", "Cai"], you: "Ana" }}
        asks={asks}
        onReport={onReport}
        hiding={hiding}
      >
        <h1>The game</h1>
        {/* What a player's sheet offers. */}
        <WhisperTo.Consumer>
          {(whispers) =>
            whispers ? <button onClick={() => whispers.start(1)}>Whisper to seat 1</button> : null
          }
        </WhisperTo.Consumer>
      </WithChat>
    );
  }
  const { container } = render(
    <I18nextProvider i18n={createI18n("Lantern Club", "en")}>
      <AnnouncerProvider>
        <main>
          <Streaming.Provider value={streaming}>
            <Room />
          </Streaming.Provider>
        </main>
      </AnnouncerProvider>
    </I18nextProvider>,
  );
  return { asks, onReport, container, hear: (chat: ChatState) => act(() => change(chat)) };
}
const channel = (name: RegExp) =>
  within(screen.getByRole("group", { name: "Channels" })).getByRole("button", { name });

const firstNamed = (name: string) => {
  const [first] = screen.getAllByRole("button", { name, hidden: true });
  if (!first) throw new Error(`no button is called ${name}`);
  return first;
};

describe("the chat", () => {
  it("tells someone watching why they can't write", () => {
    const first = chatOf();
    const channels = first.channels.map((c) => ({ ...c, write: false }));
    room({ ...first, channels }, false, false, undefined, true);
    expect(screen.getByText("You're watching, so you can read this but not write.")).toBeVisible();
  });

  it("shows only what everyone reads on a stream, until the rest is asked for", async () => {
    const { container } = room(chatOf(), false, false, undefined, false, true);
    expect(channel(/^Village square/)).toHaveAttribute("aria-pressed", "true");
    expect(container).not.toHaveTextContent("The pack");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Show private chat" }));
    await userEvent.click(channel(/^The pack/));
    await userEvent.click(screen.getByRole("button", { name: "Cover private chat" }));
    expect(container).not.toHaveTextContent("The pack");
    expect(channel(/^Village square/)).toHaveAttribute("aria-pressed", "true");
  });

  it("names each channel in the game's words, and starts in the one everyone's in", async () => {
    const { container } = room(chatOf());
    expect(channel(/^Village square/)).toHaveAttribute("aria-pressed", "true");
    expect(channel(/^The pack/)).toHaveAttribute("aria-pressed", "false");
    expect(channel(/^You and the Narrator/)).toBeInTheDocument();
    expect(screen.getByText("Everyone in the room can read this.")).toBeVisible();
    await userEvent.click(channel(/^The pack/));
    expect(screen.getByText(/can read it, and the Narrator\.$/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("names the Narrator's private lines by player", () => {
    room(chatOf(), true);
    expect(channel(/^Ben, in private/)).toBeInTheDocument();
  });

  it("sends with Enter, and starts a new line with Shift", async () => {
    const { asks } = room(chatOf());
    const field = screen.getByLabelText("Write in Village square");
    await userEvent.type(field, "One{Shift>}{Enter}{/Shift}two{Enter}");
    expect(asks.say).toHaveBeenCalledExactlyOnceWith(square, "One\ntwo", undefined, undefined);
    expect(field).toHaveValue("");
    expect(field).toHaveFocus();
  });

  it("keeps what couldn't be sent, and says why", async () => {
    const { asks, container } = room(chatOf());
    const refuse = (why: SayRefused) => asks.say.mockResolvedValueOnce(why);
    refuse("too-fast");
    const field = screen.getByLabelText("Write in Village square");
    await userEvent.type(field, "Hello{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent(/Wait a few seconds/);
    expect(field).toHaveValue("Hello");
    expect(field).toBeInvalid();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("never carries what's written for one channel into another", async () => {
    room(chatOf());
    await userEvent.click(channel(/^The pack/));
    await userEvent.type(screen.getByLabelText("Write in The pack"), "Eli tonight");
    await userEvent.click(channel(/^Village square/));
    expect(screen.getByLabelText("Write in Village square")).toHaveValue("");
    await userEvent.click(channel(/^The pack/));
    expect(screen.getByLabelText("Write in The pack")).toHaveValue("Eli tonight");
  });

  it("stays in the channel they're in when another opens or closes", () => {
    const { hear } = room(chatOf());
    hear(chatOf({ channels: [open(square, { write: false }), open(pack), open(line)] }));
    expect(channel(/^Village square/)).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.getByText("You can't write here now.")).toBeVisible();
  });

  it("starts in the channel everyone reads, wherever it comes in the list", () => {
    room(chatOf({ channels: [open({}), open(pack), open(line), open(square)] }), true);
    expect(channel(/^Village square/)).toHaveAttribute("aria-pressed", "true");
  });

  it("counts what's new in the other channels, until they're opened", async () => {
    const first = chatOf({ messages: [said("old", { channel: pack })] });
    const { hear } = room(first);
    expect(screen.getByRole("button", { name: "Go to the chat" })).toBeVisible();
    const mine = said("mine", { channel: pack, yours: true });
    const messages = [...first.messages, said("new", { channel: pack }), mine, said("here")];
    hear({ ...first, messages });
    expect(channel(/^The pack 1 new/)).toBeVisible();
    expect(screen.getByRole("button", { name: "Go to the chat: 1 new message" })).toBeVisible();
    await userEvent.click(channel(/^The pack/));
    await userEvent.click(channel(/^Village square/));
    expect(channel(/^The pack$/)).toBeVisible();
  });

  it("reads new messages out in the open channel, and only names the others", async () => {
    const first = chatOf({ messages: [said("before")] });
    const { hear } = room(first);
    const log = screen.getByRole("log");
    expect(log).toBeEmptyDOMElement();
    const secret = said("Eli tonight", { channel: pack });
    const second = { ...first, messages: [...first.messages, said("I saw Ana"), secret] };
    hear(second);
    expect(log).toHaveTextContent("Ben: I saw Ana");
    expect(log).toHaveTextContent("New message in The pack");
    expect(log).not.toHaveTextContent("Eli tonight");
    await userEvent.click(screen.getByLabelText("Read new messages out to screen readers"));
    expect(screen.queryByRole("log")).toBeNull();
  });

  it("leaves nothing of a message that's taken down for a screen reader to find", () => {
    const { hear } = room(chatOf());
    const bad = said("Something nasty");
    hear(chatOf({ messages: [bad] }));
    expect(screen.getByRole("log")).toHaveTextContent("Something nasty");
    hear(chatOf({ messages: [{ ...bad, says: { removed: "narrator" } }] }));
    expect(document.body).not.toHaveTextContent("Something nasty");
  });

  it("hides what someone writes, until it's asked for", async () => {
    const cai = said("Ana is lovely", { from: { person: 3, name: "Cai", seat: 2 } });
    const first = chatOf({ messages: [said("Ana is a wolf"), cai] });
    const { container, hear } = room(first);
    await userEvent.click(screen.getByText(/^about what Ben wrote/));
    await userEvent.click(screen.getByRole("button", { name: "Hide what Ben writes" }));
    expect(container).not.toHaveTextContent("Ana is a wolf");
    expect(container).toHaveTextContent("Ana is lovely");
    // Neither read out nor counted, wherever he writes it.
    const secret = said("Trust me", { channel: pack });
    hear({ ...first, messages: [...first.messages, said("It's Cai"), secret] });
    expect(screen.getByRole("log", { name: "New messages" })).toBeEmptyDOMElement();
    expect(channel(/^The pack/)).not.toHaveTextContent("1 new");
    expect(container).not.toHaveTextContent("It's Cai");
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(firstNamed("Show this message"));
    expect(container).toHaveTextContent("Ana is a wolf");
    expect(container).not.toHaveTextContent("It's Cai");
    await userEvent.click(firstNamed("Stop hiding what Ben writes"));
    expect(container).toHaveTextContent("It's Cai");
  });

  it("goes straight to the chat from above the game", async () => {
    room(chatOf());
    await userEvent.click(screen.getByRole("button", { name: "Go to the chat" }));
    expect(screen.getByRole("heading", { name: "Chat" })).toHaveFocus();
  });

  it("asks for earlier messages from the oldest it has", async () => {
    const [one, two] = [said("one"), said("two")];
    const { asks } = room(chatOf({ messages: [one, two], more: [square] }));
    await userEvent.click(screen.getByRole("button", { name: "Show earlier messages" }));
    expect(asks.earlier).toHaveBeenCalledExactlyOnceWith(square, one.id);
  });
});

describe("reactions", () => {
  const reactions = [
    { reaction: "agree" as const, count: 3, yours: true, names: ["Ben"] },
    { reaction: "suspect" as const, count: 1, yours: false, names: ["Cai"] },
  ];

  it("say how many, and who as far as anyone's told, and can be joined or taken back", async () => {
    const message = said("I'm the seer", { reactions });
    const { asks, container } = room(chatOf({ messages: [message] }));
    const given = within(screen.getByRole("list", { name: "Reactions" }));
    const agree = given.getByRole("button", { name: "3 Agree: You, Ben, and 1 other" });
    expect(agree).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(agree);
    expect(asks.react).toHaveBeenLastCalledWith(message.id, "agree", false);
    await userEvent.click(given.getByRole("button", { name: "1 Doubtful: Cai" }));
    expect(asks.react).toHaveBeenLastCalledWith(message.id, "suspect", true);

    await userEvent.click(screen.getByText("More"));
    const choose = within(screen.getByRole("group", { name: "React" }));
    expect(choose.getAllByRole("button")).toHaveLength(6);
    expect(choose.getByRole("button", { name: "Agree" })).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(choose.getByRole("button", { name: "Funny" }));
    expect(asks.react).toHaveBeenLastCalledWith(message.id, "laugh", true);
    expect(screen.getByText("Doubtful: Cai", { selector: ".chat__who li" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("can only be read where this person can't write", async () => {
    const channels = [open(square, { write: false })];
    room(chatOf({ channels, messages: [said("Hello", { reactions })] }));
    const given = within(screen.getByRole("list", { name: "Reactions" }));
    expect(given.queryByRole("button")).toBeNull();
    expect(given.getByText(/Doubtful: Cai/)).toBeInTheDocument();
    await userEvent.click(screen.getByText("More"));
    expect(screen.queryByRole("group", { name: "React" })).toBeNull();
  });
});

describe("mentions", () => {
  it("offers names after an @, and carries on typing after the one that's chosen", async () => {
    const { asks, container } = room(chatOf());
    const field = screen.getByLabelText("Write in Village square");
    await userEvent.type(field, "I saw @");
    const offered = screen.getByRole("group", { name: "Who to mention" });
    const names = within(offered)
      .getAllByRole("button")
      .map((b) => b.textContent);
    expect(names).toEqual(["@Ben", "@Cai"]);
    expect(screen.getByText(/2 people to mention/).closest("[aria-live=polite]")).not.toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    expect(field).toHaveFocus();
    expect(screen.queryByRole("group", { name: "Who to mention" })).toBeNull();
    await userEvent.keyboard("last night{Enter}");
    expect(asks.say).toHaveBeenCalledExactlyOnceWith(
      square,
      "I saw @Ben last night",
      undefined,
      undefined,
    );
  });

  it("puts a name in where they're typing, and keeps what comes after", async () => {
    room(chatOf());
    const field = screen.getByLabelText<HTMLTextAreaElement>("Write in Village square");
    await userEvent.type(field, " did it");
    await userEvent.type(field, "@c", { initialSelectionStart: 0, initialSelectionEnd: 0 });
    await userEvent.click(screen.getByRole("button", { name: "@Cai" }));
    expect(field).toHaveValue("@Cai did it");
    expect(field.selectionStart).toBe(5);
  });

  it("stand out, and say when they're this person", () => {
    const { hear } = room(chatOf());
    const says = (words: string) => ({ says: { words: { words, links: [] } } });
    hear(chatOf({ messages: [said("", says("Is it @Ana?")), said("", says("Or @Cai?"))] }));
    expect(screen.getByText("@Ana")).toHaveAttribute("data-you", "true");
    expect(screen.getByText("@Cai")).toHaveAttribute("data-you", "false");
    expect(screen.getAllByText(/^· mentions you/)).toHaveLength(1);
    expect(screen.getByRole("log")).toHaveTextContent("Ben mentions you: Is it @Ana?");
    expect(screen.getByRole("log")).toHaveTextContent("Ben: Or @Cai?");
    const there = said("", { ...says("@Ana"), channel: pack });
    hear(chatOf({ messages: [there] }));
    expect(screen.getByRole("log")).toHaveTextContent("Someone mentions you in The pack");
  });
});

describe("the chat's rules", () => {
  const rules = () => screen.queryByText("Rules for the chat");

  it("tells everyone what's chosen, and lets only whoever runs the room choose", () => {
    const { hear } = room(chatOf());
    expect(rules()).toBeNull();
    expect(screen.queryByText(/Slow mode is on/)).toBeNull();
    hear(chatOf({ rules: { slow: 30, filter: true } }));
    const slow = screen.getByText("Slow mode is on: one message every 30 seconds.");
    expect(slow).toBeVisible();
    expect(slow.closest("[aria-live=polite]")).not.toBeNull();
    expect(screen.getByText(/aren't allowed here aren't sent/)).toBeVisible();
  });

  it("lets a host choose, who isn't the Narrator", async () => {
    const { asks, container } = room(chatOf(), false, true);
    await userEvent.click(screen.getByText("Rules for the chat"));
    await userEvent.selectOptions(screen.getByLabelText("Slow mode"), "60");
    await userEvent.click(screen.getByRole("checkbox", { name: /Stop messages with words/ }));
    expect(asks.setChatRules).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Save the chat's rules" }));
    expect(asks.setChatRules).toHaveBeenCalledExactlyOnceWith({ slow: 60, filter: true });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("turns slow mode off, and offers no filter where it's always on", async () => {
    const { asks } = room(
      chatOf({ rules: { slow: 45, filter: false }, always_filtered: true }),
      true,
    );
    await userEvent.click(screen.getByText("Rules for the chat"));
    expect(screen.getByLabelText("Slow mode")).toHaveDisplayValue("One message every 45 seconds");
    expect(screen.queryByRole("checkbox", { name: /Stop messages/ })).toBeNull();
    expect(screen.getByText(/because people under 18 can join/)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("Slow mode"), "Off");
    await userEvent.click(screen.getByRole("button", { name: "Save the chat's rules" }));
    expect(asks.setChatRules).toHaveBeenCalledExactlyOnceWith({ filter: false });
  });
});

describe("a message", () => {
  it("offers players only what they can do", async () => {
    const [ben, mine] = [said("Ben's"), said("Mine", { yours: true })];
    const { asks, onReport, container } = room(chatOf({ messages: [ben, mine] }));
    const [first, second] = screen.getAllByRole("listitem");
    if (!first || !second) throw new Error("there are two messages");
    for (const each of [first, second]) await userEvent.click(within(each).getByText("More"));
    expect(within(first).queryByRole("button", { name: "Take it down" })).toBeNull();
    expect(within(first).queryByRole("button", { name: /Mute/ })).toBeNull();
    await userEvent.click(within(first).getByRole("button", { name: "Report it" }));
    expect(onReport).toHaveBeenCalledExactlyOnceWith(ben);
    expect(within(second).queryByRole("button", { name: "Report it" })).toBeNull();
    await userEvent.click(within(second).getByRole("button", { name: "Take it down" }));
    expect(asks.unsay).toHaveBeenCalledExactlyOnceWith(mine.id);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("can be changed by whoever wrote it, while there's time", async () => {
    const mine = said("I am teh seer", { yours: true, editable: 60 });
    const old = said("Old", { yours: true });
    const { asks, container } = room(chatOf({ messages: [mine, old] }));
    for (const more of screen.getAllByText("More")) await userEvent.click(more);
    // Only the new one can be.
    await userEvent.click(screen.getByRole("button", { name: "Change it" }));
    const field = screen.getByLabelText("Change your message");
    expect(field).toHaveFocus();
    expect(field).toHaveValue("I am teh seer");
    expect(await axeViolations(container)).toEqual([]);

    asks.edit.mockResolvedValueOnce("too-late");
    await userEvent.clear(field);
    await userEvent.type(field, "I am the seer{Enter}");
    expect(asks.edit).toHaveBeenLastCalledWith(mine.id, "I am the seer");
    expect(await screen.findByRole("alert")).toHaveTextContent(/too late to change it/);
    expect(field).toHaveValue("I am the seer");
    await userEvent.type(field, "{Enter}");
    await waitFor(() => expect(field).not.toBeInTheDocument());
    expect(screen.getAllByText("More")[0]?.closest("summary")).toHaveFocus();
  });

  it("stops offering to change it once the time is up, and says one was changed", () => {
    vi.useFakeTimers();
    try {
      const mine = said("Hello", { yours: true, editable: 5, edited: true });
      room(chatOf({ messages: [mine, said("Hi")] }));
      const change = () => screen.queryByRole("button", { name: "Change it", hidden: true });
      expect(screen.getAllByText(/edited/)).toHaveLength(1);
      act(() => void vi.advanceTimersByTime(4999));
      expect(change()).not.toBeNull();
      act(() => void vi.advanceTimersByTime(1));
      expect(change()).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("lets the Narrator take any down, and mute whoever wrote it", async () => {
    const ben = said("Ben's");
    const { asks, hear } = room(chatOf({ messages: [ben] }), true);
    await userEvent.click(screen.getByText("More"));
    await userEvent.click(screen.getByRole("button", { name: "Take it down" }));
    expect(asks.unsay).toHaveBeenCalledExactlyOnceWith(ben.id);
    await userEvent.click(screen.getByRole("button", { name: "Mute Ben" }));
    expect(asks.mute).toHaveBeenLastCalledWith(2, true);
    hear(chatOf({ messages: [ben], muted: [2] }));
    await userEvent.click(screen.getByRole("button", { name: "Let Ben write again" }));
    expect(asks.mute).toHaveBeenLastCalledWith(2, false);
  });

  it("doesn't say who wrote one without a name", () => {
    const unnamed = said("Boo");
    delete unnamed.from;
    room(chatOf({ messages: [unnamed] }));
    expect(screen.getByText("Someone, without their name")).toBeVisible();
  });

  it("says who took one down, and shows only the links that work here", () => {
    const words = "https://a.example and https://b.example";
    const links = said("", { says: { words: { words, links: ["https://a.example"] } } });
    room(chatOf({ messages: [links, said("", { says: { removed: "moderator" } })] }));
    const link = screen.getByRole("link");
    expect(link).toHaveAttribute("href", "https://a.example");
    expect(link).toHaveAttribute("rel", expect.stringContaining("noreferrer"));
    expect(screen.getByText("Taken down by a moderator.")).toBeVisible();
  });
});

describe("claiming a role", () => {
  const claims = ["villager", "seer"];
  const says = (words: string) => ({ says: { words: { words, links: [], claim: "seer" } } });

  it("needs no words, and starts again once it's sent", async () => {
    const { asks, container } = room(chatOf({ claims }));
    const choice = screen.getByLabelText("Claim a role");
    expect(choice).toHaveAccessibleDescription(/doesn't have to be true/);
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(choice, "Seer");
    asks.say.mockResolvedValueOnce("too-fast");
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(asks.say).toHaveBeenLastCalledWith(square, "", "seer", undefined);
    // What wasn't sent stays, to be tried again.
    expect(choice).toHaveValue("seer");
    await userEvent.type(screen.getByLabelText("Write in Village square"), "Really{Enter}");
    expect(asks.say).toHaveBeenLastCalledWith(square, "Really", "seer", undefined);
    expect(choice).toHaveValue("");
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(asks.say).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("alert")).toHaveTextContent("Write something first.");
  });

  it("isn't offered to someone who has none to claim", () => {
    room(chatOf());
    expect(screen.queryByLabelText("Claim a role")).toBeNull();
  });

  it("stands out from the words, and is read out with them", () => {
    const { hear } = room(chatOf({ messages: [said("", says("Trust me"))] }));
    expect(screen.getByText("Claims to be: Seer.")).toBeVisible();
    expect(screen.getByText("Trust me")).toBeVisible();
    const more = [said("", says("Trust me")), said("", says(""))];
    hear(chatOf({ messages: more }));
    const log = within(screen.getByRole("log", { name: "New messages" }));
    expect(log.getByText("Ben: Claims to be: Seer.")).toBeInTheDocument();
  });
});

describe("side rooms in the chat", () => {
  const sideRooms: Channel = { id: "side-rooms" };
  const inside: SideRooms = {
    others: [1],
    rooms: [{ number: 1, seats: [0, 1], door: "knock", you: "inside" }],
  };

  it("say who can read them, and who each message was between", async () => {
    const between = (words: string, others: string[]) =>
      said(words, { channel: sideRooms, with: others });
    const messages = [
      between("One", ["Ben"]),
      between("Two", ["Ben"]),
      between("Three", ["Ben", "Cai"]),
    ];
    const channels = [open(square), open(sideRooms, { read_by: "side-room" })];
    room(chatOf({ channels, messages }), false, false, inside);
    await userEvent.click(channel(/^Side rooms/));
    const help = "Only those in this side room now can read it. The Narrator can't.";
    expect(screen.getByText(help)).toBeVisible();
    expect(screen.getAllByText("With Ben")).toHaveLength(1);
    expect(screen.getAllByText("With Ben and Cai")).toHaveLength(1);
  });

  it("say why nobody can write in them, to a player and to the Narrator", async () => {
    const channels = [open(square), open(sideRooms, { read_by: "side-room", write: false })];
    const { container } = room(chatOf({ channels }));
    await userEvent.click(channel(/^Side rooms/));
    expect(screen.getByText(/go into a side room with someone else in it/)).toBeVisible();
    container.remove();
    room(chatOf({ channels }), true);
    await userEvent.click(channel(/^Side rooms/));
    expect(screen.getByText(/^You can't read what players say to each other/)).toBeVisible();
  });

  it("say so when the Narrator reads them", async () => {
    const channels = [open(square), open(sideRooms, { read_by: "side-room", overheard: true })];
    const { container } = room(chatOf({ channels }));
    await userEvent.click(channel(/^Side rooms/));
    const help = "Those in this side room now can read it, and so can the Narrator.";
    expect(screen.getByText(help)).toBeVisible();
    container.remove();
    const listening = { read_by: "side-room", overheard: true, write: false } as const;
    room(chatOf({ channels: [open(square), open(sideRooms, listening)] }), true);
    await userEvent.click(channel(/^Side rooms/));
    expect(screen.getByText(/^You can read what players say here in private/)).toBeVisible();
  });
});

describe("turning a channel off", () => {
  const channels = (on: boolean) => [
    open(square, { on: true }),
    open(pack, { on, write: on }),
    open(line),
  ];

  it("is for the Narrator, who still sees it and can turn it on", async () => {
    const { asks, hear, container } = room(chatOf({ channels: channels(true) }), true);
    await userEvent.click(channel(/^The pack/));
    const off = screen.getByRole("button", { name: "Turn off The pack" });
    expect(off).toHaveAccessibleDescription(/^Whoever is in it won't see it/);
    await userEvent.click(off);
    expect(asks.switchChannel).toHaveBeenLastCalledWith("werewolves", false);

    hear(chatOf({ channels: channels(false) }));
    expect(channel(/^The pack \(off\)/)).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("This channel is off, so only you can see it.")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Turn on The pack" }));
    expect(asks.switchChannel).toHaveBeenLastCalledWith("werewolves", true);
  });

  it("isn't offered for a line to a player, or to players at all", async () => {
    room(chatOf({ channels: channels(true) }), true);
    await userEvent.click(channel(/in private/));
    expect(screen.queryByRole("button", { name: /^Turn off/ })).toBeNull();
  });
});

describe("someone who can't write", () => {
  const quiet = (channels: Channel[]) =>
    [square, pack, line].map((each) => open(each, { write: channels.includes(each) }));

  it.each([
    ["a moderator", { silenced: true, channels: quiet([]) }, /^A moderator has stopped you/],
    ["the Narrator", { muted: [1], channels: quiet([line]) }, /^The Narrator has muted you/],
    ["the phase", { channels: quiet([line]) }, "You can't write here now."],
  ])("is told it's because of %s", (_, change, words) => {
    room(chatOf(change));
    expect(screen.getByText(words)).toBeVisible();
  });

  it("isn't told of a mute when they run the game", () => {
    room(chatOf({ muted: [2], channels: quiet([]) }), true);
    expect(screen.getByText("You can't write here now.")).toBeVisible();
  });
});

describe("whispers", () => {
  const whispers: Channel = { id: "whispers" };
  const beside = (seats: number[], refusing: number[] = []) =>
    open(whispers, { read_by: "whisper", neighbours: { seats, refusing } });
  const only = (seats: number[], refusing?: number[]) =>
    chatOf({ channels: [beside(seats, refusing)] });

  it("go to whoever is chosen, who has to be chosen again once they've moved", async () => {
    const { asks, container, hear } = room(only([0, 1]));
    const words = screen.getByRole("textbox", { name: "Write in Whispers" });
    await userEvent.type(words, "Psst{Enter}");
    expect(asks.say).not.toHaveBeenCalled();
    const to = screen.getByRole("combobox", { name: "Whisper to" });
    expect(to).toHaveFocus();
    expect(to).toHaveAccessibleDescription("Choose who to whisper to first.");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(to, "Ben");

    hear(only([0]));
    expect(to).toHaveValue("");
    await userEvent.type(words, "{Enter}");
    expect(asks.say).not.toHaveBeenCalled();

    hear(only([0, 1]));
    await userEvent.selectOptions(to, "Ben");
    await userEvent.type(words, "{Enter}");
    expect(asks.say).toHaveBeenCalledExactlyOnceWith(whispers, "Psst", undefined, 1);
  });

  it("start from someone's seat, ready to write to them", async () => {
    room(chatOf({ channels: [open({}), beside([0, 1])] }));
    const [everyone] = within(screen.getByRole("group", { name: "Channels" })).getAllByRole(
      "button",
    );
    if (everyone) await userEvent.click(everyone);
    expect(screen.queryByRole("combobox", { name: "Whisper to" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Whisper to seat 1" }));
    expect(screen.getByRole("combobox", { name: "Whisper to" })).toHaveValue("1");
    expect(screen.getByRole("textbox", { name: "Write in Whispers" })).toHaveFocus();
  });

  it("start with the only neighbour there is", () => {
    room(only([1]));
    expect(screen.getByRole("combobox", { name: "Whisper to" })).toHaveValue("1");
  });

  it("can be turned down from a neighbour", async () => {
    const { asks } = room(only([0, 1], [1]));
    await userEvent.click(screen.getByText("Turn down whispers"));
    expect(screen.getByRole("checkbox", { name: "Ben" })).toBeChecked();
    await userEvent.click(screen.getByRole("checkbox", { name: "Ana" }));
    expect(asks.goSide).toHaveBeenCalledExactlyOnceWith({ refuse: { seat: 0, on: true } });
  });

  it("are seen by the table, and not heard", () => {
    room({ ...only([0, 1]), whispering: [{ id: 1, from: 0, to: 1 }] });
    const seen = screen.getByRole("log", { name: "Whispers at the table" });
    expect(seen).toHaveTextContent("Ana is whispering to Ben.");
  });

  it("say why nobody can write them, to a player and to the Narrator", () => {
    const shut = chatOf({ channels: [open(whispers, { read_by: "whisper", write: false })] });
    room(shut);
    expect(screen.getByText("You can't whisper to anyone now.")).toBeVisible();
    room(shut, true);
    expect(screen.getByText("You can't read what players whisper to each other.")).toBeVisible();
  });
});

describe("a private talk", () => {
  const talk: Channel = { among: [0, 2] };
  const going = (change: Partial<OpenChannel> = {}) =>
    open(talk, { read_by: "talk", on: true, ...change });

  it("is started by the Narrator with two players or more, and opened", async () => {
    const { asks, container, hear } = room(chatOf(), true);
    await userEvent.click(screen.getByText("Talk to several players in private"));
    await userEvent.click(screen.getByRole("checkbox", { name: "Cai" }));
    const start = screen.getByRole("button", { name: "Start a private talk" });
    expect(start).toBeDisabled();
    await userEvent.click(screen.getByRole("checkbox", { name: "Ana" }));
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(start);
    expect(asks.talk).toHaveBeenCalledExactlyOnceWith([0, 2], true);
    hear(chatOf({ channels: [open(square), going()] }));
    expect(channel(/^Private talk: Ana and Cai/)).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(screen.getByRole("button", { name: "End this private talk" }));
    expect(asks.talk).toHaveBeenLastCalledWith([0, 2], false);
  });

  it("isn't opened by itself for a player, who's told who can read it", async () => {
    room(chatOf({ channels: [going(), open(square)] }));
    expect(channel(/^Village square/)).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByText("Talk to several players in private")).not.toBeInTheDocument();
    await userEvent.click(channel(/^Private talk: Ana and Cai/));
    const words = screen.getByRole("textbox", { name: "Write in Private talk: Ana and Cai" });
    expect(words).toHaveAccessibleDescription(
      "Only the Narrator and the players named here can read this. Nobody else is told of it.",
    );
    expect(screen.queryByRole("button", { name: /this private talk/ })).not.toBeInTheDocument();
  });

  it("can still be read once it's over, and the Narrator can go on with it", async () => {
    const { asks } = room(chatOf({ channels: [going({ on: false, write: false })] }), true);
    expect(screen.getByText(/^This private talk is over/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Go on with this private talk" }));
    expect(asks.talk).toHaveBeenCalledExactlyOnceWith([0, 2], true);
  });
});

describe("wills", () => {
  const pages: ChatState["pages"] = [
    { page: "will", words: "I saw Ben" },
    { page: "note", words: "" },
  ];

  it("are kept when their writer says so, and say what couldn't be", async () => {
    const user = userEvent.setup();
    const { asks, container } = room(chatOf({ pages }));
    await user.click(screen.getByText("What you'd leave to be read"));
    const will = screen.getByRole("textbox", { name: "Your will" });
    expect(will).toHaveValue("I saw Ben");
    await user.type(will, " leave");
    await user.click(screen.getByRole("button", { name: "Keep your will" }));
    expect(asks.keep).toHaveBeenCalledWith("will", "I saw Ben leave");
    expect(await screen.findByText("Kept.")).toBeVisible();
    asks.keep.mockResolvedValueOnce("blocked-word");
    const note = screen.getByRole("textbox", { name: "A note for whoever you kill" });
    await user.type(note, "Tapioca");
    await user.click(screen.getByRole("button", { name: "Keep your note" }));
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(note).toBeInvalid();
    expect(note).toHaveValue("Tapioca");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("aren't offered in a game without them, or shown on a stream", () => {
    room(chatOf());
    expect(screen.queryByText("What you'd leave to be read")).not.toBeInTheDocument();
    room(chatOf({ pages }), false, false, undefined, false, true);
    expect(screen.queryByText("What you'd leave to be read")).not.toBeInTheDocument();
  });

  it("go when the server says they can't be written any more", () => {
    const after = hearChat(chatOf({ pages }), { channels: chatOf() });
    expect(after?.pages).toEqual([]);
  });

  it("are headed by whose death they were found with, and only the Narrator sees who wrote them", () => {
    const by = { person: 3, name: "Cai", seat: 2 };
    const found = (page: "will" | "note" | "forgery") => ({ found: { seat: 0, page } });
    const unnamed = said("It was Ben", found("will"));
    delete unnamed.from;
    const { container } = room(chatOf({ messages: [unnamed] }));
    expect(within(container).getByText("Ana's will")).toBeVisible();
    expect(within(container).queryByText(/by Cai/)).toBeNull();
    const { container: narrators } = room(
      chatOf({
        messages: [
          said("It was Ben", { from: by, ...found("forgery") }),
          said("Goodnight", { from: by, ...found("note") }),
        ],
      }),
      true,
    );
    expect(within(narrators).getByText("Ana's will, forged by Cai")).toBeVisible();
    expect(within(narrators).getByText("A note left with Ana by Cai")).toBeVisible();
  });
});

describe("someone deafened", () => {
  it("is told so, whichever channel is open", () => {
    room(chatOf({ channels: [open(square, { deaf: true }), open(line)] }));
    expect(screen.getByText(/^You can't hear or read what the other players say/)).toBeVisible();
  });
});
