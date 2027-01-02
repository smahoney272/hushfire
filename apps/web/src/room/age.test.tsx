import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor } from "@testing-library/react";
import { builtInGames } from "@hushfire/engine/games";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderAt, renderInApp } from "../test/render";
import { registerWords } from "../game/library";
import { ageKey, isTurnedAway, readBorn, turnAway, wait } from "../account/age";
import type { Lobby } from "./generated/protocol";
import { rememberRoom } from "./keys";
import { LobbyScreen } from "./LobbyScreen";

// This instance has rooms on, with Hushfire's default safety rules.
vi.mock("../instance", async (original) => {
  const { instance } = await original<typeof import("../instance")>();
  return { instance: { ...instance, rooms: { ...instance.rooms, online: "invite_only" } } };
});

const room = "0123456789abcdef0123456789abcdef";

beforeEach(() => localStorage.clear());
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

const answerWith = (status: number, body: unknown) => {
  const fetched = vi.fn<(path: string, init: RequestInit) => Promise<Response>>((path) =>
    Promise.resolve(
      path.startsWith("/api/rooms")
        ? Response.json(body, { status })
        : Response.json({ reason: "signed-out", tries_left: null }, { status: 401 }),
    ),
  );
  vi.stubGlobal("fetch", fetched);
  return fetched;
};

/** The calls about rooms: the app also asks, when it opens, who's signed in. */
const roomCalls = (fetched: ReturnType<typeof answerWith>) =>
  fetched.mock.calls.filter(([path]) => path.startsWith("/api/rooms"));

const sent = (fetched: ReturnType<typeof answerWith>) =>
  JSON.parse(roomCalls(fetched)[0]?.[1].body as string) as unknown;

/** Anything that would tell someone where an age cut-off is. */
const hint = /\b1[0-9]\b|\b(old|older|young|younger|adults?|teens?|minors?)\b/i;

/** Anything that would tell someone that their age is why they're turned away. */
const why = /\b1[0-9]\b|\b(age|old|older|young|younger|adults?|teens?|minors?|born|birth)\b/i;

async function answerAge(month: string, year: string) {
  await userEvent.selectOptions(screen.getByLabelText("Month"), month);
  await userEvent.type(screen.getByLabelText("Year"), year);
  await userEvent.click(screen.getByRole("button", { name: "Continue" }));
}

describe("reading a month and year of birth", () => {
  const today = new Date(Date.UTC(2027, 4, 20));
  it.each([
    ["4", "2001", { year: 2001, month: 4 }],
    ["12", " 1990 ", { year: 1990, month: 12 }],
    ["5", "2027", { year: 2027, month: 5 }],
    ["1", "1907", { year: 1907, month: 1 }],
  ])("takes %s/%s", (month, year, born) => {
    expect(readBorn(month, year, today)).toEqual(born);
  });

  it.each([
    ["", "2001"],
    ["4", ""],
    ["13", "2001"],
    ["0", "2001"],
    ["4", "01"],
    ["4", "20o1"],
    ["6", "2027"],
    ["1", "2028"],
    ["12", "1906"],
  ])("refuses %s/%s", (month, year) => {
    expect(readBorn(month, year, today)).toBeUndefined();
  });
});

describe("a device turned away", () => {
  it("waits a day before it can try again", () => {
    const now = Date.UTC(2027, 4, 20);
    expect(isTurnedAway(now)).toBe(false);
    turnAway(now);
    expect(isTurnedAway(now + wait - 1)).toBe(true);
    expect(isTurnedAway(now + wait)).toBe(false);
    // It keeps nothing about the age that was given.
    expect(localStorage.getItem(ageKey)).toBe(JSON.stringify({ until: now + wait }));
  });

  it.each(["not json", "null", '{"until":"soon"}'])("survives damage: %s", (text) => {
    localStorage.setItem(ageKey, text);
    expect(isTurnedAway()).toBe(false);
  });
});

