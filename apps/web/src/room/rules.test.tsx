import type { Prompt, Table } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { AskPause } from "./AskPause";
import type { Lobby } from "./generated/protocol";
import { HostPanel } from "./HostPanel";
import { LobbyScreen } from "./LobbyScreen";
import { RunByChoice } from "./RunByChoice";

const button = (name: string) => screen.getByRole("button", { name });

describe("who runs a new room's games", () => {
  it("asks only where the game can be played either way", async () => {
    const onChange = vi.fn();
    const { rerender } = renderInApp(
      <RunByChoice narrator="optional" rules={false} onChange={onChange} />,
    );
    const rules = screen.getByRole("radio", { name: "The rules do, and I play" });
    expect(rules).not.toBeChecked();
    expect(rules).toHaveAccessibleDescription(/see only your own secrets/);
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(rules);
    expect(onChange).toHaveBeenCalledExactlyOnceWith(true);
    rerender(<div />);

    renderInApp(<RunByChoice narrator="needed" rules={false} onChange={onChange} />);
    expect(screen.queryByRole("radio")).toBeNull();
    expect(screen.getByText(/^You're the Narrator/)).toBeVisible();
  });
});

const hal = { id: 0, name: "Hal", connected: true };
const ana = { id: 1, name: "Ana", connected: true };

const showLobby = (fields: Partial<Lobby>) => {
  const ask = vi.fn();
  const lobby: Lobby = {
    you: 0,
    narrator: hal,
    players: [hal, ana],
    least: 5,
    most: 15,
    game: "werewolf",
    audience: "mixed",
    rules: true,
    ...fields,
  };
  renderInApp(<LobbyScreen room="r" lobby={lobby} ask={ask} notice={null} onReport={vi.fn()} />);
  return ask;
};

describe("a lobby with rule changes", () => {
  it("tells everyone what each one does, and says nothing with none", async () => {
    showLobby({ you: 1, modifiers: ["secret-ballots"] });
    const changes = screen.getByRole("region", { name: "Rule changes" });
    expect(changes).toHaveTextContent(/^Rule changesSecret ballots.*never who cast them/);
    expect(await axeViolations(document.body)).toEqual([]);
    cleanup();
    showLobby({});
    expect(screen.queryByRole("region", { name: "Rule changes" })).toBeNull();
  });
});

describe("a lobby whose setup is changed", () => {
  it("tells everyone what's changed, and says nothing of a pack's own", async () => {
    const changes = {
      players: { min: 5, max: 8 },
      without: ["seer"],
      copies: { protector: 2 },
      counts: { "7": { village: 6, werewolves: 1 } },
    };
    showLobby({ you: 1, changes });
    const told = screen.getByRole("region", { name: "What's changed in this setup" });
    expect(
      within(told)
        .getAllByRole("listitem")
        .map((li) => li.textContent),
    ).toEqual([
      "For 5 to 8 players",
      "Left out: Seer",
      "Protector: at most 2",
      "With 7 players: The village 6 and The werewolves 1",
    ]);
    expect(await axeViolations(document.body)).toEqual([]);
    cleanup();
    showLobby({ you: 1 });
    expect(screen.queryByRole("region", { name: /changed in this setup/ })).toBeNull();
  });
});

describe("a lobby that spreads teams around", () => {
  it("tells everyone, and other lobbies say nothing of it", async () => {
    showLobby({ you: 1, spread_teams: true });
    expect(screen.getByText(/^Teams are spread around here/)).toBeVisible();
    expect(await axeViolations(document.body)).toEqual([]);
    cleanup();
    showLobby({ you: 1 });
    expect(screen.queryByText(/spread around/)).toBeNull();
  });
});

describe("the lobby of a room whose games count in a league", () => {
  it("tells everyone before they play, and other lobbies say nothing of it", () => {
    showLobby({ you: 1, league: "Winter nights" });
    expect(screen.getByText(/^Games here count in Winter nights/)).toBeVisible();
    cleanup();
    showLobby({ you: 1 });
    expect(screen.queryByText(/Games here count/)).toBeNull();
  });
});

describe("the lobby of a room in a space whose members can look back on its games", () => {
  it("tells everyone before they play, and other lobbies say nothing of it", () => {
    showLobby({ you: 1, recaps: "members" });
    expect(screen.getByText(/can see how games here went, once they're over/)).toBeVisible();
    cleanup();
    showLobby({ you: 1, recaps: "players" });
    expect(screen.queryByText(/can see how games here went/)).toBeNull();
  });

  it("says when they can be shared with anyone", () => {
    showLobby({ you: 1, recaps: "anyone" });
    expect(screen.getByText(/share it with a link that anyone can open/)).toBeVisible();
  });
});

describe("a lobby without some aids", () => {
  it("tells everyone which, before they play", () => {
    showLobby({ you: 1, without: ["notes"] });
    expect(screen.getByText("The app has no notes in this room.")).toBeVisible();
    expect(screen.queryByText(/doesn't list who claims/)).toBeNull();
  });
});

describe("the lobby of a room the rules run", () => {
  it("has the host among the players, who can leave but not be removed", async () => {
    const ask = showLobby({});
    expect(screen.getByText(/^You're the host, and you play too/)).toBeVisible();
    expect(screen.queryByText(/without the Narrator/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Remove Hal" })).toBeNull();
    expect(button("Remove Ana")).toBeVisible();
    await userEvent.click(button("Move Hal down"));
    expect(ask).toHaveBeenLastCalledWith({ move: { person: 0, to: 1 } });
    await userEvent.click(button("Leave the room"));
    expect(ask).toHaveBeenLastCalledWith("leave");
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("offers a host on their own no way to leave but closing it", () => {
    showLobby({ players: [hal] });
    expect(screen.queryByRole("button", { name: "Leave the room" })).toBeNull();
  });

  it("tells a player who hosts", () => {
    showLobby({ you: 1 });
    expect(screen.getByText(/^Hal is the host/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Start the game" })).toBeNull();
  });
});

function showHost(props: Partial<ComponentProps<typeof HostPanel>>) {
  const calls = {
    act: vi.fn(),
    onReplace: vi.fn(),
    onHandOver: vi.fn().mockResolvedValue("not-here"),
    onLobby: vi.fn(),
  };
  renderInApp(
    <HostPanel
      playing
      timed={false}
      gone={[]}
      players={[]}
      waiting={[]}
      others={[]}
      names={[]}
      {...calls}
      {...props}
    />,
  );
  return calls;
}

describe("the host's controls", () => {
  it("give someone who's gone a replacement, or take them out", async () => {
    const { act, onReplace } = showHost({
      gone: [{ seat: 3, name: "Dee" }],
      waiting: [{ id: 6, name: "Gus", connected: true }],
    });
    const who = screen.getByRole("combobox", { name: "Someone to play instead of Dee" });
    expect(who).toHaveAccessibleDescription("They'll see everything Dee has been told.");
    await userEvent.selectOptions(who, "Gus");
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(button("Give Gus the seat of Dee"));
    expect(onReplace).toHaveBeenCalledExactlyOnceWith(6, 3);
    await userEvent.click(button("Take Dee out of the game"));
    expect(act).toHaveBeenCalledExactlyOnceWith({ leave: { seat: 3 } });
  });

  it("close the vote only once they're sure", async () => {
    const close: Prompt = {
      id: "close-vote-1",
      label: "close-vote",
      wording: { key: "close-vote", details: {} },
      kind: "acknowledge",
      canChange: false,
      standing: "offered",
    };
    const { act } = showHost({ prompts: [close], game: "werewolf" });
    await userEvent.click(await screen.findByRole("button", { name: "Close the vote" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Nobody can undo this. Go ahead?");
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(button("No, not yet"));
    expect(screen.getByRole("group", { name: "The voting" })).toHaveFocus();
    expect(act).not.toHaveBeenCalled();
    await userEvent.click(button("Close the vote"));
    await userEvent.click(button("Yes: Close the vote"));
    expect(act).toHaveBeenCalledExactlyOnceWith({
      answer: { prompt: "close-vote-1", answer: "acknowledge" },
    });
    expect(screen.getByRole("heading", { name: "You're hosting" })).toHaveFocus();
  });

  it("give the day longer only while it's timed", async () => {
    const { act } = showHost({ timed: true });
    await userEvent.click(button("Give the day another minute"));
    expect(act).toHaveBeenCalledExactlyOnceWith("more-time");
  });

  it("end the game only once they're sure", async () => {
    const { onLobby } = showHost({});
    await userEvent.click(button("End the game early"));
    expect(screen.getByRole("alert")).toHaveTextContent("End the game for everyone?");
    await userEvent.click(button("No, keep playing"));
    expect(screen.getByRole("heading", { name: "You're hosting" })).toHaveFocus();
    expect(onLobby).not.toHaveBeenCalled();
    await userEvent.click(button("End the game early"));
    await userEvent.click(button("Yes, end it"));
    expect(onLobby).toHaveBeenCalledOnce();
  });

  it("have someone else host, and say why not", async () => {
    const { onHandOver } = showHost({ others: [{ to: { seat: 1 }, name: "Ana" }] });
    await userEvent.selectOptions(screen.getByRole("combobox"), "Ana");
    await userEvent.click(button("Have Ana host"));
    expect(onHandOver).toHaveBeenCalledExactlyOnceWith({ seat: 1 });
    await waitFor(() =>
      expect(screen.getByRole("alert")).toHaveTextContent("They aren't connected."),
    );
  });
});

const table: Table = {
  status: "playing",
  phase: "discussion",
  day: 1,
  seats: [],
  roles: [],
  deadlines: [],
};

const showAsk = (props: Partial<ComponentProps<typeof AskPause>>) => {
  const onAsk = vi.fn();
  renderInApp(
    <AskPause
      table={table}
      asks={{ seats: [], needed: 3, left: 2 }}
      you={1}
      names={["Hal", "Ana", "Cai"]}
      hosting={false}
      onAsk={onAsk}
      {...props}
    />,
  );
  return onAsk;
};

describe("asking to pause", () => {
  it("says what it takes, and how many times is left", async () => {
    const onAsk = showAsk({});
    expect(screen.getByText(/once 3 players ask.*2 more times/)).toBeVisible();
    await userEvent.click(button("Ask to pause"));
    expect(onAsk).toHaveBeenCalledExactlyOnceWith(true, true);
  });

  it("names who has asked, and can be taken back", async () => {
    const onAsk = showAsk({ asks: { seats: [1, 2], needed: 3, left: 1 } });
    const asked = screen.getByText("2 of the 3 it takes have asked to pause: Ana, Cai.");
    expect(asked).toHaveAttribute("role", "status");
    expect(await axeViolations(document.body)).toEqual([]);
    await userEvent.click(button("Take that back"));
    expect(onAsk).toHaveBeenCalledExactlyOnceWith(true, false);
  });

  it("shows the host who has asked, and nothing to ask, since they can pause it themselves", () => {
    showAsk({ hosting: true, asks: { seats: [1], needed: 3, left: 3 } });
    expect(screen.getByText(/have asked to pause: Ana|has asked to pause: Ana/)).toBeVisible();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("asks to carry on while it's paused, even with no asks left", async () => {
    const asks = { seats: [], needed: 3, left: 0 };
    const onAsk = showAsk({ asks, table: { ...table, paused: "table-asked" } });
    await userEvent.click(button("Ask to carry on"));
    expect(onAsk).toHaveBeenCalledExactlyOnceWith(false, true);
  });

  it("offers nothing once they've asked as often as they can", () => {
    showAsk({ asks: { seats: [], needed: 3, left: 0 } });
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.getByText(/as often as you can/)).toBeVisible();
  });
});
