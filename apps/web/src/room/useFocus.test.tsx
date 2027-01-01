import type { Prompt, View } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { act, useState } from "react";
import { beforeEach, describe, expect, it } from "vitest";
import { designed, type AskShown } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { mockMedia, renderInApp } from "../test/render";
import { PlayerScreen } from "./PlayerScreen";
import type { Notes } from "./notes/notes";

const vote = {
  id: "vote-1",
  label: "vote",
  wording: { key: "ask-vote", details: {} },
  kind: "yes-no",
  canChange: true,
  standing: "asked",
} as unknown as Prompt;

const asking = (...prompts: Prompt[]): View => ({
  table: {
    status: "playing",
    phase: "day",
    day: 1,
    seats: [0, 1, 2].map((seat) => ({ seat, alive: true, badges: [], revealed: [] })),
    roles: [],
    deadlines: [],
  },
  you: { seat: 0, told: [], prompts },
});

/** The game on someone's screen, and a way to change what they're asked. */
function playing(first: View, asks: AskShown = "alone") {
  let see: (view: View) => void = () => undefined;
  const Game = () => {
    const [view, setView] = useState(first);
    const [notes, setNotes] = useState<Notes>({ seats: {} });
    see = setView;
    return (
      <PlayerScreen
        view={view}
        lines={[]}
        names={["Ana", "Ben", "Cai"]}
        away={[]}
        timer={undefined}
        refused={undefined}
        notice={null}
        onAnswer={() => undefined}
        offline={false}
        onReport={() => undefined}
        notes={{ now: notes, change: setNotes, roles: [] }}
      />
    );
  };
  renderInApp(
    <SettingsProvider defaults={{ ...designed, asks }}>
      <Game />
    </SettingsProvider>,
  );
  return (view: View) => act(() => see(view));
}

const players = () => screen.queryByRole("heading", { name: "Players" });
const now = () => screen.getByRole("heading", { name: "Now" });

describe("focus mode, on a phone", () => {
  beforeEach(() => {
    mockMedia(["(max-width: 699px)"]);
  });

  it("shows only what the game is waiting for, until it's answered", async () => {
    const see = playing(asking());
    expect(players()).toBeVisible();
    see(asking(vote));
    expect(players()).toBeNull();
    expect(screen.getByRole("button", { name: "Yes" })).toBeVisible();
    expect(await axeViolations(document.body)).toEqual([]);
    see(asking({ ...vote, current: { "yes-no": true } }));
    expect(players()).toBeVisible();
  });

  it("isn't for what's only offered, or a game that's paused", () => {
    const see = playing(asking({ ...vote, standing: "offered" }));
    expect(players()).toBeVisible();
    const paused = asking(vote);
    see({ ...paused, table: { ...paused.table, paused: {} } } as View);
    expect(players()).toBeVisible();
  });

  it("can be left for the table, until something else is asked", async () => {
    const see = playing(asking(vote));
    await userEvent.click(screen.getByRole("button", { name: "Show the table" }));
    expect(players()).toBeVisible();
    see(asking(vote));
    expect(players()).toBeVisible();
    see(asking({ ...vote, id: "vote-2" }));
    expect(players()).toBeNull();
  });

  it("moves the focus only when what had it has gone", async () => {
    const see = playing(asking());
    see(asking(vote));
    expect(now()).not.toHaveFocus();
    see(asking());
    await userEvent.click(screen.getByRole("button", { name: /^Ben/ }));
    expect(screen.getByRole("dialog", { name: "Ben" })).toBeVisible();
    see(asking({ ...vote, id: "vote-2" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(now()).toHaveFocus();
  });

  it("waits for someone who's writing a note", async () => {
    const see = playing(asking());
    const note = screen.getByRole("textbox");
    await userEvent.type(note, "Ben is qui");
    see(asking(vote));
    expect(note).toHaveFocus();
    await userEvent.type(note, "et");
    expect(note).toHaveValue("Ben is quiet");
    await userEvent.tab();
    expect(players()).toBeNull();
  });

  it("can be turned off", () => {
    playing(asking(vote), "table");
    expect(players()).toBeVisible();
  });
});

it("has no focus mode where there's room for the table too", () => {
  playing(asking(vote));
  expect(players()).toBeVisible();
});
