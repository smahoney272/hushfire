import { SCREEN_FORMAT, type Line, type View, type ViewUpdate } from "@hushfire/engine";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeSocket, latest } from "../test/socket";
import { RoomConnection } from "./connection";

const line = (key: string): Line => ({ text: { key, details: {} }, to: [] });
const update = (step: number, linesBefore: number, ...keys: string[]): { view: ViewUpdate } => ({
  view: {
    format: SCREEN_FORMAT,
    place: { edition: 0, step },
    view: { table: { status: "playing" } } as View,
    linesBefore,
    lines: keys.map(line),
  },
});
const lobby = { lobby: { you: 1, narrator: { id: 0 }, players: [], least: 5, most: 15 } };
const answer = { prompt: "vote", answer: "pass" } as const;

describe("a signed-in device's connection", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("watches from the watch link's own address, and forgets that anyone can when it reconnects", () => {
    const connection = new RoomConnection("abc", { key: "k" }, true);
    const leave = connection.subscribe(() => undefined);
    expect(latest().url).toMatch(/\/rooms\/watch\/abc\/ws$/);
    latest().open();
    latest().say({ watching: { count: 1, you: true } });
    expect(connection.state().watching).toEqual({ count: 1, you: true });
    connection.watch("close");
    expect(latest().sent.at(-1)).toEqual({ watching: "close" });
    latest().drop();
    vi.advanceTimersByTime(20_000);
    latest().open();
    expect(connection.state().watching).toBeUndefined();
    leave();
  });

  it("shows a new ticket each time it connects", async () => {
    let tickets = 0;
    const ticket = () => Promise.resolve(`ticket-${++tickets}`);
    const leave = new RoomConnection("abc", { ticket }).subscribe(() => undefined);
    for (const n of [1, 2]) {
      latest().open();
      await vi.advanceTimersByTimeAsync(0);
      expect(latest().sent).toEqual([
        { "enter-signed-in": { ticket: `ticket-${n}` } },
        { hello: { format: SCREEN_FORMAT } },
      ]);
      latest().drop();
      await vi.advanceTimersByTimeAsync(1000);
    }
    leave();
  });

  it("tries again when there's no ticket, and says nothing once it's left", async () => {
    const room = new RoomConnection("abc", { ticket: () => Promise.resolve(undefined) });
    const leave = room.subscribe(() => undefined);
    latest().open();
    await vi.advanceTimersByTimeAsync(0);
    expect(latest().sent).toEqual([]);
    expect(room.state().link).toBe("lost");
    await vi.advanceTimersByTimeAsync(1000);
    expect(FakeSocket.all).toHaveLength(2);
    latest().open();
    leave();
    await vi.advanceTimersByTimeAsync(0);
    expect(latest().sent).toEqual([]);
  });
});

