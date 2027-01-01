import type { Line, Prompt, PromptAnswer, View } from "@hushfire/engine";
import { accessibleName, axeViolations } from "@hushfire/ui/testing";
import { act, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState, type ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { Streaming } from "../shared/Cover";
import { WhisperTo } from "./chat/whispering";
import { PlayerScreen } from "./PlayerScreen";

const names = ["Ana", "Ben", "Cai", "Dee"];

const view: View = {
  table: {
    status: "playing",
    phase: "day",
    day: 1,
    seats: [0, 1, 2, 3].map((seat) => ({ seat, alive: seat !== 1, badges: [], revealed: [] })),
    roles: [],
    deadlines: [],
    vote: {
      nominee: 3,
      by: 0,
      voters: [0, 2, 3],
      ballots: [{ seat: 2, pick: "yes" }],
      totals: [],
      rule: "more-than-half",
      open: true,
    },
  },
  you: { seat: 2, told: [], prompts: [] },
};

const onReport = vi.fn<(seat: number) => void>();

const render = (shown: View = view, onAnswer: (answer: PromptAnswer) => void = () => undefined) =>
  renderInApp(
    <PlayerScreen
      view={shown}
      lines={[]}
      names={names}
      away={[0]}
      timer={undefined}
      refused={undefined}
      notice={null}
      onAnswer={onAnswer}
      offline={false}
      onReport={onReport}
    />,
  );

describe("a player's table", () => {
  it("goes round from their own seat, which comes first and is selected", () => {
    render();
    const circle = screen.getByRole("list", { name: "The circle, clockwise from you" });
    const seats = within(circle).getAllByRole("button");
    expect(seats.map((s) => s.textContent.slice(1, 4))).toEqual(["Cai", "Dee", "Ana", "Ben"]);
    expect(seats[0]).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("region", { name: "Around Cai" })).toBeInTheDocument();
  });

  it("lists the cards they hold now, and not the hands they had before", () => {
    const hand = (...cards: string[]) => ({
      about: { seat: 2 },
      fact: "card",
      value: { list: cards.map((name) => ({ name })) },
    });
    const bluffs = { about: "game" as const, fact: "bluffs", value: { list: [{ name: "seer" }] } };
    const told = [hand("rope", "lamp"), bluffs, hand("lamp"), bluffs];
    render({ ...view, you: { seat: 2, told, prompts: [] } });
    const known = screen.getAllByText(/Your cards:/);
    expect(known.map((item) => item.textContent)).toEqual(["Your cards: lamp"]);
    expect(screen.getAllByText(/Roles not in play/)).toHaveLength(2);
  });

  it("covers what only this player can see on a stream, and again when the phase changes", async () => {
    const told = [{ about: { seat: 2 }, fact: "role", value: { name: "seer" } }];
    const asked = {
      id: "nominate",
      label: "nominate",
      wording: { key: "ask-nominate", details: {} },
      kind: { "choose-seats": { least: 1, most: 1, choices: [0, 3] } },
      canChange: false,
      standing: "asked",
    } as unknown as Prompt;
    const lines = [
      { text: { key: "tapioca-private", details: {} }, to: [2] },
      { text: { key: "tapioca-public", details: {} }, to: [] },
    ] as unknown as Line[];
    const shown = (phase: string, prompts: Prompt[]) => (
      <Streaming.Provider value>
        <PlayerScreen
          view={{ ...view, table: { ...view.table, phase }, you: { seat: 2, told, prompts } }}
          lines={lines}
          names={names}
          away={[]}
          timer={undefined}
          refused={undefined}
          notice={null}
          onAnswer={() => undefined}
          offline={false}
          onReport={onReport}
          notes={{
            now: {
              seats: { 3: { mark: { of: "role", name: "seer", sure: true } } },
              words: "tapioca",
            },
            change: () => undefined,
            roles: ["seer"],
          }}
        />
      </Streaming.Provider>
    );
    let now: (screen: ReactNode) => void = () => undefined;
    function Table() {
      const [screen, setScreen] = useState<ReactNode>(shown("day", [asked]));
      now = setScreen;
      return screen;
    }
    const { container } = renderInApp(<Table />);
    const covered = container.innerHTML;
    expect(covered).not.toMatch(/seer|tapioca private|>tapioca</i);
    expect(covered).toContain("tapioca public");
    expect(await axeViolations(container)).toEqual([]);

    // Nobody can tell from the cover whether they're asked anything.
    act(() => now(shown("day", [])));
    expect(container.innerHTML).toBe(covered);

    act(() => now(shown("day", [asked])));
    await userEvent.click(screen.getByRole("button", { name: "Show what only you can see" }));
    expect(container).toHaveTextContent(/seer/i);
    expect(container).toHaveTextContent("tapioca private");
    act(() => now(shown("night", [asked])));
    expect(container).not.toHaveTextContent(/seer/i);
  });

  it("nominates or whispers to someone from their seat", async () => {
    const nominate = {
      id: "nominate",
      label: "nominate",
      wording: { key: "ask-nominate", details: {} },
      kind: { "choose-seats": { least: 1, most: 1, choices: [0, 3] } },
      canChange: false,
      standing: "offered",
    } as unknown as Prompt;
    const onAnswer = vi.fn<(answer: PromptAnswer) => void>();
    const start = vi.fn<(seat: number) => void>();
    renderInApp(
      <WhisperTo value={{ seats: [3], start }}>
        <PlayerScreen
          view={{ ...view, you: { seat: 2, told: [], prompts: [nominate] } }}
          lines={[]}
          names={names}
          away={[]}
          timer={undefined}
          refused={undefined}
          notice={null}
          onAnswer={onAnswer}
          offline={false}
          onReport={onReport}
        />
      </WhisperTo>,
    );
    const seat = (name: RegExp) =>
      within(screen.getByRole("list", { name: /clockwise from you/ })).getByRole("button", {
        name,
      });
    await userEvent.click(seat(/^Dee/));
    await userEvent.click(screen.getByRole("button", { name: /: Dee$/ }));
    expect(onAnswer).toHaveBeenCalledWith({ prompt: "nominate", answer: { seats: [3] } });
    await userEvent.click(screen.getByRole("button", { name: "Whisper to Dee" }));
    expect(start).toHaveBeenCalledWith(3);
    // Ben can't be nominated, and isn't next to them.
    await userEvent.click(seat(/^Ben/));
    expect(screen.queryByRole("button", { name: /: Ben$/ })).toBeNull();
    expect(screen.queryByRole("button", { name: "Whisper to Ben" })).toBeNull();
  });

  it("says in words who is on the block, who voted and how, and who isn't connected", async () => {
    render();
    expect(
      screen.getByRole("button", { name: accessibleName("Cai, You, Alive · Voted yes") }),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: accessibleName("Dee, On the block") }));
    expect(screen.getByRole("button", { name: accessibleName("Ana, Alive · Not connected") }));
    expect(screen.getByRole("button", { name: accessibleName("Ben, Dead") }));
    expect(await axeViolations(document.body)).toEqual([]);
  });

  it("says what someone can't do for now", () => {
    const seats = view.table.seats.map((seat) => ({
      ...seat,
      revealed: seat.seat === 0 ? [{ fact: "state-silenced", value: { "yes-no": true } }] : [],
    }));
    render({ ...view, table: { ...view.table, seats } });
    expect(
      screen.getByRole("button", {
        name: accessibleName("Ana, Alive · Silenced · Not connected"),
      }),
    ).toBeInTheDocument();
  });

  it("reports anyone but themself in two presses: a name, then Report", async () => {
    render();
    expect(screen.queryByRole("button", { name: /^Report/ })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: /^Ana/ }));
    await userEvent.click(screen.getByRole("button", { name: "Report Ana" }));
    expect(onReport).toHaveBeenCalledExactlyOnceWith(0);
    expect(await axeViolations(document.body)).toEqual([]);
  });
});

