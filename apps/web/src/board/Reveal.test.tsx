import type { Reveal as Went } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { fireEvent, screen, within } from "@testing-library/react";
import { useState } from "react";
import { expect, it } from "vitest";
import { designed } from "../settings/settings";
import { SettingsProvider } from "../settings/SettingsProvider";
import { mockMoving } from "../test/moving";
import { renderInApp } from "../test/render";
import { Reveal } from "./Reveal";
import { useTableWords } from "./words";

function Shown({ reveal }: { reveal: Went | undefined }) {
  return <Reveal reveal={reveal} words={useTableWords(["Ana", "Ben"])} />;
}

const night = (number: number) => ({ phase: "night", number });
const name = (fact: string, value: string) => ({ fact, value: { name: value } });

const went: Went = {
  seats: [
    {
      seat: 0,
      facts: [name("role", "seer"), name("team", "village")],
      story: [
        {
          when: { phase: "setup" },
          what: {
            told: {
              told: { about: { seat: 0 }, ...name("role", "seer") },
              truth: { name: "seer" },
              correct: true,
              chosenBy: "truth",
            },
          },
        },
        {
          when: night(1),
          what: {
            told: {
              told: { about: { seat: 1 }, ...name("role", "villager") },
              truth: { name: "werewolf" },
              correct: false,
              chosenBy: "facilitator",
            },
          },
        },
        {
          when: night(2),
          what: {
            told: {
              told: { about: { seat: 1 }, ...name("role", "werewolf") },
              truth: { name: "werewolf" },
              correct: true,
              chosenBy: "truth",
            },
          },
        },
        { when: night(2), what: { died: { announced: { phase: "discussion", number: 2 } } } },
      ],
    },
    {
      seat: 1,
      facts: [name("role", "werewolf")],
      story: [
        { when: night(1), what: { became: name("role", "werewolf") } },
        { when: night(1), what: { died: { announced: night(1) } } },
        { when: night(2), what: "returned" },
        { when: night(2), what: { died: {} } },
      ],
      did: [{ when: night(2), what: { key: "harmed-in-secret", details: {} } }],
    },
  ],
};

it("says what each player was, and what they were told beside the truth", async () => {
  const { container } = renderInApp(<Shown reveal={went} />);
  const [ana, ben] = screen.getAllByRole("heading", { level: 3 }).map((h) => h.closest("li"));
  if (!ana || !ben) throw new Error("two players");
  expect(within(ana).getByText(/^Seer · /)).toBeInTheDocument();
  const story = (of: HTMLElement) =>
    within(of)
      .getAllByRole("listitem")
      .map((l) => l.textContent);
  // Being told her own role isn't news.
  expect(story(ana)).toEqual([
    "Night 1 Was told: “You learned that Ben is the Villager.” In truth: “You learned that Ben is the Werewolf.” The Narrator chose this answer.",
    "Night 2 Was told: “You learned that Ben is the Werewolf.” That was true.",
    "Night 2 Died. The table was told in Discussion 2.",
  ]);
  expect(story(ben)).toEqual([
    "Night 1 New role: Werewolf.",
    "Night 1 Died.",
    "Night 2 Came back to life.",
    "Night 2 Died. The table was never told.",
    "Night 2 Chose to harm.",
  ]);
  expect(await axeViolations(container)).toEqual([]);
});

it("isn't there until the game is revealed", () => {
  renderInApp(<Shown reveal={undefined} />);
  expect(screen.queryByRole("heading", { name: "How it really went" })).toBeNull();
});

it("turns the tokens over in seat order as the game is revealed, and never again", () => {
  localStorage.clear();
  const moving = mockMoving();
  function Later({ first }: { first?: Went }) {
    const [now, setNow] = useState(first);
    const words = useTableWords(["Ana", "Ben"]);
    return (
      <SettingsProvider defaults={{ ...designed, motion: "full" }}>
        <button onClick={() => setNow(went)}>End</button>
        <Reveal reveal={now} words={words} game="werewolf" />
      </SettingsProvider>
    );
  }
  const { container, unmount } = renderInApp(<Later />);
  fireEvent.click(screen.getByRole("button", { name: "End" }));
  const faces = () => moving.moved.filter(({ element }) => element.matches("[data-faction]"));
  expect(faces().map(({ timing }) => timing.delay)).toEqual([0, 130]);
  expect(faces()[0]?.element).toHaveAttribute("data-faction", "town");
  // The words say everything the tokens do.
  for (const token of container.querySelectorAll(".reveal__token"))
    expect(token).toHaveAttribute("aria-hidden", "true");
  unmount();
  const before = moving.moved.length;
  renderInApp(<Later first={went} />);
  expect(moving.moved).toHaveLength(before);
  moving.stop();
});
