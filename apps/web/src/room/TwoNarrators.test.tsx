import type { FactValue, Prompt, SeatId, View } from "@hushfire/engine";
import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { NarratorBoard } from "../board/NarratorBoard";
import { renderInApp } from "../test/render";
import { TwoNarrators } from "./TwoNarrators";

const option = (key: string) => ({ id: key, wording: { key, details: {} } });
const ask: Prompt = {
  id: "ask-narrator",
  label: "ask-narrator",
  wording: { key: "ask-narrator", details: {} },
  kind: {
    "choose-options": {
      choices: [option("narrator-1"), option("narrator-2")],
      least: 1,
      most: 1,
    },
  },
  current: { options: ["narrator-1"] },
  canChange: true,
  standing: "offered",
};
/** What the Narrator decides a seat learns. */
const decide = (seat: SeatId): Prompt => ({
  id: `decide-${seat}`,
  label: "decide",
  wording: {
    key: "night-decide-info",
    details: { holder: { seat }, ability: { name: "count" }, truth: { number: seat } },
  },
  kind: { "choose-options": { choices: [option("option-1")], least: 1, most: 1 } },
  canChange: false,
  standing: "asked",
});
const asks = (narrator: string): FactValue[] => [
  { fact: "asks", value: { name: narrator } },
  { fact: "lied-to", value: { "yes-no": narrator === "narrator-2" } },
];
const seats = ["narrator-1", "narrator-2"].map((narrator, seat) => ({
  seat,
  facts: asks(narrator),
  you: { seat, told: [], prompts: [ask] },
  told: [],
  states: [],
}));
const view = {
  table: {
    status: "playing",
    phase: "night",
    seats: seats.map(({ seat }) => ({ seat, alive: true, badges: [], revealed: [] })),
    deadlines: [],
    roles: [],
    tracks: [],
  },
  narrator: { seats, prompts: [decide(0), decide(1)], warnings: [], decisions: [], timers: [] },
} as unknown as View;

const nia = { id: 0, name: "Nia", connected: true };
const bo = { id: 1, name: "Bo", connected: true };

const show = (you: number, two?: number[]) =>
  renderInApp(
    <TwoNarrators narrators={{ you, people: [nia, bo], ...(two && { two }) }}>
      <NarratorBoard
        players="online"
        view={view}
        lines={[]}
        names={["Ana", "Ben"]}
        texts={{}}
        timer={undefined}
        canUndo={false}
        refused={undefined}
        act={() => undefined}
      >
        {null}
      </NarratorBoard>
    </TwoNarrators>,
  );

describe("two people as the two Narrators", () => {
  it("tells each whose questions are theirs, and names the other", () => {
    show(1, [0, 1]);
    expect(screen.getByText("Ben asks you, so this is yours to answer.")).toBeInTheDocument();
    expect(screen.getByText(/^Ana asks Nia, so leave this to them/)).toBeInTheDocument();
    expect(screen.getByText("Ben asks you.")).toBeInTheDocument();
    const who = screen.getByText("Two Narrators").closest("details");
    expect(
      within(who ?? document.body).getByText(/Ana asks Narrator 1 \(Nia\)/),
    ).toBeInTheDocument();
  });

  it("says nothing of it while one person plays both", () => {
    show(0);
    expect(screen.queryByText(/asks you|leave this/)).toBeNull();
    expect(screen.queryByText(/\(Nia\)/)).toBeNull();
  });
});
