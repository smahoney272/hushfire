import type { View } from "@hushfire/engine";
import { axeViolations } from "@hushfire/ui/testing";
import { cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../../test/render";
import { PlayerScreen } from "../PlayerScreen";
import type { ChatMessage } from "../generated/protocol";
import type { ChatState } from "../chat/chat";
import { WhoClaims } from "./WhoClaims";
import { claimsIn } from "./claims";
import { useTableWords } from "../../board/words";
import { forgetNotes, notesKey, useNotes } from "./notes";

const view: View = {
  table: {
    status: "playing",
    phase: "day",
    day: 1,
    seats: [0, 1, 2].map((seat) => ({ seat, alive: true, badges: [], revealed: [] })),
    roles: [],
    deadlines: [],
  },
  you: { seat: 0, told: [], prompts: [] },
};

function Player({ room, game = 1 }: { room: string; game?: number }) {
  const { notes, change } = useNotes(room, game);
  return (
    <PlayerScreen
      view={view}
      lines={[]}
      names={["Ana", "Ben", "Cai"]}
      game="werewolf"
      away={[]}
      timer={undefined}
      refused={undefined}
      notice={null}
      onAnswer={vi.fn()}
      offline={false}
      onReport={vi.fn()}
      notes={{ now: notes, change, roles: ["seer", "werewolf"] }}
    />
  );
}

const open = (name: RegExp) => userEvent.click(screen.getByRole("button", { name }));

describe("a player's own notes", () => {
  beforeEach(() => localStorage.clear());

  it("say what they think of someone, wherever the seat is shown, and are there again later", async () => {
    renderInApp(<Player room="a" />);
    expect(screen.queryByLabelText("What you think they are")).toBeNull();
    await open(/^Ben/);
    await userEvent.selectOptions(screen.getByLabelText("What you think they are"), "Seer");
    expect(screen.getByRole("button", { name: /^Ben.*you suspect: Seer/ })).toBeVisible();
    await userEvent.click(screen.getByLabelText("I'm certain"));
    await userEvent.type(screen.getByLabelText("Notes"), "Voted late");
    await userEvent.type(screen.getByLabelText("Your notes on the game"), "Quiet night");
    expect(await axeViolations(document.body)).toEqual([]);
    cleanup();

    renderInApp(<Player room="a" />);
    await open(/^Ben.*you're certain: Seer/);
    expect(screen.getByLabelText("Notes")).toHaveValue("Voted late");
    expect(screen.getByLabelText("Your notes on the game")).toHaveValue("Quiet night");
    await open(/^Cai/);
    expect(screen.getByLabelText("Notes")).toHaveValue("");
    await userEvent.selectOptions(
      screen.getByLabelText("What you think they are"),
      "The werewolves",
    );
    expect(screen.getByRole("button", { name: /^Cai.*you suspect: The werewolves/ })).toBeVisible();
  });

  it("are each room's own, and go when its next game starts", async () => {
    renderInApp(<Player room="a" />);
    await userEvent.type(screen.getByLabelText("Your notes on the game"), "Quiet night");
    cleanup();
    renderInApp(<Player room="b" />);
    expect(screen.getByLabelText("Your notes on the game")).toHaveValue("");
    cleanup();
    renderInApp(<Player room="a" />);
    expect(screen.getByLabelText("Your notes on the game")).toHaveValue("Quiet night");
    cleanup();
    renderInApp(<Player room="a" game={2} />);
    expect(screen.getByLabelText("Your notes on the game")).toHaveValue("");
    expect(localStorage.getItem(notesKey)).toBe("[]");
  });

  it.each([
    "not json",
    "{}",
    '[{"room":"a","notes":{"seats":{"1":{"mark":{"of":"role"}}}}},null]',
    '[{"room":"a","notes":{"seats":[],"words":3}}]',
  ])("survive damage: %s", (text) => {
    localStorage.setItem(notesKey, text);
    renderInApp(<Player room="a" />);
    expect(screen.getByLabelText("Your notes on the game")).toHaveValue("");
  });

  it("are kept for the last ten rooms, and forgotten with a room", async () => {
    for (let n = 0; n < 11; n += 1) {
      renderInApp(<Player room={`r${n}`} />);
      await userEvent.type(screen.getByLabelText("Your notes on the game"), "x");
      cleanup();
    }
    const kept = () =>
      (JSON.parse(localStorage.getItem(notesKey) ?? "") as { room: string }[]).map((r) => r.room);
    expect(kept()).toHaveLength(10);
    expect(kept()).not.toContain("r0");
    forgetNotes("r5");
    expect(kept()).not.toContain("r5");
  });
});

const claim = (
  id: string,
  seat: number,
  role: string,
  change: Partial<ChatMessage> = {},
): ChatMessage => ({
  id,
  channel: { id: "square" },
  from: { person: seat + 1, seat },
  yours: false,
  at: 0,
  says: { words: { words: "", links: [], claim: role } },
  ...change,
});

const chatOf = (messages: ChatMessage[]): ChatState => ({
  channels: [],
  muted: [],
  silenced: false,
  rules: { filter: false },
  always_filtered: false,
  claims: ["seer", "werewolf"],
  messages,
  more: [],
});

describe("who claims what", () => {
  it("is every different claim, the oldest first, but for those taken down or without a name", () => {
    const unnamed = claim("f", 0, "seer");
    delete unnamed.from;
    const found = claimsIn(
      chatOf([
        claim("a", 1, "seer", { at: 9 }),
        claim("b", 1, "werewolf", { at: 3, channel: { id: "werewolves" } }),
        claim("c", 1, "seer", { at: 12 }),
        claim("d", 2, "seer", { says: { removed: "writer" } }),
        claim("e", 2, "seer", { at: 14, with: ["Ana"] }),
        unnamed,
      ]),
    );
    expect(found.map(({ id, whispered }) => [id, whispered])).toEqual([
      ["b", false],
      ["a", false],
      ["e", true],
    ]);
  });

  it("is listed by player, in the order they sit", async () => {
    function Listed({ messages }: { messages: ChatMessage[] }) {
      const words = useTableWords(["Ana", "Ben", "Cai"], "werewolf");
      return <WhoClaims chat={chatOf(messages)} words={words} seats={[0, 1, 2]} />;
    }
    const { rerender } = renderInApp(<Listed messages={[]} />);
    expect(screen.getByText("Nobody has claimed a role yet.")).toBeVisible();
    rerender(
      <Listed messages={[claim("a", 2, "seer"), claim("b", 1, "werewolf", { with: ["Ana"] })]} />,
    );
    const items = screen.getAllByRole("listitem").map((item) => item.textContent);
    expect(items[0]).toBe("BenWerewolf, in a whisper");
    expect(items[2]).toMatch(/^CaiSeer, in /);
    expect(await axeViolations(document.body)).toEqual([]);
  });
});
