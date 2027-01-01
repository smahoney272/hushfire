import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OwnShown, PersonView, Shows } from "../spaces/generated/protocol";
import { renderAt } from "../test/render";

const quiet: PersonView = {
  name: "Bo",
  pronouns: null,
  picture: null,
  photo: null,
  describes: null,
  games: [],
  kudos: [],
  reliable: null,
};
const page: PersonView = {
  ...quiet,
  pronouns: "he/him",
  describes: "some",
  games: [
    { game: "low-tide", pack: null },
    { game: "werewolf", pack: null },
  ],
  kudos: [{ kind: "welcoming", count: 5 }],
};
const own: OwnShown = {
  shows: { games: true, hidden: ["low-tide"], kudos: true, describes: null, record: false },
  games: page.games,
  page: { ...quiet, games: [{ game: "werewolf", pack: null }] },
  games_kept_back: false,
};

let answers: Record<string, unknown>;
let sent: Shows[];
beforeEach(() => {
  answers = {};
  sent = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (init?.method === "POST") {
      sent.push(JSON.parse(init.body as string) as Shows);
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    const answer = answers[path];
    if (answer) return Promise.resolve(Response.json(answer));
    const status = path.endsWith("/profile") ? 404 : 401;
    return Promise.resolve(Response.json({ reason: "not-found" }, { status }));
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
});

describe("Someone's page", () => {
  it.each([
    ["/friends/f1", "/api/friends/f1/profile"],
    ["/friends/played/t1", "/api/friends/played/t1/profile"],
    ["/spaces/s1/members/m1", "/api/spaces/s1/members/m1/profile"],
  ])("at %s says what they show, and no more", async (path, from) => {
    answers[from] = page;
    const { container } = await renderAt(path);
    expect(await screen.findByRole("heading", { level: 1, name: "Bo" })).toBeVisible();
    expect(screen.getByText("he/him")).toBeVisible();
    expect(screen.getByText("Has played some games like these.")).toBeVisible();
    expect(screen.getByText(/^Thanked for: .*5 or more people/)).toBeVisible();
    expect(screen.getAllByRole("listitem").map((one) => one.textContent)).toEqual(
      expect.arrayContaining(["Low Tide", "Folk Werewolf"]),
    );
    expect(screen.queryByText("Listed games in the last six months")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says whether they come to games, only if they show it", async () => {
    answers["/api/friends/f1/profile"] = { ...quiet, reliable: { gave_up: 2, absent: 0 } };
    await renderAt("/friends/f1");
    expect(await screen.findByText("Gave up a chair late 2 times.")).toBeVisible();
    expect(screen.queryByText(/anything about themself/)).toBeNull();
  });

  it("says when there's nothing to say, and when there's no page", async () => {
    answers["/api/friends/f1/profile"] = quiet;
    const { unmount } = await renderAt("/friends/f1");
    expect(await screen.findByText("They haven't said anything about themself yet.")).toBeVisible();
    unmount();
    const { container } = await renderAt("/friends/f2");
    expect(await screen.findByRole("alert")).toHaveTextContent("no profile here for you to see");
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("What others see of you", () => {
  const box = (name: string) => screen.getByRole("checkbox", { name });

  it("shows how it looks, and changes it", async () => {
    answers["/api/account/shown"] = own;
    const { container } = await renderAt("/profile/others");
    const preview = await screen.findByRole("region", { name: "What a friend sees now" });
    expect(within(preview).getByText("Folk Werewolf")).toBeVisible();
    expect(within(preview).queryByText("Low Tide")).toBeNull();
    expect(box("Low Tide")).not.toBeChecked();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(box("Low Tide"));
    await userEvent.click(box("Folk Werewolf"));
    await userEvent.click(box("Show what people have thanked me for"));
    await userEvent.selectOptions(screen.getByRole("combobox"), "I've played plenty");
    await userEvent.click(box("Show whether I come to listed games"));
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    expect(sent).toEqual([
      { games: true, hidden: ["werewolf"], kudos: false, describes: "plenty", record: true },
    ]);
  });

  it("hides them all at once", async () => {
    answers["/api/account/shown"] = own;
    await renderAt("/profile/others");
    await screen.findByRole("region", { name: "What a friend sees now" });
    await userEvent.click(box("Show the games I've played"));
    expect(screen.queryByRole("group", { name: "Which ones" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    expect(sent[0]?.games).toBe(false);
  });

  it("offers no choice of games to someone whose games aren't shown here", async () => {
    answers["/api/account/shown"] = { ...own, page: quiet, games_kept_back: true };
    await renderAt("/profile/others");
    expect(await screen.findByText(/don't show others which games/)).toBeVisible();
    expect(screen.queryByRole("checkbox", { name: "Show the games I've played" })).toBeNull();
  });
});
