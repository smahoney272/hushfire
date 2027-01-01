import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type { Leagues, SpaceRefused, Standing } from "./generated/protocol";

const at = "/api/spaces/s1/leagues";
const person = (
  place: number,
  name: string,
  games: number,
  wins: number,
  me = false,
): Standing => ({
  place,
  name,
  me,
  points: games + 2 * wins,
  games,
  wins,
});
const shown = (): Leagues => ({
  manages: false,
  most: 5,
  leagues: [
    {
      id: "l1",
      name: "Winter nights",
      season: 2,
      joined: false,
      seasons: [
        {
          season: 2,
          people: [person(1, "Cai", 3, 2), person(1, "Mo", 3, 2), person(3, "Bo", 1, 0)],
        },
        { season: 1, people: [person(1, "Bo", 4, 1)] },
      ],
    },
  ],
});

let sent: [string, unknown][];
let leagues: Leagues;
/** Why the next change is refused, if it is. */
let refusing: SpaceRefused | undefined;

const { accounts } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
  sent = [];
  leagues = shown();
  refusing = undefined;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const no = (reason: string, status: number) =>
      Promise.resolve(Response.json({ reason }, { status }));
    if (init?.body && path.startsWith(at)) {
      sent.push([path, JSON.parse(init.body as string)]);
      return refusing ? no(refusing, 409) : Promise.resolve(new Response(null, { status: 204 }));
    }
    return path === at ? Promise.resolve(Response.json(leagues)) : no("signed-out", 401);
  });
});
afterEach(() => {
  instance.accounts = accounts;
  vi.unstubAllGlobals();
});

const press = (name: string | RegExp) => userEvent.click(screen.getByRole("button", { name }));
const rows = (table: HTMLElement) =>
  within(table)
    .getAllByRole("row")
    .map((row) => [...row.children].map((cell) => cell.textContent).join(" | "));

describe("a space's leagues", () => {
  it("show how everyone stands, and earlier seasons, and can be joined and left", async () => {
    const { container } = await renderAt("/spaces/s1/leagues");
    const now = await screen.findByRole("table", { name: "Season 2" });
    expect(rows(now)).toEqual([
      "Place | Name | Points | Games | Wins",
      "1 | Cai | 7 | 3 | 2",
      "1 | Mo | 7 | 3 | 2",
      "3 | Bo | 1 | 1 | 0",
    ]);
    await userEvent.click(screen.getByText("Earlier seasons of Winter nights"));
    expect(rows(screen.getByRole("table", { name: "Season 1" }))[1]).toBe("1 | Bo | 6 | 4 | 1");
    expect(screen.queryByText("Run Winter nights")).toBeNull();
    expect(screen.getByRole("link", { name: "Back to the space" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Start it" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);

    const league = leagues.leagues[0]!;
    leagues.leagues[0] = {
      ...league,
      joined: true,
      seasons: [{ season: 2, people: [person(1, "Dee", 0, 0, true)] }],
    };
    await press("Join Winter nights");
    expect(await screen.findByText(/^You're in\./)).toBeVisible();
    expect(screen.getByRole("rowheader", { name: "Dee (you)" })).toBeVisible();
    await press("Leave Winter nights");
    await press("Yes, leave and delete them");
    expect(await screen.findByText("You've left, and your results are gone.")).toBeVisible();
    expect(sent).toEqual([
      [`${at}/l1/join`, {}],
      [`${at}/l1/leave`, {}],
    ]);
  });

  it("are run by whoever changes the space's settings", async () => {
    leagues = { manages: true, most: 5, leagues: [] };
    const { container } = await renderAt("/spaces/s1/leagues");
    expect(await screen.findByText("There are no leagues here.")).toBeVisible();
    refusing = "name-blocked";
    await userEvent.type(screen.getByLabelText("What to call it"), "Winter nights");
    await press("Start it");
    expect(await screen.findByRole("alert")).toBeVisible();
    refusing = undefined;
    leagues = { ...shown(), manages: true };
    await press("Start it");
    expect(await screen.findByText(/^Winter nights has started/)).toBeVisible();
    await userEvent.click(screen.getByText("Run Winter nights"));
    expect(await axeViolations(container)).toEqual([]);
    await press("Start season 3");
    await press("Yes, start it");
    expect(await screen.findByText("Season 3 has started.")).toBeVisible();
    leagues = { manages: true, most: 0, leagues: [] };
    await press("Delete Winter nights");
    await press("Yes, delete it all");
    expect(await screen.findByText("Winter nights is gone.")).toBeVisible();
    // It has as many as it can, so another isn't offered.
    expect(screen.queryByRole("button", { name: "Start it" })).toBeNull();
    expect(sent.slice(1)).toEqual([
      [at, { name: "Winter nights" }],
      [`${at}/l1/season`, { after: 2 }],
      [`${at}/l1/remove`, {}],
    ]);
  });
});