describe("a room's connection", () => {
  let room: RoomConnection;
  let leave: () => void;
  const story = () => room.state().game?.lines.map((l) => l.text.key);

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
    room = new RoomConnection("abc", { key: "secret-key" });
    leave = room.subscribe(() => undefined);
    latest().open();
  });
  afterEach(() => {
    leave();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("says who it is in the first message, and never in the address", () => {
    expect(latest().url).toMatch(/^ws:.*\/rooms\/abc\/ws$/);
    expect(latest().sent).toEqual([
      { enter: { key: "secret-key" } },
      { hello: { format: SCREEN_FORMAT } },
    ]);
  });

  it("keeps the game on screen while it's gone, and asks only for what it missed", () => {
    latest().say(update(3, 0, "one", "two"));
    latest().drop();
    expect(room.state().link).toBe("lost");
    expect(story()).toEqual(["one", "two"]);
    vi.advanceTimersByTime(1000);
    expect(FakeSocket.all).toHaveLength(2);
    latest().open();
    expect(latest().sent[1]).toEqual({
      hello: { format: SCREEN_FORMAT, have: { edition: 0, step: 3 } },
    });
    latest().say(update(4, 2, "three"));
    expect(room.state().link).toBe("open");
    expect(story()).toEqual(["one", "two", "three"]);
  });

  it("keeps the words written in the game that it has been sent", () => {
    const written = (step: number, texts: Record<string, string>) => {
      const message = update(step, 0);
      return { view: { ...message.view, texts } };
    };
    latest().say(update(1, 0));
    expect(room.state().game?.texts).toEqual({});
    latest().say(written(2, { "7": "first" }));
    latest().say(written(3, { "9": "second" }));
    expect(room.state().game?.texts).toEqual({ "7": "first", "9": "second" });
  });

  it("replaces lines the Narrator went back over", () => {
    latest().say(update(3, 0, "one", "two", "three"));
    latest().say(update(1, 1, "corrected"));
    expect(story()).toEqual(["one", "corrected"]);
  });

  it("waits longer each time, and tries at once when the device is back online", () => {
    for (const wait of [650, 1300, 2600]) {
      const before = FakeSocket.all.length;
      latest().drop();
      vi.advanceTimersByTime(wait);
      expect(FakeSocket.all).toHaveLength(before + 1);
    }
    latest().drop();
    window.dispatchEvent(new Event("online"));
    expect(FakeSocket.all).toHaveLength(5);
  });

  it("sends an answer once, and says why one is refused", () => {
    latest().say(update(1, 0));
    room.answer(answer);
    room.answer(answer);
    expect(latest().sent.slice(2)).toEqual([{ answer: { reference: 1, answer } }]);
    latest().say({ reply: { reference: 1, outcome: { refused: { reason: "not-now" } } } });
    expect(room.state().refused).toBe("not-now");
    room.answer(answer);
    latest().say({ reply: { reference: 2, outcome: "accepted" } });
    expect(room.state().refused).toBeUndefined();
  });

  it("takes a connection that never replies as lost", () => {
    latest().say(update(1, 0));
    room.answer(answer);
    vi.advanceTimersByTime(10_000);
    expect(room.state().link).toBe("lost");
    // Nothing is sent, or kept to send later, while it's gone.
    room.answer(answer);
    vi.advanceTimersByTime(1000);
    latest().open();
    expect(latest().sent).toHaveLength(2);
  });

  it("drops the last game when the room goes back to the lobby", () => {
    latest().say(update(1, 0, "one"));
    latest().say(lobby);
    expect(room.state().game).toBeUndefined();
    latest().say(update(1, 0, "new"));
    expect(room.state().lobby).toBeUndefined();
    expect(story()).toEqual(["new"]);
  });

  it("keeps who's waiting for a seat, and seats them as the Narrator", () => {
    latest().say(update(1, 0));
    const gus = { id: 7, name: "Gus", connected: true };
    latest().say({ waiting: { people: [gus] } });
    expect(room.state().waiting).toEqual([gus]);
    room.seat(7, 4);
    room.seat(7, 4);
    expect(latest().sent.slice(2)).toEqual([{ seat: { reference: 1, person: 7, after: 4 } }]);
    latest().say({ reply: { reference: 1, outcome: "accepted" } });
    latest().say({ waiting: { people: [] } });
    expect(room.state().waiting).toEqual([]);
    latest().say(lobby);
    expect(room.state().waiting).toBeUndefined();
  });

  it.each([
    { closed: { reason: "removed" } },
    { closed: { reason: "elsewhere" } },
    { update: { who: "screen" } },
  ])("stays away after %o", (message) => {
    latest().say(message);
    vi.advanceTimersByTime(60_000);
    expect(FakeSocket.all).toHaveLength(1);
  });
});