describe("joining from an invite link", () => {
  it("asks the age first, with no default and no hint, and is accessible", async () => {
    const { container } = await renderAt(`/online/${room}`);
    expect(screen.getByRole("heading", { level: 1, name: "Before you join" })).toBeVisible();
    expect(screen.getByRole("group", { name: "When were you born?" })).toBeVisible();
    expect(screen.getByLabelText("Month")).toHaveValue("");
    expect(screen.getByLabelText("Year")).toHaveValue("");
    expect(screen.getAllByRole("option")).toHaveLength(13);
    expect(screen.queryByLabelText("Your name")).toBeNull();
    expect(screen.getByRole("main").textContent).not.toMatch(hint);
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Choose a month");
    expect(screen.getByLabelText("Year")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByLabelText("Year")).toHaveAccessibleDescription(/Choose a month/);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("sends the month and year with the name, and moves the focus to the next step", async () => {
    const fetched = answerWith(201, { room, key: "k" });
    await renderAt(`/online/${room}`);
    await answerAge("April", "2001");
    const heading = screen.getByRole("heading", { level: 1, name: "Join the room" });
    await waitFor(() => expect(heading).toHaveFocus());
    await userEvent.type(screen.getByLabelText("Your name"), "Ana");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(roomCalls(fetched)).toHaveLength(1);
    expect(roomCalls(fetched)[0]?.[0]).toBe(`/api/rooms/${room}/people`);
    expect(sent(fetched)).toEqual({ who: { name: "Ana" }, born: { year: 2001, month: 4 } });
  });

  it("turns away someone too young without saying why, for a day", async () => {
    vi.useFakeTimers({ toFake: ["Date"], now: Date.UTC(2027, 4, 20) });
    answerWith(403, { reason: "refused" });
    const first = await renderAt(`/online/${room}`);
    await answerAge("May", "2020");
    await userEvent.type(screen.getByLabelText("Your name"), "Kit");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Sorry, you can't play here.");
    expect(screen.getByRole("main").textContent).not.toMatch(why);
    expect(screen.queryByLabelText("Month")).toBeNull();
    expect(await axeViolations(first.container)).toEqual([]);
    first.unmount();

    // Another room, or opening one, gets the same answer until the day is up.
    for (const path of [`/online/${"f".repeat(32)}`, "/online"]) {
      const again = await renderAt(path);
      expect(screen.getByRole("alert")).toHaveTextContent("Sorry, you can't play here.");
      again.unmount();
    }
    vi.setSystemTime(Date.UTC(2027, 4, 21, 0, 0, 1));
    await renderAt(`/online/${room}`);
    expect(screen.getByLabelText("Month")).toBeVisible();
  });

  it("turns someone away from a room whose audience doesn't include them, and no other", async () => {
    answerWith(403, { reason: "audience" });
    const first = await renderAt(`/online/${room}`);
    await answerAge("May", "2011");
    await userEvent.type(screen.getByLabelText("Your name"), "Kit");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Sorry, you can't join this room.");
    expect(screen.getByRole("main").textContent).not.toMatch(why);
    first.unmount();

    const back = await renderAt(`/online/${room}`);
    expect(screen.getByRole("alert")).toHaveTextContent("Sorry, you can't join this room.");
    back.unmount();
    await renderAt(`/online/${"f".repeat(32)}`);
    expect(screen.getByLabelText("Month")).toBeVisible();
  });

  it("asks again if the server can't take the date", async () => {
    answerWith(400, { reason: "bad-date" });
    await renderAt(`/online/${room}`);
    await answerAge("May", "1910");
    await userEvent.type(screen.getByLabelText("Your name"), "Kit");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("heading", { name: "Before you join" })).toBeVisible();
    expect(screen.getByRole("alert")).toHaveTextContent("Choose a month");
  });
});

describe("opening a room", () => {
  it("offers the rooms this device is in without asking the age again", async () => {
    rememberRoom({ room, key: "k", name: "Nia" });
    await renderAt("/online");
    expect(screen.getByLabelText("Month")).toBeVisible();
    expect(screen.getByRole("link", { name: "Room 0123, as Nia" })).toHaveAttribute(
      "href",
      `/online/${room}`,
    );
  });

  it("asks the age, then offers the instance's audiences, mixed first", async () => {
    const fetched = answerWith(201, { room, key: "k" });
    const { container } = await renderAt("/online");
    expect(screen.getByRole("heading", { level: 1, name: "Before you open a room" })).toBeVisible();
    await answerAge("April", "1990");
    const choice = screen.getByRole("combobox", { name: "Who is the room for?" });
    expect(choice).toHaveValue("mixed");
    expect(choice).toHaveAccessibleDescription(/can't be changed/);
    const options = screen.getAllByRole("option").map((o) => o.textContent);
    expect(options).toEqual(["Everyone 13 and over", "Adults only, 18 and over"]);
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.selectOptions(choice, "Adults only, 18 and over");
    await userEvent.type(screen.getByLabelText("Your name"), "Nia");
    await userEvent.click(screen.getByRole("button", { name: "Open a room" }));
    expect(roomCalls(fetched)[0]?.[0]).toBe("/api/rooms");
    expect(sent(fetched)).toEqual({
      who: { name: "Nia" },
      born: { year: 1990, month: 4 },
      audience: "adults-only",
      game: "werewolf",
      modifiers: [],
      spread_teams: false,
      without: [],
      rules: false,
    });
    // The instance offers one game, so there's nothing to choose.
    expect(screen.queryByLabelText("Which game?")).toBeNull();
  });

  it("never offers a room for teenagers only, which is for spaces", async () => {
    vi.stubGlobal("fetch", (path: string) =>
      Promise.resolve(
        path === "/api/instance"
          ? Response.json({
              rooms: { audience: "mixed" },
              safety: { minimum_age: 13, audiences: ["mixed", "teens-only"] },
              content: { enabled_games: ["low-tide"] },
            })
          : new Response(null, { status: 404 }),
      ),
    );
    await renderAt("/online");
    await answerAge("May", "1990");
    expect(await screen.findByText(/Everyone 13 and over/)).toBeVisible();
    expect(screen.queryByLabelText("Who is the room for?")).toBeNull();
    expect(screen.queryByText(/Teens only/)).toBeNull();
  });

  it("offers what the operator has chosen since the app was built", async () => {
    const chosen = {
      rooms: { audience: "adults-only" },
      safety: { minimum_age: 18, audiences: ["adults-only"] },
      content: { enabled_games: ["low-tide"] },
    };
    const sent: unknown[] = [];
    vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
      if (path === "/api/instance") return Promise.resolve(Response.json(chosen));
      if (path === "/api/rooms") sent.push(JSON.parse(init?.body as string));
      return Promise.resolve(Response.json({ reason: "refused" }, { status: 403 }));
    });
    await renderAt("/online");
    await answerAge("May", "1990");
    await userEvent.type(await screen.findByLabelText("Your name"), "Nia");
    expect(screen.queryByLabelText("Who is the room for?")).toBeNull();
    expect(screen.getByText(/Adults only/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Open a room" }));
    expect(sent).toEqual([expect.objectContaining({ audience: "adults-only", game: "low-tide" })]);
  });

  it("offers a game for adults only in a room for them alone, and says what's in it", async () => {
    const facts = builtInGames.find(({ id }) => id === "low-tide");
    if (!facts) throw new Error("no such game");
    const words = {
      games: [{ ...facts, id: "lantern", title: "x", rating: "adult", contains: ["horror"] }],
      text: { en: "x = Lantern" },
    } as const;
    registerWords("sha256:adult", words);
    const now = {
      rooms: { audience: "mixed" },
      safety: { minimum_age: 13, audiences: ["mixed", "adults-only"] },
      content: { enabled_games: ["werewolf", "lantern"], packs: ["sha256:adult"] },
    };
    vi.stubGlobal("fetch", (path: string) =>
      Promise.resolve(
        path === "/api/instance" ? Response.json(now) : new Response(null, { status: 404 }),
      ),
    );
    await renderAt("/online");
    await answerAge("April", "1990");
    expect(await screen.findByText("Some games here are only for rooms for adults.")).toBeVisible();
    expect(screen.queryByLabelText("Which game?")).toBeNull();
    const audience = screen.getByLabelText("Who is the room for?");
    await userEvent.selectOptions(audience, "Adults only, 18 and over");
    await userEvent.selectOptions(screen.getByLabelText("Which game?"), "Lantern");
    expect(screen.getByText("Suitable for: Adults only. Contains: Horror.")).toBeVisible();
    // Changing their mind about the room takes the game away again.
    await userEvent.selectOptions(audience, "Everyone 13 and over");
    expect(screen.queryByText(/Suitable for/)).toBeNull();
  });

  it("says when the age doesn't fit the audience chosen, so another can be", async () => {
    answerWith(403, { reason: "audience" });
    await renderAt("/online");
    await answerAge("April", "2011");
    const choice = screen.getByLabelText("Who is the room for?");
    await userEvent.selectOptions(choice, "Adults only, 18 and over");
    await userEvent.type(screen.getByLabelText("Your name"), "Nia");
    await userEvent.click(screen.getByRole("button", { name: "Open a room" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("You can't open a room for that.");
    expect(choice).toBeVisible();
  });

  it("skips the age screen and collapses identity when signed in with a profile name", async () => {
    const account = {
      id: "a1",
      born: { year: 1990, month: 4 },
      profile: {
        name: "Scott",
        pronouns: "he/him",
        pronouns_for: "everyone",
        picture: null,
      },
      methods: [],
      rooms: [],
    };
    const fetched = vi.fn<(path: string, init?: RequestInit) => Promise<Response>>((path) => {
      if (path === "/api/account") return Promise.resolve(Response.json(account));
      if (path === "/api/rooms") {
        return Promise.resolve(Response.json({ room, key: "k" }, { status: 201 }));
      }
      return Promise.resolve(new Response(null, { status: 404 }));
    });
    vi.stubGlobal("fetch", fetched);
    rememberRoom({ room, key: "k", name: "Scott" });

    const { container } = await renderAt("/online");
    expect(await screen.findByText("Opening as Scott (he/him)")).toBeVisible();
    expect(screen.queryByLabelText("Month")).toBeNull();
    expect(screen.queryByLabelText("Your name")).toBeNull();
    expect(screen.getByRole("heading", { name: "Already in a room" })).toBeVisible();
    expect(screen.getByText("Defaults")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    // Opening "Game and table options" updates the changed badge live.
    await userEvent.click(screen.getByText("Game and table options"));
    await userEvent.click(screen.getByRole("checkbox", { name: "Spread teams around" }));
    expect(screen.getByText("1 changed")).toBeVisible();

    // Toggling "Change for this room" reveals the editable name/pronouns inputs.
    await userEvent.click(screen.getByRole("button", { name: "Change for this room" }));
    expect(screen.getByLabelText("Your name")).toHaveValue("Scott");
    expect(screen.getByLabelText(/^Your pronouns/)).toHaveValue("he/him");
    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.queryByLabelText("Your name")).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Open a room" }));
    const opened = fetched.mock.calls.find(([path]) => path === "/api/rooms");
    const body = JSON.parse(opened?.[1]?.body as string) as Record<string, unknown>;
    expect(body).not.toHaveProperty("born");
    expect(body).toMatchObject({
      who: { name: "Scott", pronouns: "he/him" },
      spread_teams: true,
    });
  });

  it("skips the age screen when joining while signed in and expands inputs on name refusal", async () => {
    const account = {
      id: "a1",
      born: { year: 1990, month: 4 },
      profile: {
        name: "Scott",
        pronouns: null,
        pronouns_for: "everyone",
        picture: null,
      },
      methods: [],
      rooms: [],
    };
    let tries = 0;
    const fetched = vi.fn<(path: string, init?: RequestInit) => Promise<Response>>((path) => {
      if (path === "/api/account") return Promise.resolve(Response.json(account));
      if (path === `/api/rooms/${room}/people`) {
        tries += 1;
        return tries === 1
          ? Promise.resolve(Response.json({ reason: "name-taken" }, { status: 409 }))
          : Promise.resolve(Response.json({ room, key: "k" }, { status: 201 }));
      }
      return Promise.resolve(new Response(null, { status: 404 }));
    });
    vi.stubGlobal("fetch", fetched);

    const { container } = await renderAt(`/online/${room}`);
    expect(await screen.findByText("Joining as Scott")).toBeVisible();
    expect(screen.queryByLabelText("Month")).toBeNull();
    expect(screen.queryByLabelText("Your name")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("or one like it");
    expect(screen.getByLabelText("Your name")).toBeVisible();
    const first = fetched.mock.calls.find(([path]) => path === `/api/rooms/${room}/people`);
    expect(JSON.parse(first?.[1]?.body as string)).not.toHaveProperty("born");
  });
});

describe("the lobby", () => {
  const lobby = (audience: Lobby["audience"]): Lobby => ({
    you: 1,
    narrator: { id: 0, name: "Nia", connected: true },
    players: [{ id: 1, name: "Ana", connected: true }],
    least: 5,
    most: 15,
    game: "werewolf",
    audience,
  });

  it.each([
    ["mixed", "Everyone 13 and over"],
    ["adults-only", "Adults only, 18 and over"],
  ] as const)("says who a %s room is for", (audience, words) => {
    renderInApp(
      <LobbyScreen
        room={room}
        lobby={lobby(audience)}
        ask={vi.fn()}
        notice={null}
        onReport={() => undefined}
      />,
    );
    expect(screen.getByText(`Who it's for: ${words}.`)).toBeVisible();
  });
});