describe("a paused game", () => {
  it("says why, and takes no answer until it carries on", async () => {
    const prompt: Prompt = {
      id: "p",
      label: "see-role",
      wording: { key: "see-role", details: {} },
      kind: "acknowledge",
      canChange: false,
      standing: "offered",
    };
    const you = { seat: 2, told: [], prompts: [prompt] };
    render({ ...view, you, table: { ...view.table, paused: "narrator-away" } });
    expect(screen.getByText("The game is paused.")).toBeVisible();
    expect(screen.getByText(/The Narrator lost connection/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Carry on" })).toBeNull();
    const now = within(screen.getByRole("region", { name: "Now" }));
    expect(now.getByRole("button")).toBeDisabled();
    expect(await axeViolations(document.body)).toEqual([]);
  });
});

describe("two Narrators, one who lies, on a player's phone", () => {
  const ask: Prompt = {
    id: "ask-narrator",
    label: "ask-narrator",
    wording: { key: "ask-narrator", details: {} },
    kind: {
      "choose-options": {
        choices: [
          { id: "narrator-1", wording: { key: "narrator-1", details: {} } },
          { id: "narrator-2", wording: { key: "narrator-2", details: {} } },
        ],
        least: 1,
        most: 1,
      },
    },
    current: { options: ["narrator-1"] },
    canChange: true,
    standing: "offered",
  };
  const badge = (narrator: string, truthful: boolean) => ({
    key: "asks-narrator",
    details: { narrator: { name: narrator }, truthful: { "yes-no": truthful } },
  });
  const narrators: View = {
    ...view,
    table: {
      ...view.table,
      seats: view.table.seats.map((s) => ({
        ...s,
        badges: [s.seat === 0 ? badge("narrator-2", false) : badge("narrator-1", true)],
      })),
    },
    you: { seat: 2, told: [], prompts: [ask] },
  };

  it("says in words whom each player asks, and lets the player choose again", async () => {
    const answers: PromptAnswer[] = [];
    render(narrators, (answer) => answers.push(answer));
    expect(
      screen.getByRole("button", {
        name: accessibleName("Ana, Alive · Asks Narrator 2, who lies · Not connected"),
      }),
    ).toBeInTheDocument();
    const choose = screen.getByRole("group", { name: /Which Narrator do you ask\?/ });
    await userEvent.click(within(choose).getByRole("button", { name: /Narrator 2/ }));
    await userEvent.click(within(choose).getByRole("button", { name: "Confirm" }));
    expect(answers).toEqual([{ prompt: "ask-narrator", answer: { options: ["narrator-2"] } }]);
    expect(await axeViolations(document.body)).toEqual([]);
  });
});