describe("an in-person game's board in its room", () => {
  let room: RoomConnection;
  let leave: () => void;
  const board = {
    answer: vi.fn(() => "accepted" as const),
    catchUp: vi.fn(),
    opened: vi.fn(),
  };
  const relaying = { updates: [], seats: [0, 1], night: false, deadlines: [] };
  const opened = { room: { people: [] } };

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
    vi.clearAllMocks();
    room = new RoomConnection("abc", { key: "narrator-key" });
    room.serve(board);
    leave = room.subscribe(() => undefined);
    latest().open();
  });
  afterEach(() => {
    leave();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("sends phones' screens only once the room knows it, and again after it's back", () => {
    expect(room.relay(relaying)).toBe(false);
    latest().say(opened);
    expect(board.opened).toHaveBeenCalledTimes(1);
    expect(room.relay(relaying)).toBe(true);
    expect(latest().sent.at(-1)).toEqual({ relay: relaying });
    latest().say(opened);
    expect(board.opened).toHaveBeenCalledTimes(1);
    latest().drop();
    vi.advanceTimersByTime(1000);
    latest().open();
    latest().say(opened);
    expect(board.opened).toHaveBeenCalledTimes(2);
  });

  it("passes the board answers given on phones, and tells the room what became of them", () => {
    latest().say(opened);
    latest().say({ answer: { to: 7, seat: 2, answer } });
    expect(board.answer).toHaveBeenCalledWith(2, answer);
    expect(latest().sent.at(-1)).toEqual({ replied: { to: 7, outcome: "accepted" } });
  });

  it("sends a viewer's whole story again when the room asks", () => {
    latest().say({ "catch-up": { seat: 3 } });
    latest().say({ "catch-up": {} });
    expect(board.catchUp.mock.calls).toEqual([[3], [undefined]]);
  });

  it("gives a waiting person a seat", () => {
    latest().say(opened);
    room.give(4, 1);
    expect(latest().sent.at(-1)).toEqual({ give: { reference: 1, person: 4, seat: 1 } });
  });
});

