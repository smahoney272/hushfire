import { axeViolations } from "@hushfire/ui/testing";
import { act, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useSyncExternalStore } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import { FakeSocket, latest } from "../../test/socket";
import { RoomConnection } from "../connection";
import type { OpenChannel, Voice } from "../generated/protocol";
import { SettingsProvider } from "../../settings/SettingsProvider";
import { designed } from "../../settings/settings";
import type { SeatFilms } from "../../table/seated";
import { VoicePanel } from "./VoicePanel";
import { blur } from "./blur";
import { canCaption, listen, prepare, type OnWords } from "./speech";
import { VoiceLine, type LineEvents } from "./line";

vi.mock("./line");
vi.mock("./blur");
vi.mock("./speech");

const people = [
  { id: 1, name: "Ana", seat: 0 },
  { id: 2, name: "Ben", seat: 1 },
];
const square = { mic: "square", square: [2], private: [], from_square: [2], from_private: [] };
const usual = { rules: { hold: false, cameras: false }, may: "talk" } as const;
const inSquare = { ...usual, people, route: square } as Voice;
const pack = { id: "werewolves" };

const line = {
  follow: vi.fn(),
  mute: vi.fn(),
  setLevels: vi.fn(),
  send: vi.fn(),
  sends: vi.fn((mic: string) => mic),
  close: vi.fn(),
};
const onReport = vi.fn();
const onFilms = vi.fn<(films: SeatFilms) => void>();
const opened = vi.spyOn(VoiceLine, "open");
let events: LineEvents;
let connection: RoomConnection;
const stopped = vi.fn();
const getUserMedia = vi.fn();

function Panel({ connection, narrator }: { connection: RoomConnection; narrator: boolean }) {
  const state = useSyncExternalStore(connection.subscribe, connection.state);
  return state.voice ? (
    <VoicePanel
      room="r"
      onReport={onReport}
      onFilms={onFilms}
      connection={connection}
      state={state}
      voice={state.voice}
      narrator={narrator}
      leads={narrator}
      names={["Ana", "Ben"]}
      game="werewolf"
    />
  ) : null;
}

/** A room that has voice, on the screen. */
function show({
  voice,
  narrator = false,
  motion = "full",
}: { voice?: Voice; narrator?: boolean; motion?: "full" | "calm" } = {}) {
  connection = new RoomConnection("r", { key: "k" });
  const shown = renderInApp(
    <SettingsProvider defaults={{ ...designed, motion }}>
      <Panel connection={connection} narrator={narrator} />
    </SettingsProvider>,
  );
  act(() => {
    latest().open();
    latest().say({ voice: voice ?? { ...usual, people: [] } });
    // Any message opens the room.
    latest().say({ lobby: { you: 1, narrator: { id: 0 }, players: [], least: 5, most: 15 } });
  });
  return shown;
}
/** What's said about where they're heard. It's announced too, elsewhere on the page. */
const place = () => screen.getByRole("region", { name: "Your voice" });
const say = (message: unknown) => act(() => latest().say(message));
const button = (name: string) => screen.getByRole("button", { name });
const asked = () => latest().sent.filter((m) => typeof m === "object" && m && "voice" in m);

/** Beside the rest of the tests, the first can take longer than the usual second. */
const slow = { timeout: 10_000 };

/** Joins, as far as being in voice with a route to follow. */
async function join(voice = inSquare) {
  await userEvent.click(button("Join voice"));
  await vi.waitFor(() => expect(asked()).toContainEqual({ voice: "join" }), slow);
  say({ "voice-pass": { url: "ws://voice", token: "t" } });
  say({ voice });
  await screen.findByRole("region", { name: "Your voice" }, slow);
  // The panel shows a moment before its line is told what to do.
  await vi.waitFor(() => expect(line.follow).toHaveBeenCalled(), slow);
}

