import type { FactValue, Line, Prompt, ToldTruth } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { conflictsIn } from "./conflicts";
import { NarratorBoard } from "./NarratorBoard";

const names = ["Ana", "Ben", "Cai"];

const told = (about: number, fact: string, value: string, correct = true): ToldTruth => ({
  told: { about: { seat: about }, fact, value: { name: value } },
  truth: { name: value },
  correct,
  chosenBy: "test",
});

const writeAbout = (seat: number): Prompt => ({
  id: `note-1-${seat}`,
  label: "note-about",
  kind: { write: { most: 500 } },
  wording: { key: "note-about", details: { player: { seat } } },
  canChange: true,
  standing: "offered",
});

const noted: Line = {
  text: { key: "noted-about", details: { about: { seat: 1 }, words: { "free-text": "4" } } },
  to: [],
};

const alive: FactValue = { fact: "alive", value: { "yes-no": true } };

const render = (act = vi.fn()) =>
  renderInApp(
    <NarratorBoard
      players="online"
      view={{
        table: {
          status: "playing",
          phase: "day",
          day: 1,
          seats: [0, 1, 2].map((seat) => ({ seat, alive: true, badges: [], revealed: [] })),
          roles: ["seer", "werewolf"],
          deadlines: [],
        },
        narrator: {
          waiting: [],
          warnings: [],
          prompts: [0, 1, 2].map(writeAbout),
          seats: [0, 1, 2].map((seat) => ({
            seat,
            facts: [alive],
            appears: [alive],
            told: seat === 1 ? [told(0, "role", "seer"), told(0, "role", "werewolf", false)] : [],
            you: { seat, told: [], prompts: [] },
          })),
        },
      }}
      lines={[noted]}
      names={names}
      game="werewolf"
      texts={{ 4: "Thinks Cai is lying" }}
      timer={undefined}
      canUndo={false}
      refused={undefined}
      act={act}
    >
      {null}
    </NarratorBoard>,
  );

/** The box for a note, not the one for a correction's reason. */
const noteBox = { name: (name: string) => !name.startsWith("Why") };

beforeEach(() => localStorage.clear());

describe("the Narrator's notes about a player", () => {
  it("are read and written where the player is shown", async () => {
    const act = vi.fn();
    render(act);
    await userEvent.click(screen.getByRole("button", { name: /^Ben/ }));
    const ben = within(screen.getByRole("region", { name: "Ben" }));
    expect(ben.getByText(/Thinks Cai is lying/)).toBeVisible();
    await userEvent.type(ben.getByRole("textbox", noteBox), "Trusts Ana");
    await userEvent.click(ben.getByRole("button", { name: "Confirm" }));
    expect(act).toHaveBeenCalledWith({
      answer: { prompt: "note-1-1", answer: { text: "Trusts Ana" } },
    });
    expect(await axeViolations(document.body)).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: /^Cai/ }));
    const cai = within(screen.getByRole("region", { name: "Cai" }));
    expect(cai.queryByText(/Thinks Cai/)).toBeNull();
    expect(cai.getByRole("textbox", noteBox)).toHaveValue("");
  });

  it("come with a hint when they've been told two different things", async () => {
    render();
    await userEvent.click(screen.getByRole("button", { name: /^Ben/ }));
    expect(
      screen.getByText("Ben has been told different roles for Ana: Seer and Werewolf."),
    ).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: /^Cai/ }));
    expect(screen.queryByText(/has been told different/)).toBeNull();
  });
});

describe("a Narrator who'd rather not have hints", () => {
  it("turns them off for this device", async () => {
    render();
    await userEvent.click(screen.getByRole("button", { name: /^Ben/ }));
    expect(screen.getByText(/has been told different roles/)).toBeVisible();
    await userEvent.click(screen.getByText("Board settings"));
    await userEvent.click(screen.getByLabelText(/^Point out answers/));
    expect(screen.queryByText(/has been told different roles/)).toBeNull();
    expect(screen.queryByText(/won't agree/)).toBeNull();
    cleanup();
    render();
    expect(screen.getByLabelText(/^Point out answers/)).not.toBeChecked();
  });
});

describe("a quick note", () => {
  it("is written in a tap, about anyone else", async () => {
    const act = vi.fn();
    render(act);
    await userEvent.click(screen.getByRole("button", { name: /^Ben/ }));
    const ben = within(screen.getByRole("region", { name: "Ben" }));
    const about = ben.getByLabelText("Quick note about what they think of");
    expect(within(about).queryByRole("option", { name: "Ben" })).toBeNull();
    await userEvent.selectOptions(about, "Cai");
    await userEvent.click(ben.getByRole("button", { name: "Suspects Cai" }));
    expect(act).toHaveBeenCalledWith({
      answer: { prompt: "note-1-1", answer: { text: "Suspects Cai" } },
    });
  });
});

describe("telling a player a role by hand", () => {
  it("warns first when it goes against what they've been told", async () => {
    render();
    await userEvent.click(screen.getByRole("button", { name: /^Ben/ }));
    await userEvent.click(screen.getByText("Correct something"));
    const warning = "Ben has already been told that Ana is: Werewolf. This won't agree with it.";
    expect(screen.getByText(warning)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("Tell Ben about"), "Cai");
    expect(screen.queryByText(/won't agree/)).toBeNull();
    // It only warns: the Narrator may mean it.
    expect(screen.getByRole("button", { name: "Tell them" })).toBeEnabled();
    expect(await axeViolations(document.body)).toEqual([]);
  });
});

describe("what doesn't agree", () => {
  it("is one player's role or team told two ways, and nothing else", () => {
    expect(
      conflictsIn([
        told(0, "role", "seer"),
        told(0, "role", "seer"),
        told(1, "role", "werewolf"),
        told(0, "team", "village"),
        told(1, "claimed", "seer"),
        told(1, "claimed", "werewolf"),
        told(0, "team", "wolves", false),
      ]),
    ).toEqual([{ about: 0, fact: "team", values: ["village", "wolves"] }]);
  });
});