describe("a phone in an in-person game's room", () => {
  beforeEach(() => {
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
  });
  afterEach(() => vi.unstubAllGlobals());

  it("knows when the Narrator's device is away and back", () => {
    const room = new RoomConnection("abc", { key: "player-key" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    latest().say({ narrator: { connected: false } });
    expect(room.state().narrator).toBe(false);
    latest().say({ narrator: { connected: true } });
    expect(room.state().narrator).toBe(true);
    leave();
  });

  it("keeps an answer until the Narrator's device is back, if it's still asked for", () => {
    vi.useFakeTimers();
    const room = new RoomConnection("abc", { key: "player-key" });
    const leave = room.subscribe(() => undefined);
    const answers = () => latest().sent.filter((sent) => "answer" in (sent as object)).length;
    const asks = (...ids: string[]) =>
      latest().say({
        view: {
          format: 2,
          place: { edition: 0, step: 0 },
          view: { table: {}, you: { seat: 0, told: [], prompts: ids.map((id) => ({ id })) } },
          linesBefore: 0,
          lines: [],
        },
      });
    try {
      latest().open();
      asks(answer.prompt);
      latest().say({ narrator: { connected: false } });
      room.answer(answer);
      expect(room.state().held).toBe(true);
      expect(answers()).toBe(0);
      // It goes even if nothing changed meanwhile.
      latest().say({ narrator: { connected: true } });
      vi.advanceTimersByTime(2000);
      expect(answers()).toBe(1);
      expect(room.state().held).toBeUndefined();

      // The Narrator gave it by hand, so it isn't asked for once the phone has caught up.
      latest().say({ reply: { reference: 1, outcome: "accepted" } });
      latest().say({ narrator: { connected: false } });
      room.answer(answer);
      latest().say({ narrator: { connected: true } });
      asks();
      vi.advanceTimersByTime(2000);
      expect(answers()).toBe(1);
      expect(room.state().held).toBeUndefined();
    } finally {
      leave();
      vi.useRealTimers();
    }
  });

  it("refuses answers for the board when this device isn't one", () => {
    const room = new RoomConnection("abc", { key: "player-key" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    latest().say({ answer: { to: 1, seat: 0, answer } });
    expect(latest().sent.at(-1)).toEqual({
      replied: { to: 1, outcome: { refused: { reason: "narrator-away" } } },
    });
    leave();
  });
});

describe("reporting over the connection", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("gives each report its own answer, and says one didn't send if the connection drops", async () => {
    const room = new RoomConnection("abc", { key: "k" });
    const leave = room.subscribe(() => undefined);
    expect(await room.report({ person: 0 }, "abuse", "")).toEqual({ refused: "unavailable" });
    latest().open();
    latest().say(lobby);
    const first = room.report({ person: 0 }, "abuse", "");
    const second = room.report({ person: 2 }, "spam", "Adverts.");
    expect(latest().sent.slice(2)).toEqual([
      { report: { reference: 1, about: { person: 0 }, category: "abuse", words: "" } },
      { report: { reference: 2, about: { person: 2 }, category: "spam", words: "Adverts." } },
    ]);
    latest().say({ reported: { reference: 2, refused: "too-many" } });
    latest().say({ reported: { reference: 1, report: "r1" } });
    expect(await second).toEqual({ refused: "too-many" });
    expect(await first).toEqual({ kept: "r1" });

    const third = room.block({ seat: 1 });
    const fourth = room.block({ person: 0 });
    expect(latest().sent.slice(4)).toEqual([
      { block: { reference: 3, about: { seat: 1 } } },
      { block: { reference: 4, about: { person: 0 } } },
    ]);
    latest().say({ blocked: { reference: 4, refused: "no-account" } });
    latest().say({ blocked: { reference: 3 } });
    expect(await third).toBe("blocked");
    expect(await fourth).toBe("no-account");

    const thanks = room.thank({ seat: 1 }, ["welcoming"]);
    const more = room.thank({ seat: 2 }, ["good-sport"]);
    expect(latest().sent.slice(6)).toEqual([
      { thank: { reference: 5, about: { seat: 1 }, kudos: ["welcoming"] } },
      { thank: { reference: 6, about: { seat: 2 }, kudos: ["good-sport"] } },
    ]);
    latest().say({ thanked: { reference: 6, refused: "guest" } });
    latest().say({ thanked: { reference: 5 } });
    expect(await thanks).toBe("thanked");
    expect(await more).toBe("guest");

    const unthanked = room.thank({ seat: 1 }, ["welcoming"]);
    const unknown = room.block({ person: 0 });
    const lost = room.report({ person: 0 }, "abuse", "");
    latest().drop();
    expect(await lost).toEqual({ refused: "unavailable" });
    expect(await unknown).toBe("unavailable");
    expect(await unthanked).toBe("unavailable");
    leave();
  });

  it("keeps who runs the game and who did the last thing, and answers each change", async () => {
    const room = new RoomConnection("abc", { key: "k" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    latest().say(lobby);
    const people = [{ id: 0, name: "Nia", connected: true }];
    latest().say({ narrators: { you: 0, people } });
    latest().say({ decided: { by: 1 } });
    expect(room.state()).toMatchObject({ narrators: { you: 0, people }, decided: 1 });
    const help = room.help(1, true);
    const hand = room.handOver({ seat: 2 });
    expect(latest().sent.slice(2)).toEqual([
      { help: { reference: 1, person: 1, helps: true } },
      { "hand-over": { reference: 2, to: { seat: 2 } } },
    ]);
    latest().say({ handed: { reference: 2, refused: "not-here" } });
    latest().say({ handed: { reference: 1 } });
    expect(await hand).toBe("not-here");
    expect(await help).toBe("done");
    // What this person does themself is the last thing done.
    room.act("undo");
    latest().say({ reply: { reference: 3, outcome: "accepted" } });
    expect(room.state().decided).toBeUndefined();
    leave();
  });
});

describe("what moderators do, over the connection", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  const statement = (action: string) => ({ action, kind: "warning", reason: "Be kind." });

  it("keeps each warning until it's read, and asks nothing of a board that isn't there", () => {
    const room = new RoomConnection("abc", { key: "k" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    for (const action of ["w1", "w2", "w1"])
      latest().say({ told: { statement: statement(action) } });
    expect(room.state().warnings?.map((w) => w.action)).toEqual(["w2", "w1"]);
    room.read("w2");
    expect(latest().sent.at(-1)).toEqual({ seen: { action: "w2" } });
    expect(room.state().warnings?.map((w) => w.action)).toEqual(["w1"]);
    leave();
  });

  it("chooses another name, which every device of theirs hears", async () => {
    const room = new RoomConnection("abc", { key: "k" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    latest().say(lobby);
    const told = (action: string, kind: string) =>
      latest().say({ told: { statement: { action, kind } } });
    told("w1", "warning");
    told("a1", "force-rename");
    const refused = room.rename({ name: "Cai" });
    expect(latest().sent.at(-1)).toEqual({ rename: { reference: 1, who: { name: "Cai" } } });
    latest().say({ renamed: { reference: 1, refused: "name-changed" } });
    expect(await refused).toEqual({ refused: "name-changed" });
    expect(room.state().warnings).toHaveLength(2);
    // This one was chosen on another device.
    latest().say({ renamed: { reference: 7 } });
    expect(room.state().warnings?.map((w) => w.action)).toEqual(["w1"]);
    const cut = room.rename({ name: "Kit" });
    latest().drop();
    expect(await cut).toEqual({ refused: "unavailable" });
    leave();
  });

  it("knows who locked the room, and forgets it when it connects again", async () => {
    const room = new RoomConnection("abc", { key: "k" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    latest().say({ locked: { by: "moderator" } });
    expect(room.state().locked).toBe("moderator");
    latest().say({ locked: { by: null } });
    expect(room.state().locked).toBeUndefined();
    latest().say({ locked: { by: "narrator" } });
    // It was unlocked while this device was away, so nothing is said of it.
    latest().drop();
    await vi.advanceTimersByTimeAsync(1000);
    latest().open();
    expect(room.state().locked).toBeUndefined();
    leave();
  });

  it("says why someone was taken out", () => {
    const room = new RoomConnection("abc", { key: "k" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    latest().say({ closed: { reason: "moderated", statement: statement("a1") } });
    expect(room.state().closed).toBe("moderated");
    expect(room.state().statement?.action).toBe("a1");
    leave();
  });
});

describe("the chat over the connection", () => {
  beforeEach(() => {
    vi.stubGlobal("WebSocket", FakeSocket);
    FakeSocket.all = [];
  });
  afterEach(() => vi.unstubAllGlobals());

  it("keeps what it's told, and gives each message sent its own answer", async () => {
    const room = new RoomConnection("abc", { key: "k" });
    const leave = room.subscribe(() => undefined);
    latest().open();
    latest().say(lobby);
    expect(room.state().chat).toBeUndefined();
    const channel = { id: "square" };
    const chat = { channels: [], muted: [], silenced: false, messages: [], more: [] };
    latest().say({ chat });
    const words = { words: { words: "Hello", links: [] } };
    const message = { id: "m1", channel, yours: false, at: 0, says: words };
    latest().say({ message });
    expect(room.state().chat?.messages).toEqual([message]);

    const [first, second] = [room.say(channel, "One"), room.say(channel, "Two")];
    room.unsay("m1");
    room.earlier(channel, "m1");
    room.mute(2, true);
    const reported = room.reportMessage("m1", "threats", "");
    expect(latest().sent.slice(2)).toEqual([
      { say: { reference: 1, channel, words: "One" } },
      { say: { reference: 2, channel, words: "Two" } },
      { unsay: { message: "m1" } },
      { earlier: { channel, before: "m1" } },
      { mute: { about: { person: 2 }, muted: true } },
      { "report-message": { reference: 3, message: "m1", category: "threats", words: "" } },
    ]);
    latest().say({ sent: { reference: 2, refused: "too-fast" } });
    latest().say({ sent: { reference: 1 } });
    latest().say({ reported: { reference: 3, report: "r1" } });
    expect(await second).toBe("too-fast");
    expect(await first).toBe("sent");
    expect(await reported).toEqual({ kept: "r1" });

    const lost = room.say(channel, "Three");
    latest().drop();
    expect(await lost).toBe("unavailable");
    leave();
  });
});
