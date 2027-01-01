import { axeViolations } from "@hushfire/ui/testing";
import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useEffect, useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import type { Lobby, LobbyPerson, Lock, RoomRequest } from "./generated/protocol";
import { LobbyScreen } from "./LobbyScreen";

vi.mock("../game/texts", async (importOriginal) => {
  const { withFrench } = await import("../test/language");
  return withFrench(await importOriginal());
});

const room = "0123456789abcdef0123456789abcdef";

const people = (count: number): LobbyPerson[] =>
  Array.from({ length: count }, (_, at) => ({ id: at + 1, name: `P${at + 1}`, connected: true }));

const lobby = (fields: Partial<Lobby>): Lobby => ({
  you: 0,
  narrator: { id: 0, name: "Nia", connected: true },
  players: people(1),
  least: 5,
  most: 15,
  game: "werewolf",
  audience: "mixed",
  ...fields,
});

const link = () => screen.getByLabelText("Invite link");

const show = (shown: Lobby, language = "en", locked?: Lock) => {
  const ask = vi.fn<(request: RoomRequest) => void>();
  const onReport = vi.fn<(person: number) => void>();
  const { container, unmount } = renderInApp(
    <LobbyScreen
      room={room}
      lobby={shown}
      ask={ask}
      notice={null}
      locked={locked}
      onReport={onReport}
    />,
    language,
  );
  return { ask, onReport, container, unmount };
};