describe("voice in a room", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    sessionStorage.clear();
    FakeSocket.all = [];
    vi.stubGlobal("WebSocket", FakeSocket);
    getUserMedia.mockResolvedValue({ getTracks: () => [{ stop: stopped }] });
    vi.stubGlobal("navigator", Object.assign(navigator, { mediaDevices: { getUserMedia } }));
    opened.mockImplementation((_pass, _microphone, heard) => {
      events = heard;
      return Promise.resolve(line as unknown as VoiceLine);
    });
  });
  afterEach(() => vi.unstubAllGlobals());

  it("is joined with one button, which keeps the focus and leaves too", async () => {
    show();
    expect(screen.getByText("Nobody is in voice now.")).toBeVisible();
    await join();
    expect(line.follow).toHaveBeenLastCalledWith(square);
    expect(place()).toHaveTextContent("You're talking to the whole table.");
    expect(button("Leave voice")).toHaveFocus();
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(button("Leave voice"));
    expect(asked().at(-1)).toEqual({ voice: "leave" });
    expect(line.close).toHaveBeenCalledOnce();
    expect(screen.queryByRole("region", { name: "Your voice" })).toBeNull();
  });

  it("says who's talking in words, and turns the microphone off", async () => {
    show();
    await join();
    act(() => events.onTalking([2]));
    const [ana, ben] = screen.getAllByRole("listitem");
    expect(ben).toHaveTextContent("Ben · talking");
    expect(ana).not.toHaveTextContent("talking");
    await userEvent.click(button("Turn microphone off"));
    expect(line.mute).toHaveBeenLastCalledWith(true);
    expect(place()).toHaveTextContent("Your microphone is off.");
    await userEvent.click(button("Turn microphone on"));
    expect(line.mute).toHaveBeenLastCalledWith(false);
  });

  it("turns one person down or off for this person alone, and remembers it", async () => {
    const { unmount } = show();
    say({ narrators: { you: 1, rules: false, people: [{ id: 0, name: "Nia" }] } });
    expect(screen.queryByLabelText("Volume of Ben")).toBeNull();
    await join();
    expect(screen.getByText("Ana (you)")).toBeVisible();
    expect(screen.queryByLabelText("Volume of Ana")).toBeNull();
    const before = asked().length;
    fireEvent.change(screen.getByLabelText("Volume of Ben"), { target: { value: "150" } });
    expect(line.setLevels).toHaveBeenLastCalledWith(
      { volumes: { 2: 1.5 }, muted: [], hidden: [] },
      0.2,
    );
    await userEvent.click(button("Mute Ben for you"));
    expect(line.setLevels).toHaveBeenLastCalledWith(
      { volumes: { 2: 1.5 }, muted: [2], hidden: [] },
      0.2,
    );
    expect(screen.getByText(/muted for you/)).toBeVisible();
    // Nobody is told.
    expect(asked()).toHaveLength(before);
    expect(await axeViolations(document.body)).toEqual([]);
    unmount();
    show({ voice: inSquare });
    expect(screen.getByText(/muted for you/)).toBeVisible();
  });

  it("starts a report about someone from their name", async () => {
    show({ voice: { ...usual, people: [...people, { id: 7, name: "Kai" }] } });
    await userEvent.click(button("Report Ben"));
    expect(onReport).toHaveBeenLastCalledWith({ seat: 1 });
    await userEvent.click(button("Report Kai"));
    expect(onReport).toHaveBeenLastCalledWith({ person: 7 });
  });

  it("can keep the microphone off but while a button or a key is held", async () => {
    show();
    await userEvent.click(screen.getByText("Voice settings"));
    await userEvent.selectOptions(screen.getByLabelText("When your microphone is on"), "hold");
    await userEvent.click(button("Choose a key"));
    await userEvent.keyboard("t");
    expect(screen.getByText(/^Hold T to talk/)).toBeVisible();
    await join();
    // Off from the first moment, before there's anywhere to be heard.
    expect(line.mute.mock.calls[0]).toEqual([true]);
    expect(line.mute.mock.invocationCallOrder[0]).toBeLessThan(
      line.follow.mock.invocationCallOrder[0] ?? 0,
    );
    // One keyboard throughout, so it knows what's held.
    const user = userEvent.setup();
    const hold = button("Hold to talk");
    hold.focus();
    await user.keyboard("{Enter>}");
    expect(line.mute).toHaveBeenLastCalledWith(false);
    expect(hold).toHaveTextContent("Let go to stop");
    await user.keyboard("{/Enter}");
    expect(line.mute).toHaveBeenLastCalledWith(true);
    await user.keyboard("{t>}");
    expect(line.mute).toHaveBeenLastCalledWith(false);
    // The page isn't told that the key was let go somewhere else.
    act(() => void window.dispatchEvent(new Event("blur")));
    expect(line.mute).toHaveBeenLastCalledWith(true);
    await user.keyboard("{/t}");
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("doesn't take a key that's being typed", async () => {
    localStorage.setItem(
      "hushfire.voice.v1",
      JSON.stringify({ hold: true, key: { code: "KeyT", label: "T" } }),
    );
    show();
    await join();
    const field = document.body.appendChild(document.createElement("textarea"));
    await userEvent.type(field, "t");
    expect(field).toHaveValue("t");
    expect(line.mute).not.toHaveBeenCalledWith(false);
    field.remove();
  });

  it("follows each change, and says where they're heard now", async () => {
    show();
    await join();
    const secret = { ...square, mic: "private", channel: pack };
    say({ voice: { ...usual, people, route: secret } });
    expect(line.follow).toHaveBeenLastCalledWith(secret);
    expect(place()).toHaveTextContent("You're talking in The pack. Only whoever");
    say({
      voice: { ...usual, people, route: { ...square, mic: "off", channel: pack, text_only: true } },
    });
    expect(place()).toHaveTextContent("The pack is only for writing");
    say({ voice: { ...usual, people, route: { ...square, mic: "off" } } });
    expect(place()).toHaveTextContent("Nobody can hear you now.");
  });

  it("lets only the Narrator choose where they talk", async () => {
    const channels: Partial<OpenChannel>[] = [
      { channel: { id: "square" }, write: true, read_by: "everyone" },
      { channel: pack, write: true, read_by: "members" },
    ];
    const chat = { channels, messages: [], muted: [], claims: [] };
    show({ narrator: true });
    say({ chat });
    await join();
    const where = screen.getByLabelText("Talk in");
    expect(where).toHaveTextContent("The whole tableThe pack");
    await userEvent.selectOptions(where, "The pack");
    expect(asked().at(-1)).toEqual({ voice: { go: { to: pack } } });
    say({ voice: { ...usual, people, route: { ...square, mic: "private", channel: pack } } });
    await userEvent.selectOptions(where, "The whole table");
    expect(asked().at(-1)).toEqual({ voice: { go: {} } });
  });

  it("lets the Narrator limit players for everyone, and let them back", async () => {
    const limits = [{ person: 5, name: "Eli", may: "nothing" as const }];
    show({ narrator: true, voice: { ...inSquare, limits } });
    say({ narrators: { you: 1, rules: false, people: [{ id: 1, name: "Ana" }] } });
    // Not themself.
    expect(screen.queryByLabelText(/What Ana can do/)).toBeNull();
    const ben = screen.getByLabelText("What Ben can do in voice, for everyone");
    expect(ben).toHaveDisplayValue("Can talk");
    await userEvent.selectOptions(ben, "Can only listen");
    expect(asked().at(-1)).toEqual({ voice: { let: { about: { person: 2 }, may: "listen" } } });
    await userEvent.click(button("Let Eli back"));
    expect(asked().at(-1)).toEqual({ voice: { let: { about: { person: 5 }, may: "talk" } } });
    await userEvent.click(screen.getByLabelText("Everyone holds a button to talk"));
    expect(asked().at(-1)).toEqual({ voice: { "set-rules": { hold: true, cameras: false } } });
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("has everyone hold to talk where the room does", async () => {
    const held = { ...inSquare, rules: { hold: true, cameras: false } };
    show({ voice: { ...usual, rules: held.rules, people: [] } });
    expect(screen.getByText(/^In this room everyone holds/)).toBeVisible();
    expect(screen.queryByLabelText("When your microphone is on")).toBeNull();
    expect(screen.queryByLabelText("Everyone holds a button to talk")).toBeNull();
    await join(held);
    expect(line.mute).toHaveBeenLastCalledWith(true);
    expect(button("Hold to talk")).toBeVisible();
  });

  it("tells someone they can only listen, or that they can't come in", async () => {
    show();
    await join();
    say({ voice: { ...inSquare, may: "listen", route: { ...square, mic: "off" } } });
    expect(place()).toHaveTextContent("you can only listen");
    act(() => events.onDropped(false));
    say({ voice: { ...usual, people: [], may: "nothing" } });
    expect(screen.getByText(/^Your voice has been taken away here/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Join voice" })).toBeNull();
  });

  it("lets the Narrator listen in a side room, where everyone was told they could", async () => {
    const rooms = { id: "side-rooms" };
    show({ narrator: true });
    say({
      chat: {
        channels: [{ channel: rooms, write: false, read_by: "side-room", overheard: true }],
        messages: [],
        muted: [],
      },
    });
    const side = { others: [], rooms: [{ number: 1, seats: [0, 1], door: "knock" }] };
    say({ "side-rooms": side });
    await join();
    expect(screen.queryByLabelText("Talk in")).toBeNull();
    say({ "side-rooms": { ...side, limits: { narrator_reads: true } } });
    const where = screen.getByLabelText("Talk in");
    await userEvent.selectOptions(where, "Listen to Ana and Ben");
    expect(asked().at(-1)).toEqual({ voice: { go: { to: { ...rooms, line: 0 } } } });
    // Whoever they chose may not be the first in it any more.
    const channel = { ...rooms, line: 1 };
    say({ voice: { ...usual, people, route: { ...square, mic: "off", channel } } });
    expect(place()).toHaveTextContent("You're listening to a private talk.");
    expect(where).toHaveDisplayValue("Listen to Ana and Ben");
  });

  it("sends whom they heard with a report, and not before", async () => {
    show();
    await join();
    act(() => events.onTalking([2]));
    expect(JSON.stringify(latest().sent)).not.toContain("heard");
    act(() => void connection.report({ person: 2 }, "abuse", ""));
    const heard = [{ person: 2, from: 0, to: 0 }];
    expect(latest().sent.at(-1)).toMatchObject({ report: { about: { person: 2 }, heard } });
  });

  it("offers a player nowhere to go", async () => {
    show();
    say({
      chat: {
        channels: [{ channel: pack, write: true, read_by: "members" }],
        messages: [],
        muted: [],
      },
    });
    await join();
    expect(screen.queryByLabelText("Talk in")).toBeNull();
  });

  it("says so when there's no microphone, and asks nothing of the room", async () => {
    getUserMedia.mockRejectedValue(new DOMException("no", "NotAllowedError"));
    show();
    await userEvent.click(button("Join voice"));
    expect(await screen.findByText(/didn't let us use a microphone/)).toBeVisible();
    expect(asked()).toEqual([]);
    expect(button("Join voice")).toHaveFocus();
  });

  it("lets go of the microphone when the room refuses", async () => {
    show();
    await userEvent.click(button("Join voice"));
    await vi.waitFor(() => expect(asked()).toHaveLength(1));
    say({ "voice-refused": { reason: "not-allowed" } });
    expect(await screen.findByText(/You can't use voice here/)).toBeVisible();
    expect(stopped).toHaveBeenCalledOnce();
  });

  it("can be given up on while joining, and the microphone goes off", async () => {
    show();
    await userEvent.click(button("Join voice"));
    await vi.waitFor(() => expect(asked()).toHaveLength(1));
    await userEvent.click(button("Stop joining"));
    say({ "voice-pass": { url: "ws://voice", token: "t" } });
    await vi.waitFor(() => expect(stopped).toHaveBeenCalledOnce());
    expect(opened).not.toHaveBeenCalled();
    expect(asked().at(-1)).toEqual({ voice: "leave" });
  });

  it("leaves the room's list alone when their other device took over", async () => {
    show();
    await join();
    act(() => events.onDropped(true));
    expect(screen.getByText(/joined voice on another device/)).toBeVisible();
    expect(asked()).toEqual([{ voice: "join" }]);
  });

  it("asks to be let in again when the server has forgotten them, and keeps the line", async () => {
    show();
    await join();
    say({ voice: { ...usual, people: [] } });
    await vi.waitFor(() => expect(asked()).toEqual([{ voice: "join" }, { voice: "join" }]));
    say({ "voice-pass": { url: "ws://voice", token: "t" } });
    say({ voice: inSquare });
    expect(opened).toHaveBeenCalledOnce();
    expect(line.close).not.toHaveBeenCalled();
  });

  describe("with cameras", () => {
    const rules = { hold: false, cameras: true };
    const seen = (on: number[], change: Partial<Voice> = {}): Voice => ({
      ...inSquare,
      rules,
      cameras: { on },
      ...change,
    });
    const picture = { stop: vi.fn() };
    const unsend = vi.fn();
    const you = { narrators: { you: 1, rules: false, people: [{ id: 0, name: "Nia" }] } };
    const mine = { ...square, camera: "square" } as NonNullable<Voice["route"]>;

    beforeEach(() => {
      line.send.mockReturnValue(unsend);
      getUserMedia.mockImplementation(() =>
        Promise.resolve({
          getTracks: () => [picture],
          getVideoTracks: () => [picture],
        }),
      );
    });

    it("lets whoever leads the room allow them, where the safety settings do", async () => {
      show({ narrator: true, voice: inSquare });
      expect(screen.queryByLabelText("People can have their cameras on")).toBeNull();
      say({ voice: { ...inSquare, cameras: { on: [] } } });
      await userEvent.click(screen.getByLabelText("People can have their cameras on"));
      expect(asked().at(-1)).toEqual({ voice: { "set-rules": rules } });
      expect(screen.queryByRole("region", { name: "Cameras" })).toBeNull();
    });

    it("turns theirs on once the browser and the server say so, and its light off at night", async () => {
      show();
      say(you);
      await join(seen([]));
      expect(screen.getByText("Nobody's camera is on.")).toBeVisible();
      expect(line.send).not.toHaveBeenCalled();
      await userEvent.click(button("Turn camera on"));
      await vi.waitFor(() => expect(asked().at(-1)).toEqual({ voice: { camera: { on: true } } }));
      // Off again until the server says it sends.
      expect(picture.stop).toHaveBeenCalledOnce();
      say({ voice: seen([1], { route: mine }) });
      await vi.waitFor(() => expect(line.send).toHaveBeenCalledWith(picture));
      expect(button("Turn camera off")).toBeVisible();
      expect(await axeViolations(document.body)).toEqual([]);

      say({ voice: seen([1], { cameras: { on: [1], asleep: true } }) });
      expect(unsend).toHaveBeenCalledOnce();
      expect(picture.stop).toHaveBeenCalledTimes(2);
      expect(screen.getByText(/^Cameras are asleep/)).toBeVisible();
      // And on again at dawn, without them asking.
      say({ voice: seen([1], { route: mine }) });
      await vi.waitFor(() => expect(line.send).toHaveBeenCalledTimes(2));
      await userEvent.click(button("Turn camera off"));
      expect(asked().at(-1)).toEqual({ voice: { camera: { on: false } } });
    });

    it("shows whoever signs first and large, whatever the others may do", async () => {
      show({ narrator: true });
      say(you);
      const signing = { rules: usual.rules, cameras: { on: [1, 2], signs: [2] } };
      await join({ ...inSquare, ...signing });
      const [first, second] = within(screen.getByRole("list", { name: "Cameras that are on" }))
        .getAllByRole("listitem")
        .map((tile) => [tile.textContent, tile.classList.contains("voice__tile--large")]);
      expect(first).toEqual([expect.stringContaining("Ben · signing"), true]);
      expect(second?.[1]).toBe(false);
      expect(screen.queryByRole("button", { name: /^Turn camera/ })).toBeNull();
      expect(await axeViolations(document.body)).toEqual([]);

      act(() => events.onPictures([{ person: 2, play: () => () => {} }]));
      await userEvent.click(button("Make smaller: Ben"));
      expect(button("Make larger: Ben")).toHaveFocus();
      await userEvent.click(button("Stop Ben signing on camera"));
      expect(asked().at(-1)).toEqual({ voice: { sign: { about: { person: 2 }, on: false } } });
      await userEvent.click(button("Let Ana sign on camera"));
      expect(asked().at(-1)).toEqual({ voice: { sign: { about: { person: 1 }, on: true } } });
    });

    it("are let into side rooms alone by whoever leads, and then anyone can turn theirs on", async () => {
      show({ narrator: true });
      say(you);
      const none = { ...inSquare, cameras: { on: [] } };
      await join(none);
      expect(screen.queryByRole("button", { name: "Turn camera on" })).toBeNull();
      await userEvent.click(
        screen.getByLabelText("People in a side room can see each other's cameras"),
      );
      const rules = { ...usual.rules, side_cameras: true };
      expect(asked().at(-1)).toEqual({ voice: { "set-rules": rules } });
      say({ voice: { ...none, rules } });
      expect(button("Turn camera on")).toBeVisible();
    });

    it("can be turned on by someone who signs, and by nobody else", async () => {
      show();
      say(you);
      const seenBy = (signs: number[]) => ({ ...inSquare, cameras: { on: [], signs } });
      await join(seenBy([2]));
      expect(screen.queryByRole("button", { name: "Turn camera on" })).toBeNull();
      expect(screen.queryByRole("button", { name: /sign on camera/ })).toBeNull();
      say({ voice: seenBy([1]) });
      expect(button("Turn camera on")).toBeVisible();
    });

    it("says so when there's no camera, and tells the room nothing", async () => {
      show();
      say(you);
      await join(seen([]));
      const before = asked().length;
      getUserMedia.mockRejectedValue(new DOMException("no", "NotAllowedError"));
      await userEvent.click(button("Turn camera on"));
      expect(await screen.findByText(/didn't let us use a camera/)).toBeVisible();
      expect(asked()).toHaveLength(before);
    });

    it("is blurred before anyone's sent it, or not sent", async () => {
      const track = { stop: vi.fn() };
      const stopBlur = vi.fn();
      vi.mocked(blur).mockResolvedValue({
        stream: { getVideoTracks: () => [track] } as unknown as MediaStream,
        stop: stopBlur,
      });
      show();
      say(you);
      await join(seen([]));
      await userEvent.click(screen.getByLabelText("Blur what's behind me"));
      say({ voice: seen([1], { route: mine }) });
      await vi.waitFor(() => expect(line.send).toHaveBeenCalledWith(track));
      expect(line.send).toHaveBeenCalledOnce();

      // It gives up: the camera goes off, and they're told why.
      act(() => vi.mocked(blur).mock.lastCall?.[1]());
      expect(asked().at(-1)).toEqual({ voice: { camera: { on: false } } });
      expect(screen.getByText(/^We couldn't blur what's behind you/)).toBeVisible();
      say({ voice: seen([]) });
      expect(stopBlur).toHaveBeenCalledOnce();
      expect(picture.stop).toHaveBeenCalledOnce();

      vi.mocked(blur).mockRejectedValue(new Error("offline"));
      say({ voice: seen([1], { route: mine }) });
      await vi.waitFor(() => expect(picture.stop).toHaveBeenCalledTimes(2));
      expect(line.send).toHaveBeenCalledOnce();
      expect(await axeViolations(document.body)).toEqual([]);
    });

    it("shows the others', larger or not at all as this person likes", async () => {
      show();
      say(you);
      await join(seen([2]));
      const gone = vi.fn();
      const play = vi.fn(() => gone);
      act(() => events.onPictures([{ person: 2, play }]));
      expect(play).toHaveBeenCalledOnce();
      await userEvent.click(button("Make larger: Ben"));
      expect(button("Make smaller: Ben")).toHaveFocus();
      expect(await axeViolations(document.body)).toEqual([]);
      const before = asked().length;
      await userEvent.click(button("Hide Ben's camera for you"));
      expect(gone).toHaveBeenCalledOnce();
      expect(line.setLevels).toHaveBeenLastCalledWith({ volumes: {}, muted: [], hidden: [2] }, 0.2);
      expect(screen.getByText("You've hidden this camera")).toBeVisible();
      await userEvent.click(button("Show Ben's camera again"));
      expect(play).toHaveBeenCalledTimes(2);
      expect(asked()).toHaveLength(before);
    });
  });

  it("says where a setup has no cameras or pauses them, and offers none there", () => {
    show({ narrator: true, voice: inSquare });
    const setup = { not_in_square: true, paused_for_private_talk: true };
    say({
      voice: { ...inSquare, rules: { hold: false, cameras: true }, cameras: { on: [] }, setup },
    });
    expect(screen.getByText("This setup has no cameras at the table.")).toBeVisible();
    expect(screen.getByText(/^Every camera pauses while the/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Turn camera on" })).toBeNull();
    expect(screen.queryByLabelText("People can have their cameras on")).toBeNull();
    expect(screen.getByLabelText(/^People in a side room can see/)).toBeVisible();
  });

  describe("cameras in people's seats", () => {
    const cameras = { on: [2] };
    const voice = { ...inSquare, rules: { hold: false, cameras: true }, cameras };
    const seats = () => [...(onFilms.mock.lastCall?.[0].keys() ?? [])];
    const see = () => act(() => events.onPictures([{ person: 2, play: () => () => {} }]));

    it("are only the ones this person sees now", async () => {
      show();
      await join(voice);
      expect(seats()).toEqual([]);
      see();
      expect(seats()).toEqual([1]);
      await userEvent.click(button("Hide Ben's camera for you"));
      expect(seats()).toEqual([]);
      await userEvent.click(button("Show Ben's camera again"));
      expect(seats()).toEqual([1]);
      say({ voice: { ...voice, cameras: { on: [2], asleep: true } } });
      expect(seats()).toEqual([]);
      say({ voice });
      expect(seats()).toEqual([1]);
      await userEvent.click(button("Leave voice"));
      expect(seats()).toEqual([]);
    });

    it("can be turned off, and are off from the start for someone who has less move", async () => {
      const first = show();
      await join(voice);
      see();
      await userEvent.click(screen.getByLabelText("Show cameras in people's seats too"));
      expect(seats()).toEqual([]);
      first.unmount();

      localStorage.clear();
      show({ motion: "calm" });
      await join(voice);
      see();
      expect(screen.getByLabelText("Show cameras in people's seats too")).not.toBeChecked();
      expect(seats()).toEqual([]);
    });
  });

  it("can be joined without a microphone, which isn't asked for", async () => {
    show();
    await userEvent.click(screen.getByLabelText("Join without a microphone"));
    expect(await axeViolations(document.body)).toEqual([]);
    await join();
    expect(getUserMedia).not.toHaveBeenCalled();
    expect(opened.mock.lastCall?.[1]).toBeUndefined();
    expect(place()).toHaveTextContent("You joined without a microphone, so nobody can hear you.");
    expect(screen.queryByRole("button", { name: /^Turn microphone/ })).toBeNull();
    expect(button("Leave voice")).toHaveFocus();
  });

  it("hangs up when they leave the room", async () => {
    const { unmount } = show();
    await join();
    unmount();
    expect(line.close).toHaveBeenCalledOnce();
  });

  describe("captions", () => {
    const told = () =>
      asked().flatMap((m) => {
        const { voice } = m as { voice: { captions?: unknown } };
        return typeof voice === "object" && voice.captions ? [voice.captions] : [];
      });
    const box = (name: string) => screen.getByRole("checkbox", { name });
    let hears: OnWords | undefined;
    const stops = vi.fn();
    beforeEach(() => {
      hears = undefined;
      vi.mocked(canCaption).mockReturnValue(true);
      vi.mocked(prepare).mockResolvedValue(true);
      vi.mocked(listen).mockImplementation((_track, onWords) => {
        hears = onWords;
        return stops;
      });
    });
    const inPrivate = {
      ...usual,
      people,
      route: { ...square, mic: "private", private: [2], channel: pack },
    } as Voice;

    it("are made only once someone chooses it, and of what they send alone", async () => {
      show();
      await join();
      expect(listen).not.toHaveBeenCalled();
      await userEvent.click(box("Have what I say captioned"));
      await vi.waitFor(() => expect(listen).toHaveBeenCalledOnce());
      expect(listen).toHaveBeenLastCalledWith("square", expect.anything(), expect.anything());
      expect(told()).toEqual([{ make: true }]);
      expect(screen.getByText("What you say is being captioned.")).toBeVisible();
      act(() => hears?.("Hello all", true));
      expect(told().at(-1)).toEqual({
        say: { phrase: 1, words: "Hello all", over: true, mic: "square", to: [2] },
      });
      expect(await axeViolations(document.body)).toEqual([]);

      // Going to talk in private starts afresh, so nothing said there can go to the table.
      say({ voice: inPrivate });
      expect(stops).toHaveBeenCalledOnce();
      expect(listen).toHaveBeenLastCalledWith("private", expect.anything(), expect.anything());
      act(() => hears?.("Quietly", true));
      expect(told().at(-1)).toMatchObject({ say: { mic: "private", to: [2] } });
      say({ voice: { ...inPrivate, route: { ...square, mic: "off" } } });
      expect(stops).toHaveBeenCalledTimes(2);

      await userEvent.click(box("Have what I say captioned"));
      expect(told().at(-1)).toEqual({ make: false });
    });

    it("say so when the browser can't make them", async () => {
      vi.mocked(prepare).mockResolvedValue(false);
      show();
      await join();
      await userEvent.click(box("Have what I say captioned"));
      expect(await screen.findByText(/can't caption your voice on this device now/)).toBeVisible();
      expect(told()).toEqual([]);
    });

    it("are read by whoever asks, and nobody else is told", async () => {
      vi.mocked(canCaption).mockReturnValue(false);
      show();
      await join();
      expect(screen.getByText(/You can still read other people's captions/)).toBeVisible();
      await userEvent.click(box("Show me captions of what people say"));
      expect(told()).toEqual([{ read: true }]);
      expect(screen.getByText("Nobody else here makes captions yet.")).toBeVisible();
      say({ narrators: { you: 1, rules: false, people: [{ id: 0, name: "Nia" }] } });
      say({ voice: { ...inSquare, captions: { made_by: [2] } } });
      expect(screen.getByText(/^You'll get captions of Ben\./)).toBeVisible();
      say({ caption: { person: 2, phrase: 1, words: "I saw" } });
      expect(screen.getByRole("list", { name: "Being said now" })).toHaveTextContent("Ben: I saw");
      // Everyone else already makes them, so there's nobody to ask.
      expect(screen.queryByRole("button", { name: "Ask everyone for captions" })).toBeNull();
      expect(screen.queryByText(/^Everyone is told that someone/)).toBeNull();
      const proof = { at: 1, mark: "m" };
      say({ caption: { person: 2, phrase: 1, words: "I saw nothing.", private: true, proof } });
      const log = screen.getByRole("log", { name: "Captions" });
      expect(log).toHaveTextContent("Ben, in private: I saw nothing.");
      expect(await axeViolations(document.body)).toEqual([]);
      await userEvent.click(box("Large captions"));
      expect(log.parentElement).toHaveClass("captions--large");
      // Muting someone mutes their captions too.
      await userEvent.click(button("Mute Ben for you"));
      expect(log).not.toHaveTextContent("Ben");
    });

    it("can be asked for without saying who asks", async () => {
      show();
      await join();
      expect(screen.queryByRole("button", { name: "Ask everyone for captions" })).toBeNull();
      say({ voice: { ...inSquare, captions: { made_by: [], wished: true } } });
      expect(screen.getByText(/^Someone here would like captions\./)).toBeVisible();
      await userEvent.click(box("Show me captions of what people say"));
      await userEvent.click(button("Ask everyone for captions"));
      expect(told().at(-1)).toBe("wish");
    });
  });
});
