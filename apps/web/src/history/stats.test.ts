import { describe, expect, it } from "vitest";
import type { YourEnd, YourGame } from "../spaces/generated/protocol";
import { narrowed, statsOf } from "./stats";

const at = (when: string) => new Date(when).getTime() / 1000;
const game = (when: string, more: Partial<YourGame> = {}): YourGame => ({
  id: when,
  game: "werewolf",
  pack: null,
  modifiers: [],
  setup: null,
  players: 7,
  narrated: true,
  started_at: at(when),
  minutes: 40,
  sides: ["village"],
  drawn: false,
  ended: { role: "seer", side: "village", won: true },
  recap: true,
  with: [],
  ...more,
});
const was = (role: string | null, side: string | null, won: boolean): { ended: YourEnd } => ({
  ended: { role, side, won },
});

describe("statsOf", () => {
  it("counts a game after midnight with the evening before", () => {
    const { days, months, played } = statsOf([
      game("2026-12-01T00:30:00"),
      game("2026-11-30T21:00:00"),
      game("2026-11-29T21:00:00"),
    ]);
    expect([days, played]).toEqual([2, 3]);
    expect(months).toEqual([{ what: new Date(2026, 10, 1), games: 3 }]);
  });

  it("shows the months between with nothing in them, over a new year", () => {
    const { months } = statsOf([game("2027-01-10T20:00:00"), game("2026-11-10T20:00:00")]);
    expect(months.map(({ what, games }) => [what.getMonth() + 1, games])).toEqual([
      [1, 1],
      [12, 0],
      [11, 1],
    ]);
  });

  it("gives no win rate for fewer than five games", () => {
    const four = [1, 2, 3, 4].map((day) =>
      game(`2026-12-0${day}T20:00:00`, was("werewolf", "werewolves", day === 1)),
    );
    expect(statsOf(four).sides).toEqual([
      { game: "werewolf", name: "werewolves", games: 4, wins: 1, rate: undefined },
    ]);
    const five = [...four, game("2026-12-05T20:00:00", was("werewolf", "werewolves", true))];
    expect(statsOf(five).sides[0]).toMatchObject({ games: 5, wins: 2, rate: 40 });
  });

  it("keeps apart roles and sides of the same name in different games", () => {
    const { roles, sides } = statsOf([
      game("2026-12-01T20:00:00"),
      game("2026-12-02T20:00:00", { game: "other" }),
    ]);
    expect(roles.map(({ what }) => what.game)).toEqual(["werewolf", "other"]);
    expect(sides).toHaveLength(2);
  });

  it("counts games they ran apart from those they played", () => {
    const stats = statsOf([
      game("2026-12-01T20:00:00", { ended: null, with: [0] }),
      game("2026-12-02T20:00:00", { with: [1, 0], setup: "No seer" }),
    ]);
    expect([stats.played, stats.ran, stats.days]).toEqual([1, 1, 2]);
    expect(stats.people).toEqual([
      { what: 0, games: 2 },
      { what: 1, games: 1 },
    ]);
    expect(stats.setups).toEqual([{ what: { game: "werewolf", name: "No seer" }, games: 1 }]);
  });

  it("copes with a game that has no roles or sides, and with nothing at all", () => {
    const { roles, sides, played } = statsOf([game("2026-12-01T20:00:00", was(null, null, true))]);
    expect([roles, sides, played]).toEqual([[], [], 1]);
    expect(statsOf([]).months).toEqual([]);
  });
});

describe("narrowed", () => {
  const all = [
    game("2026-12-20T20:00:00"),
    game("2026-05-01T20:00:00", { game: "other" }),
    game("2025-05-01T20:00:00"),
  ];
  const now = new Date("2026-12-30T12:00:00");

  it("keeps one game, or those lately", () => {
    const left = (game: string, period: "always" | "year" | "quarter") =>
      narrowed(all, { game, period, now }).length;
    expect([left("", "always"), left("", "year"), left("", "quarter")]).toEqual([3, 2, 1]);
    expect([left("other", "always"), left("other", "quarter")]).toEqual([1, 0]);
  });
});