describe("the lobby", () => {
  it("says which space it's in, and who its link is for", () => {
    show(lobby({ place: { name: "Night Owls", group: false, listed: false } }));
    expect(screen.getByText("It's in Night Owls, and only people there can join.")).toBeVisible();
    expect(link()).toHaveAccessibleDescription("Only people in Night Owls can use this link.");
  });

  it("doesn't start for someone learning until someone who can run games helps", async () => {
    const waiting = lobby({ players: people(5), needs_another: true });
    const { ask, container } = show(waiting);
    expect(screen.getByText(/^You're learning to run games here\./)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/^You can't start yet\./);
    expect(ask).not.toHaveBeenCalled();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("lets whoever leads shuffle the seats, or have players choose their own", async () => {
    const { ask, container } = show(lobby({ players: people(5) }));
    await userEvent.click(screen.getByRole("button", { name: "Shuffle the seats" }));
    expect(ask).toHaveBeenLastCalledWith("shuffle");
    await userEvent.click(screen.getByLabelText("Let players choose where they sit"));
    expect(ask).toHaveBeenLastCalledWith({ "choose-seats": { on: true } });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("lets a player move themself and nobody else, only where they may choose", async () => {
    const players = people(3);
    const you = players[1]?.id ?? 0;
    const first = show(lobby({ players, you }));
    expect(screen.queryByRole("button", { name: /^Move/ })).toBeNull();
    first.unmount();
    const { ask } = show(lobby({ players, you, choose_seats: true }));
    expect(screen.getByText(/^You can move yourself round the table/)).toBeVisible();
    const moves = screen.getAllByRole("button", { name: /^Move/ });
    expect(moves).toHaveLength(2);
    await userEvent.click(moves[0] as HTMLElement);
    expect(ask).toHaveBeenCalledExactlyOnceWith({ move: { person: you, to: 0 } });
    expect(screen.queryByRole("button", { name: "Shuffle the seats" })).toBeNull();
  });

  it("has no link to send to a room for people who were put together", () => {
    show(lobby({ entry: "matched" }));
    expect(screen.getByText(/^You were put together to play/)).toBeVisible();
    expect(screen.queryByLabelText(/link/i)).toBeNull();
  });

  it("has no link to send for a listed game, since only those with a chair can come in", () => {
    show(lobby({ place: { name: "Night Owls", group: false, listed: true } }));
    expect(
      screen.getByText(/^It's a listed game in Night Owls, and only people with/),
    ).toBeVisible();
    expect(screen.queryByLabelText("Invite link")).toBeNull();
  });

  it("keeps those standing by apart, and only whoever runs the game gives them a chair", async () => {
    const standby = [{ id: 9, name: "Bo", connected: true }];
    const { ask, onReport, container } = show(lobby({ players: people(5), standby }));
    expect(screen.getByRole("heading", { name: "5 players" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Standing by" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Give Bo a chair" }));
    expect(ask).toHaveBeenCalledExactlyOnceWith({ "stand-in": { person: 9 } });
    await userEvent.click(screen.getByRole("button", { name: /Report Bo/ }));
    expect(onReport).toHaveBeenCalledExactlyOnceWith(9);
  });

  it("says so to someone standing by", () => {
    show(lobby({ you: 9, standby: [{ id: 9, name: "Bo", connected: true }] }));
    expect(screen.getByText("They get a chair if someone doesn't turn up.")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Give Bo a chair" })).toBeNull();
  });

  it("lets a player choose privately what they'd rather be dealt", async () => {
    const wish = { avoids: ["werewolves"] };
    const { ask } = show(lobby({ you: 1, wish }));
    await userEvent.click(screen.getByText("What would you rather be dealt?"));
    expect(screen.getByText(/The Narrator is told only if/)).toBeVisible();
    expect(screen.getByRole("checkbox", { name: "Rather not: The werewolves" })).toBeChecked();
    screen.getByRole("checkbox", { name: "Something simple" }).focus();
    await userEvent.keyboard(" ");
    expect(ask).toHaveBeenCalledExactlyOnceWith({ wish: { simple: true, avoids: ["werewolves"] } });
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("offers no such choice to whoever runs the game, and isn't told anyone else's", () => {
    show(lobby({}));
    expect(screen.queryByText("What would you rather be dealt?")).toBeNull();
  });

  it("won't start with more players than the game takes", async () => {
    const { ask } = show(lobby({ players: people(16) }));
    await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
    expect(screen.getByRole("alert")).toHaveTextContent("This game takes at most 15 players.");
    expect(ask).not.toHaveBeenCalled();
  });

  it("says which game the room plays", () => {
    show(lobby({ game: "low-tide", least: 5, most: 10 }));
    expect(screen.getByText("The game: Low Tide.")).toBeVisible();
    expect(screen.getByText(/takes 5 to 10/)).toBeVisible();
  });

  it("shows the picture each person came in with", async () => {
    const [one, two, three] = people(3) as [LobbyPerson, LobbyPerson, LobbyPerson];
    const { container } = show(
      lobby({ players: [{ ...one, picture: "kite" }, two, { ...three, photo: "p3" }] }),
    );
    const pictures = [...container.querySelectorAll("[data-picture]")];
    expect(pictures.map((p) => p.getAttribute("data-picture"))).toEqual(["kite", "made", "photo"]);
    expect(container.querySelector("img")).toHaveAttribute("src", "/api/photos/p3");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("names the game in the instance's language, accessibly", async () => {
    const { container } = show(lobby({ game: "werewolf" }), "fr");
    expect(screen.getByText("The game: Loup-garou du village.")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("a name a moderator took", () => {
  it("isn't left for a screen reader to find, and the new one is said", async () => {
    const [first, second] = people(2) as [LobbyPerson, LobbyPerson];
    let tell: (players: LobbyPerson[]) => void = () => undefined;
    function Told() {
      const [players, setPlayers] = useState([first]);
      useEffect(() => void (tell = setPlayers), []);
      const others = { ask: vi.fn(), notice: null, locked: undefined, onReport: vi.fn() };
      return <LobbyScreen room={room} lobby={lobby({ players })} {...others} />;
    }
    const { container } = renderInApp(<Told />);
    act(() => tell([first, second]));
    expect(screen.getByText("P2 joined.")).toBeInTheDocument();
    act(() => tell([first, { ...second, name: "#2" }]));
    expect(screen.getByText("Someone here is called #2 now.")).toBeInTheDocument();
    expect(container).not.toHaveTextContent("P2");
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("reporting from the lobby", () => {
  it("has a button by everyone's name but your own", async () => {
    const { onReport, container } = show(lobby({ you: 1, players: people(3) }));
    expect(screen.queryByRole("button", { name: "Report P1" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Report P2" }));
    expect(onReport).toHaveBeenCalledExactlyOnceWith(2);
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("filling seats with simulated players", () => {
  it("lets the Narrator of a development build fill the seats a game needs, accessibly", async () => {
    const { ask, container } = show(lobby({ fill: true }));
    expect(screen.getByRole("heading", { name: "Try it alone" })).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Add 4 simulated players" }));
    expect(ask).toHaveBeenCalledWith({ fill: { players: 4 } });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("adds one at a time once there are enough to play", async () => {
    const { ask } = show(lobby({ fill: true, players: people(6) }));
    await userEvent.click(screen.getByRole("button", { name: "Add 1 simulated player" }));
    expect(ask).toHaveBeenCalledWith({ fill: { players: 1 } });
  });

  it("says so when every seat is taken, and asks for nothing", async () => {
    const { ask } = show(lobby({ fill: true, players: people(15) }));
    const add = screen.getByRole("button", { name: "Add 1 simulated player" });
    expect(add).toHaveAttribute("aria-disabled", "true");
    expect(add).toHaveAccessibleDescription("Every seat is taken.");
    await userEvent.click(add);
    expect(ask).not.toHaveBeenCalled();
  });

  it("isn't offered anywhere else, or to players", () => {
    show(lobby({}));
    expect(screen.queryByRole("heading", { name: "Try it alone" })).toBeNull();
    show(lobby({ you: 1, fill: false }));
    expect(screen.queryByText(/simulated/)).toBeNull();
  });
});

describe("locking the room", () => {
  it("is the Narrator's to do and undo", async () => {
    const { ask, container } = show(lobby({}));
    await userEvent.click(screen.getByRole("button", { name: "Lock the room" }));
    expect(ask).toHaveBeenLastCalledWith({ lock: { locked: true } });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("can be undone by the Narrator only if it's their own", async () => {
    const { ask } = show(lobby({}), "en", "narrator");
    await userEvent.click(screen.getByRole("button", { name: "Unlock the room" }));
    expect(ask).toHaveBeenLastCalledWith({ lock: { locked: false } });
  });

  it.each([
    ["a moderator locked it", lobby({}), "moderator" as const],
    ["they're a player", lobby({ you: 1 }), undefined],
  ])("isn't offered when %s", (_, shown, locked) => {
    show(shown, "en", locked);
    expect(screen.queryByRole("button", { name: /lock the room/ })).toBeNull();
  });
});
