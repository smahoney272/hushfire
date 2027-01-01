import { axeViolations } from "@hushfire/ui/testing";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { instance } from "../instance";
import type { SpaceRefused } from "../spaces/generated/protocol";
import { renderAt } from "../test/render";
import { joinedRooms, roomsKey } from "../room/keys";
import { anything, wantedIn } from "./choices";
import type {
  HostView,
  ListingView,
  Reason,
  SavedSearch,
  Search,
  SeatView,
  SeriesView,
  KeepingTemplate,
  Template,
} from "./generated/protocol";

const { rooms, accounts } = structuredClone(instance);

/** A refusal, as `answers` gives one. */
class No {
  constructor(readonly reason: SpaceRefused) {}
}

/** An answer that can be nothing at all, as JSON. */
class Answer {
  constructor(readonly body: unknown) {}
}

/** A report that was kept. */
class Made {
  constructor(readonly report: string) {}
}

let sent: [string, unknown][];
/** The searches they saved. */
let searches: SavedSearch[] = [];
/** The games they have a chair in. */
let seats: ListingView[] = [];
/** The rooms they're in. */
let inRooms: { room: string; name: string }[] = [];
/** Who's coming to one they run. */
let coming: SeatView[] = [];

/** What they kept to list again. */
let templates: Template[] = [];
/** The games they run that repeat. */
let series: SeriesView[] = [];

/** Answers each path, for someone signed in. */
function server(answers: (path: string) => unknown) {
  sent = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/account") {
      const profile = { name: null, pronouns: null, pronouns_for: "everyone", picture: null };
      const account = {
        id: "id-ana",
        age_band: "18+",
        age_asked: null,
        country: null,
        methods: [],
        recovery_codes_left: 0,
        team: null,
        banned: false,
        unseen: 0,
        profile,
        photo: null,
      };
      return Promise.resolve(Response.json(account));
    }
    if (path === "/api/setup") return Promise.resolve(Response.json({ open: false }));
    if (path === "/api/searches" && !init?.body) return Promise.resolve(Response.json(searches));
    if (path === "/api/account/rooms") return Promise.resolve(Response.json(inRooms));
    if (path === "/api/series") return Promise.resolve(Response.json(series));
    if (path === "/api/seats") return Promise.resolve(Response.json(seats));
    if (path.endsWith("/seats")) return Promise.resolve(Response.json(coming));
    if (path.endsWith("/templates") && !init?.body)
      return Promise.resolve(Response.json({ publishes: true, templates }));
    if (init?.body) sent.push([path, JSON.parse(init.body as string)]);
    const answer = answers(path);
    if (answer instanceof No) {
      return Promise.resolve(Response.json({ reason: answer.reason }, { status: 409 }));
    }
    if (answer instanceof Answer) return Promise.resolve(Response.json(answer.body));
    if (answer instanceof Made) {
      return Promise.resolve(Response.json(answer, { status: 201 }));
    }
    if (answer === null) return Promise.resolve(new Response(null, { status: 204 }));
    return Promise.resolve(Response.json(answer));
  });
}

/** So many hours after noon today, which is when these tests run. */
const noon = () => new Date().setHours(12, 0, 0, 0) / 1000;
const after = (hours: number) => noon() + hours * 60 * 60;

const listing = (id: string, change: Partial<ListingView> = {}): ListingView => ({
  id,
  starts_at: after(2),
  says: {
    title: "Night of Ash",
    about: "New players welcome.",
    game: "werewolf",
    minutes: 90,
    seats: 12,
    narrated: true,
    talking: "either",
    experience: "new",
    taking: "instant",
    language: "de",
    comforts: ["captions", "text-only"],
    questions: [],
    standby: 0,
    late: false,
    lets_go: false,
  },
  page_opens: false,
  stream_opens: false,
  live: false,
  featured: false,
  features: false,
  by: "Nia",
  space: "Night Owls",
  group: null,
  audience: "mixed",
  mine: false,
  free: 9,
  waiting: 0,
  way: "instant",
  turn: null,
  until: null,
  standby: 0,
  stands_by: false,
  still_coming: null,
  answer_by: null,
  late_to_leave: false,
  kudos: [],
  late_hours: 24,
  weeks: null,
  regular: false,
  trusted: false,
  follows: [],
  called: null,
  room: null,
  address: null,
  seat: null,
  ...change,
});
const titled = (id: string, title: string, change: Partial<ListingView> = {}) => {
  const made = listing(id, change);
  return { ...made, says: { ...made.says, title } };
};

/** What a search finds, each for the same reasons. */
const finds = (listings: ListingView[], next: string | null = null, why: Reason[] = []) => ({
  listings: listings.map((listing) => ({ listing, why })),
  next,
});
const FIND = "/api/listings/find";
/** What the last search was for. */
const search = () => sent.filter(([path]) => path === FIND).at(-1)?.[1] as Search;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(noon() * 1000) });
  instance.rooms = { ...rooms, online: "public" };
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  localStorage.removeItem(roomsKey);
  searches = [];
  seats = [];
  coming = [];
  inRooms = [];
  vi.useRealTimers();
  vi.unstubAllGlobals();
  instance.rooms = rooms;
  instance.accounts = accounts;
});

describe("finding a game", () => {
  it("shows each day's games, with everything its drawing shows in words", async () => {
    server(() =>
      finds([
        listing("l1"),
        titled("l2", "Embers", { starts_at: after(26), group: "Quiet table" }),
        titled("l3", "Mine", { starts_at: after(24 * 5), mine: true }),
      ]),
    );
    const { container } = await renderAt("/games?by=soonest");
    expect(await screen.findByText("3 games")).toBeVisible();
    expect(search().order).toBe("soonest");
    const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(headings.slice(0, 3)).toEqual(["Choose which games to see", "Today", "Tomorrow"]);
    expect(headings).toHaveLength(4);
    expect(screen.queryByText(/^Why it's here/)).toBeNull();
    const first = within(
      screen.getAllByRole("listitem").find((li) => li.matches(".directory__game")) as HTMLElement,
    );
    expect(first.getByRole("link", { name: "Night of Ash" })).toHaveAttribute("href", "/games/l1");
    expect(first.getByRole("link")).toHaveAttribute("lang", "de");
    expect(first.getByText("9 of 12 chairs are free")).toBeVisible();
    expect(first.getByText(/^Today, .*, in 2 hours$/)).toBeVisible();
    expect(first.getByText(/Nia is the Narrator/)).toBeVisible();
    expect(first.getByText(/In German\.$/)).toBeVisible();
    const tags = within(first.getByRole("list", { name: "Easier to play" })).getAllByRole(
      "listitem",
    );
    expect(tags.map((tag) => tag.textContent)).toEqual(["Can be played by typing", "Captions"]);
    expect(screen.getAllByText("You listed this")).toHaveLength(1);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("shows them as a table, and the address keeps that", async () => {
    server(() => finds([listing("l1")], null, ["day"]));
    const { container, history } = await renderAt("/games");
    await userEvent.click(await screen.findByLabelText("A table"));
    expect(await screen.findByRole("rowheader", { name: /Night of Ash/ })).toBeVisible();
    expect(history.location.search).toBe("?as=list");
    expect(screen.getByRole("columnheader", { name: "Why it's here" })).toBeVisible();
    // Showing them another way isn't looking again.
    expect(sent).toHaveLength(1);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("adds the next games, and goes to the first of them", async () => {
    server(() =>
      search().after === "100.l1"
        ? finds([titled("l2", "Embers")])
        : finds([listing("l1")], "100.l1"),
    );
    await renderAt("/games");
    expect(await screen.findByText("The next game")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Show more games" }));
    await waitFor(() => expect(screen.getByRole("link", { name: "Embers" })).toHaveFocus());
    expect(screen.getByRole("link", { name: "Night of Ash" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Show more games" })).toBeNull();
  });

  it("puts what fits best first, and says why each is there", async () => {
    server(() => finds([listing("l1")], null, ["language", "day", "hour"]));
    const { container } = await renderAt("/games");
    expect(await screen.findByRole("heading", { name: "What fits best" })).toBeVisible();
    expect(
      screen.getByText(
        "Why it's here: it's in your language, it starts within a day, and it starts at a good time of day where you are.",
      ),
    ).toBeVisible();
    expect(search()).toEqual({
      wanted: wantedIn(anything),
      order: "fit",
      language: "en",
      utc_offset: 0 - new Date().getTimezoneOffset(),
      after: null,
    });
    expect(await axeViolations(container)).toEqual([]);
  });

  it("looks for what someone chose, and keeps it out of the address", async () => {
    server(() => finds([listing("l1")]));
    const { container, history } = await renderAt("/games");
    await userEvent.type(await screen.findByLabelText("Words to look for"), " ash ");
    await userEvent.selectOptions(screen.getByLabelText("When it starts"), "Tomorrow");
    await userEvent.click(screen.getByText("More to choose"));
    await userEvent.selectOptions(
      screen.getByLabelText("How long it can last"),
      "1 hour, 30 minutes or less",
    );
    await userEvent.selectOptions(screen.getByLabelText("Who runs it"), "The Narrator");
    await userEvent.selectOptions(screen.getByLabelText("What it costs"), "Nothing");
    await userEvent.selectOptions(screen.getByLabelText("How people talk"), "In writing");
    await userEvent.selectOptions(screen.getByLabelText("Language"), "German");
    await userEvent.selectOptions(
      screen.getByLabelText("Who it's for"),
      "Adults only, 18 and over",
    );
    await userEvent.click(screen.getByLabelText("Screen reader users welcome"));
    expect(await axeViolations(container)).toEqual([]);
    // Nothing is looked for until they ask.
    expect(sent).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Show me these" }));
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(search().wanted).toEqual({
      words: "ash",
      free: false,
      in_person: null,
      costs: false,
      when: "tomorrow",
      from: null,
      until: null,
      game: null,
      minutes: 90,
      narrated: true,
      talking: "text",
      experience: null,
      taking: null,
      language: "de",
      comforts: ["screen-reader"],
      audience: "adults-only",
    });
    expect(history.location.search).toBe("");
    expect(await screen.findByText(/^Why it's here: it's everything you asked for/)).toBeVisible();

    // They're still chosen after going to one and back.
    await userEvent.click(screen.getByRole("link", { name: "Night of Ash" }));
    await waitFor(() => expect(history.location.pathname).toBe("/games/l1"));
    history.back();
    expect(await screen.findByLabelText("Words to look for")).toHaveValue("ash");
    expect(screen.getByLabelText("Screen reader users welcome")).toBeChecked();
    await userEvent.click(await screen.findByRole("button", { name: "Show me all of them" }));
    await waitFor(() => expect(search().wanted.words).toBe(""));
    expect(search().wanted.comforts).toEqual([]);
  });

  it("puts a month's games on a calendar, and goes no further than one can be listed", async () => {
    vi.setSystemTime(new Date(2027, 0, 6, 12));
    const at = (month: number, day: number) => new Date(2027, month, day, 19, 30).getTime() / 1000;
    server(() =>
      finds(
        search().wanted.from === at(0, 1) - 19.5 * 60 * 60
          ? [
              listing("l1", { starts_at: at(0, 6) }),
              titled("l2", "Embers", { starts_at: at(0, 31) }),
            ]
          : [],
      ),
    );
    const { container, history } = await renderAt("/games");
    await userEvent.click(await screen.findByLabelText("Words to look for"));
    await waitFor(() => expect(search().order).toBe("fit"));
    history.push("/games?as=calendar");
    expect(await screen.findByText("2 games this month")).toBeVisible();
    const month = within(screen.getByRole("table", { name: "January 2027" }));
    expect(month.getAllByRole("columnheader")).toHaveLength(7);
    const today = month.getByRole("cell", { name: /^6, today/ });
    expect(today).toHaveAttribute("aria-current", "date");
    expect(within(today).getByRole("link", { name: "Night of Ash" })).toHaveAttribute(
      "href",
      "/games/l1",
    );
    expect(month.getByRole("cell", { name: /^31 7:30/ })).toHaveTextContent("Embers");
    expect(search()).toMatchObject({
      order: "soonest",
      wanted: {
        from: new Date(2027, 0, 1).getTime() / 1000,
        until: new Date(2027, 1, 1).getTime() / 1000,
      },
    });
    expect(screen.queryByRole("link", { name: /^Back to/ })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);

    for (const name of ["February 2027", "March 2027", "April 2027"]) {
      await userEvent.click(screen.getByRole("link", { name: `On to ${name}` }));
      expect(await screen.findByRole("table", { name })).toBeVisible();
    }
    expect(await screen.findByText(/^No games are listed in this month/)).toBeVisible();
    expect(history.location.search).toBe("?as=calendar&month=2027-04");
    expect(screen.queryByRole("link", { name: /^On to/ })).toBeNull();
    expect(screen.getByRole("link", { name: "Back to March 2027" })).toBeVisible();
  });

  it("saves them for a calendar app", async () => {
    const files: Blob[] = [];
    vi.stubGlobal(
      "URL",
      Object.assign(URL, {
        createObjectURL: (file: Blob) => (files.push(file), "blob:x"),
        revokeObjectURL: () => undefined,
      }),
    );
    server(() => finds([listing("l1"), titled("l2", "Embers")]));
    await renderAt("/games");
    await userEvent.click(
      await screen.findByRole("button", { name: "Save these 2 to my calendar" }),
    );
    const [file] = files;
    expect(file?.type).toMatch(/^text\/calendar/);
    const text = await file?.text();
    expect(text?.match(/^SUMMARY:.*$/gm)).toHaveLength(2);
    expect(text?.match(/^TRIGGER:-PT60M\r?$/gm)).toHaveLength(2);
    await userEvent.selectOptions(screen.getByLabelText("Remind me"), "Don't remind me");
    await userEvent.click(screen.getByRole("button", { name: "Save these 2 to my calendar" }));
    expect(await files[1]?.text()).not.toContain("VALARM");
  });

  it("says when nothing is all of what they chose", async () => {
    server(() => (search().wanted.words ? finds([]) : finds([listing("l1")])));
    await renderAt("/games");
    await userEvent.type(await screen.findByLabelText("Words to look for"), "embers{Enter}");
    expect(await screen.findByText(/^No game is all of that/)).toBeVisible();
    expect(screen.queryByRole("link", { name: "Night of Ash" })).toBeNull();
  });

  it("says when there are none, and asks someone without an account to sign in", async () => {
    server(() => finds([]));
    const { unmount } = await renderAt("/games");
    expect(await screen.findByText("Nobody has listed a game yet. Look again soon.")).toBeVisible();
    unmount();
    server(() => new No("signed-out"));
    await renderAt("/games");
    const main = within(screen.getByRole("main"));
    expect(await main.findByRole("link", { name: "Sign in" })).toBeVisible();
  });

  it("isn't there unless the instance has it", async () => {
    instance.rooms = { ...rooms, online: "invite_only" };
    server(() => finds([listing("l1")]));
    for (const path of ["/games", "/games/l1", "/spaces/s1/list-game"]) {
      const { unmount } = await renderAt(path);
      expect(await screen.findByText("Games aren't listed for everyone here.")).toBeVisible();
      expect(screen.queryByRole("link", { name: "Find a game" })).toBeNull();
      unmount();
    }
  });
});

describe("a listing", () => {
  it("says everything about a game", async () => {
    const kudos = [{ kind: "great-narrator" as const, count: 10 }];
    server(() => listing("l1", { group: "Quiet table", kudos, trusted: true }));
    const { container } = await renderAt("/games/l1");
    expect(await screen.findByRole("heading", { level: 1, name: "Night of Ash" })).toBeVisible();
    for (const words of [
      "Night Owls trusts Nia to run its games",
      "What Nia was thanked for",
      "Running the game well (10 or more people)",
      "About 1 hour, 30 minutes",
      "Quiet table, in Night Owls",
      "New players, who'll be taught",
      "Speech is written out as people talk.",
    ]) {
      expect(screen.getByText(words)).toBeVisible();
    }
    expect(screen.queryByRole("link", { name: "Change it" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says what it costs, and gives the page to pay at as a link only where links work", async () => {
    const { says } = listing("l1");
    const page = "https://shop.example.org/supper";
    const paid = { ...says, cost: { price: "£4", page } };
    server(() => listing("l1", { says: paid }));
    const { container, unmount } = await renderAt("/games/l1");
    expect(await screen.findByRole("heading", { name: "It costs £4" })).toBeVisible();
    expect(screen.getByText(/^You pay Nia on a page of their own, not here/)).toBeVisible();
    expect(screen.getByText(page)).toBeVisible();
    expect(screen.queryByRole("link", { name: page })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    unmount();

    server(() => listing("l1", { says: paid, page_opens: true }));
    await renderAt("/games/l1");
    const link = await screen.findByRole("link", { name: page });
    expect(link).toHaveAttribute("href", page);
    expect(link).toHaveAttribute("rel", "noopener noreferrer nofollow");
  });

  it("says where a streamed game can be watched, and that it's on now", async () => {
    const { says } = listing("l1");
    const stream = "https://video.example.org/nia";
    server(() => listing("l1", { says: { ...says, stream } }));
    const { container, unmount } = await renderAt("/games/l1");
    expect(await screen.findByRole("heading", { name: "Is it streamed?" })).toBeVisible();
    expect(screen.getByText(/People there may see and hear everyone who plays\.$/)).toBeVisible();
    expect(screen.getByText(stream)).toBeVisible();
    expect(screen.queryByRole("link", { name: stream })).toBeNull();
    expect(screen.queryByText("Live now")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    unmount();

    server(() =>
      listing("l1", {
        says: { ...says, stream },
        stream_opens: true,
        live: true,
        starts_at: after(-1),
      }),
    );
    await renderAt("/games/l1");
    expect(await screen.findByRole("heading", { name: "Watch it now" })).toBeVisible();
    expect(screen.getByText("Live now")).toBeVisible();
    expect(screen.getByRole("link", { name: stream })).toHaveAttribute("href", stream);
  });

  it("is featured by whoever changes the settings of where it is, and explains how to play", async () => {
    let featured = false;
    server((path) => {
      if (path.endsWith("/featured")) {
        ({ on: featured } = sent.at(-1)?.[1] as { on: boolean });
        return null;
      }
      return listing("l1", { features: true, featured });
    });
    const { container } = await renderAt("/games/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Feature this game" }));
    expect(await screen.findByText("Featured by Night Owls")).toBeVisible();
    expect(sent).toEqual([["/api/listings/l1/featured", { on: true }]]);
    expect(screen.getByRole("button", { name: "Stop featuring this game" })).toBeVisible();
    await userEvent.click(screen.getByText("New to this? How to play"));
    expect(screen.getByText(/runs the game and isn't playing\./)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("isn't featured by anyone else", async () => {
    server(() => listing("l1", { featured: true }));
    await renderAt("/games/l1");
    expect(await screen.findByText("Featured by Night Owls")).toBeVisible();
    expect(screen.queryByRole("button", { name: /featur/i })).toBeNull();
  });

  it("says roughly where a game in person is", async () => {
    const { says } = listing("l1");
    server(() => listing("l1", { audience: "adults-only", says: { ...says, area: "Leeds" } }));
    await renderAt("/games/l1");
    expect(await screen.findByText("In person, in Leeds")).toBeVisible();
  });

  it("says no more than that when there's none to see", async () => {
    server(() => new No("not-found"));
    await renderAt("/games/l1");
    expect(await screen.findByRole("alert")).toHaveTextContent("There's no such game to see.");
    expect(screen.getByRole("link", { name: "See all the games" })).toBeVisible();
  });

  it("can be reported by anyone but whoever made it", async () => {
    let mine = false;
    const nias = () => listing("l1", { mine });
    server((path) => (path.endsWith("/report") ? new Made("r1") : nias()));
    const { container, unmount } = await renderAt("/games/l1");
    await userEvent.click(await screen.findByText("Report this listing"));
    expect(screen.getByText(/Nia isn't told who reported it/)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "spam");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Send the report" }));
    expect(await screen.findByRole("link", { name: /^your report/ })).toHaveAttribute(
      "href",
      expect.stringContaining("r1"),
    );
    expect(sent).toEqual([["/api/listings/l1/report", { category: "spam", words: "" }]]);
    unmount();

    mine = true;
    await renderAt("/games/l1");
    await screen.findByRole("heading", { name: "You listed this" });
    expect(screen.queryByText("Report this listing")).toBeNull();
  });

  it("can be taken down by whoever made it", async () => {
    server((path) =>
      path.endsWith("/remove") ? null : path === FIND ? finds([]) : listing("l1", { mine: true }),
    );
    const { history } = await renderAt("/games/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Take it down" }));
    await userEvent.click(screen.getByRole("button", { name: "Yes, take it down" }));
    await waitFor(() => expect(history.location.pathname).toBe("/games"));
    expect(sent[0]).toEqual(["/api/listings/l1/remove", {}]);
  });

  it("can be changed by whoever made it", async () => {
    const mine = listing("l1", { mine: true });
    server((path) => (sent.length > 0 && path === "/api/listings/l1" ? null : mine));
    await renderAt("/games/l1/change");
    const name = await screen.findByLabelText("What to call it");
    expect(name).toHaveValue("Night of Ash");
    await userEvent.clear(name);
    await userEvent.type(name, "Embers");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent).toEqual([
      ["/api/listings/l1", { starts_at: mine.starts_at, says: { ...mine.says, title: "Embers" } }],
    ]);
  });
});

describe("a chair in a game", () => {
  it("can be taken with a name and a note, and given up", async () => {
    let game = listing("l1");
    let refuse = true;
    server((path) => {
      if (path.endsWith("/seat")) {
        if (refuse) return new No("no-free-seat");
        game = listing("l1", { free: 8, seat: "playing" });
        return { seat: "playing" };
      }
      if (path.endsWith("/leave")) {
        game = listing("l1");
        return null;
      }
      return game;
    });
    const { container } = await renderAt("/games/l1");
    const name = await screen.findByLabelText("What to call you there");
    await userEvent.type(name, "Sol");
    await userEvent.type(screen.getByLabelText("A note for Nia (optional)"), "I'm new.");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Take a chair" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Someone took the last chair.");
    refuse = false;
    await userEvent.click(screen.getByRole("button", { name: "Take a chair" }));
    expect(await screen.findByText("You have a chair in this game.")).toBeVisible();
    expect(sent.at(-1)).toEqual([
      "/api/listings/l1/seat",
      { called: "Sol", note: "I'm new.", answers: [] },
    ]);
    expect(screen.getByText("8 of 12 chairs are free")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Give up my chair" }));
    expect(screen.getByRole("heading", { name: "Your chair" })).toHaveFocus();
    expect(await screen.findByRole("button", { name: "Take a chair" })).toBeVisible();
  });

  it("is asked for where whoever runs it chooses, and says how that's going", async () => {
    const { says } = listing("l1");
    let change: Partial<ListingView> = {
      way: "request",
      says: { ...says, taking: "members", questions: ["Played before?", "All evening?"] },
    };
    server(() => listing("l1", change));
    const asks = await renderAt("/games/l1");
    const ask = await screen.findByRole("button", { name: "Ask for a chair" });
    await userEvent.type(screen.getByLabelText("What to call you there"), "Sol");
    const questions = within(screen.getByRole("group", { name: "Nia asks (optional)" }));
    await userEvent.type(questions.getByLabelText("All evening?"), "Until 10.");
    expect(await axeViolations(asks.container)).toEqual([]);
    await userEvent.click(ask);
    expect(sent.at(-1)).toEqual([
      "/api/listings/l1/seat",
      {
        called: "Sol",
        note: "",
        answers: [
          { question: "Played before?", answer: "" },
          { question: "All evening?", answer: "Until 10." },
        ],
      },
    ]);
    asks.unmount();
    for (const [now, words] of [
      [{ seat: "asked" }, "You've asked for a chair. Nia hasn't answered yet."],
      [{ seat: "refused" }, "There isn't a chair for you in this game."],
    ] as const) {
      change = now;
      const { unmount } = await renderAt("/games/l1");
      expect(await screen.findByText(words)).toBeVisible();
      expect(screen.queryByLabelText("What to call you there")).toBeNull();
      unmount();
    }
  });

  it("can be waited for when there's none, and taken when one's kept for them", async () => {
    let game = listing("l1", { free: 0, waiting: 1 });
    let late = true;
    server((path) => {
      if (path.endsWith("/seat"))
        game = listing("l1", { free: 0, waiting: 2, seat: "waiting", turn: 2 });
      else if (path.endsWith("/take-offer")) {
        if (late) return new No("offer-over");
        game = listing("l1", { free: 0, seat: "playing" });
      } else return game;
      return { seat: game.seat };
    });
    const { container, unmount } = await renderAt("/games/l1");
    const says = async (words: RegExp) =>
      expect(
        await within(await screen.findByRole("region", { name: "Your chair" })).findByText(words),
      ).toBeVisible();
    await says(/^Every chair is taken, and 1 person is waiting for one\. You can wait too\.$/);
    expect(screen.getByText("1 person is waiting for one")).toBeVisible();
    await userEvent.type(screen.getByLabelText("What to call you there"), "Sol");
    await userEvent.click(screen.getByRole("button", { name: "Wait for a chair" }));
    await says(/you're number 2 in line/);
    expect(screen.getByRole("button", { name: "Stop waiting" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    unmount();

    game = listing("l1", { free: 0, seat: "offered", until: noon() + 90 * 60 });
    const offered = await renderAt("/games/l1");
    await says(/Take it by this time: Today, 1:30 PM\.$/);
    expect(await axeViolations(offered.container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Take a chair" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("That chair isn't kept for you");
    late = false;
    await userEvent.click(screen.getByRole("button", { name: "Take a chair" }));
    await says(/^You have a chair in this game\.$/);
    offered.unmount();

    // Someone who was too late can wait again.
    game = listing("l1", { free: 0, seat: "missed" });
    await renderAt("/games/l1");
    await says(/^Time ran out on the chair kept for you\. Every chair is taken\. Wait/);
    expect(screen.getByRole("button", { name: "Wait for a chair" })).toBeVisible();
  });

  it("has to be said to be still wanted, once the game is near", async () => {
    let game = listing("l1", { seat: "playing", still_coming: false, answer_by: after(1) });
    server((path) => {
      if (!path.endsWith("/coming")) return game;
      game = listing("l1", { seat: "playing", still_coming: true });
      return null;
    });
    const { container } = await renderAt("/games/l1");
    expect(
      await screen.findByText(/Are you still coming\? Say so by this time.*: Today, 1:00 PM\.$/),
    ).toBeVisible();
    expect(screen.getByRole("button", { name: "Give up my chair" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "I'm still coming" }));
    expect(await screen.findByText(/You've said you're still coming\.$/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "I'm still coming" })).toBeNull();
    expect(sent).toEqual([["/api/listings/l1/coming", {}]]);
  });

  it("can be stood by for from the line, and leads to the room at the start", async () => {
    const { says } = listing("l1");
    const wants = {
      free: 0,
      waiting: 2,
      turn: 1,
      seat: "waiting",
      says: { ...says, standby: 1 },
    } as const;
    let game = listing("l1", wants);
    server((path) => {
      if (!path.endsWith("/standby")) return game;
      const on = !game.stands_by;
      game = listing("l1", { ...wants, stands_by: on, standby: on ? 1 : 0 });
      return null;
    });
    const { container, unmount } = await renderAt("/games/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Stand by" }));
    expect(await screen.findByText(/You're standing by, so come at the start\./)).toBeVisible();
    expect(screen.getByRole("heading", { name: "Your chair" })).toHaveFocus();
    expect(screen.getByText("1 person is standing by")).toBeVisible();
    expect(screen.getByRole("heading", { name: "The game's room" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Stop standing by" }));
    expect(await screen.findByRole("button", { name: "Stand by" })).toBeVisible();
    expect(screen.queryByRole("heading", { name: "The game's room" })).toBeNull();
    expect(sent.map(([, body]) => body)).toEqual([{ on: true }, { on: false }]);
    unmount();

    // Someone else does already.
    game = listing("l1", { ...wants, standby: 1 });
    await renderAt("/games/l1");
    expect(await screen.findByRole("button", { name: "Stop waiting" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Stand by" })).toBeNull();
  });

  it("goes to those who wait, as whoever runs the game sees", async () => {
    coming = (["playing", "offered", "waiting", "asked"] as const).map((state, at) => ({
      id: `t${at}`,
      called: ["Bo", "Cai", "Sol", "Eve"][at] ?? "",
      note: "",
      answers: [],
      state,
      regular: false,
      standby: state === "waiting",
      still_coming: state === "playing" ? false : null,
      turnout: null,
      record: null,
      until: state === "offered" ? noon() + 90 * 60 : null,
    }));
    const { says } = listing("l1");
    server(() => listing("l1", { mine: true, free: 0, waiting: 1, says: { ...says, seats: 2 } }));
    const { container } = await renderAt("/games/l1");
    const kept = within(await screen.findByRole("list", { name: "Being kept a chair" }));
    expect(kept.getByText("Kept until this time: Today, 1:30 PM")).toBeVisible();
    const waits = within(screen.getByRole("list", { name: "Waiting for a chair" }));
    expect(waits.getByRole("button", { name: "Say no to Sol" })).toBeVisible();
    expect(waits.getByText(/standing by/)).toBeVisible();
    expect(screen.getByText(/^Bo/).closest("p")).toHaveTextContent(
      "Bo (hasn't said they're still coming)",
    );
    expect(kept.queryByText(/standing by/)).toBeNull();
    // There's no chair to give, so saying yes means waiting too.
    expect(screen.getByRole("button", { name: "Put Eve on the waitlist" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("can be taken at once by someone who's invited, or turned down", async () => {
    let game = listing("l1", { free: 3, seat: "invited" });
    server((path) => {
      if (path.endsWith("/leave")) game = listing("l1", { free: 3 });
      return path.endsWith("/leave") ? null : game;
    });
    const { container } = await renderAt("/games/l1/invited/abc");
    expect(await screen.findByText(/^Nia has invited you\. There's a chair free\./)).toBeVisible();
    expect(sent[0]).toEqual(["/api/listings/l1/invited/abc", {}]);
    expect(screen.getByRole("button", { name: "Take a chair" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "No, thanks" }));
    expect(await screen.findByText(/^There's a chair free\./)).toBeVisible();
  });

  it("isn't reached by a link that has stopped", async () => {
    server(() => new No("not-found"));
    const { container } = await renderAt("/games/l1/invited/abc");
    expect(await screen.findByRole("alert")).toHaveTextContent("This link doesn't work.");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("is offered to people by name or by a link, by whoever runs the game", async () => {
    let invitations = {
      people: [
        { id: "m1", name: "Bo" },
        { id: "m2", name: "Cai" },
      ],
      invite: null as string | null,
    };
    server((path) => {
      if (path.endsWith("/invitations")) return invitations;
      if (path.endsWith("/link")) invitations = { ...invitations, invite: "abc" };
      else if (path.endsWith("/invite")) {
        invitations = { ...invitations, people: invitations.people.slice(0, 1) };
      } else return listing("l1", { mine: true });
      return null;
    });
    const { container } = await renderAt("/games/l1");
    const invite = within(await screen.findByRole("region", { name: "Invite people" }));
    const who = await invite.findByRole("combobox");
    await userEvent.selectOptions(who, "Cai");
    await userEvent.click(invite.getByRole("button", { name: "Invite them" }));
    expect(sent[0]).toEqual(["/api/listings/l1/invite", { member: "m2" }]);
    await waitFor(() => expect(invite.queryByRole("option", { name: "Cai" })).toBeNull());
    await userEvent.click(invite.getByRole("button", { name: "Make a link" }));
    expect(await invite.findByLabelText("The game's link")).toHaveValue(
      `${window.location.origin}/games/l1/invited/abc`,
    );
    expect(invite.getByRole("button", { name: "Stop the link" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says how to report what someone wrote, to whoever runs the game", async () => {
    const seat = {
      note: "You'd better.",
      answers: [],
      until: null,
      standby: false,
      regular: false,
      still_coming: null,
      turnout: null,
      record: null,
    };
    coming = [
      { ...seat, id: "t1", called: "Sol", state: "asked" },
      { ...seat, id: "t2", called: "Bo", note: "", state: "invited" },
    ];
    server((path) => {
      if (path.endsWith("/report")) return new Made("r1");
      if (path.endsWith("/invitations")) return { people: [], invite: null };
      return listing("l1", { mine: true });
    });
    const { container } = await renderAt("/games/l1");
    await userEvent.click(await screen.findByText("Report Sol"));
    // Bo was only invited, so wrote nothing.
    expect(screen.queryByText("Report Bo")).toBeNull();
    expect(screen.getByText(/^What Sol wrote to you goes with the report\./)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "threats");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Send the report" }));
    expect(await screen.findByRole("link", { name: /^your report/ })).toBeVisible();
    expect(sent).toEqual([
      ["/api/listings/l1/seats/t1/report", { category: "threats", words: "" }],
    ]);
  });

  it("is given by whoever runs the game", async () => {
    coming = [
      {
        id: "t1",
        called: "Bo",
        note: "",
        answers: [],
        state: "playing",
        until: null,
        standby: false,
        regular: false,
        still_coming: null,
        turnout: null,
        record: null,
      },
      {
        id: "t2",
        called: "Sol",
        note: "I'm new.",
        answers: [{ question: "All evening?", answer: "Until 10." }],
        state: "asked",
        until: null,
        standby: false,
        regular: false,
        still_coming: null,
        turnout: null,
        record: null,
      },
    ];
    server((path) => {
      if (!path.includes("/seats/")) return listing("l1", { mine: true });
      coming = coming.map((seat) => ({ ...seat, state: "playing" }));
      return null;
    });
    const { container } = await renderAt("/games/l1");
    const asked = within(await screen.findByRole("list", { name: "Asked for a chair" }));
    expect(asked.getByText("I'm new.")).toBeVisible();
    expect(asked.getByText("Until 10.")).toBeVisible();
    expect(screen.getByText("1 person has a chair.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Take back Bo's chair" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(asked.getByRole("button", { name: "Give Sol a chair" }));
    expect(await screen.findByText("2 people have a chair.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Who's coming" })).toHaveFocus();
    expect(sent).toEqual([["/api/listings/l1/seats/t2/accept", {}]]);
  });

  it("says who comes to their games, and lets whoever runs it excuse someone", async () => {
    const seat = {
      note: "",
      answers: [],
      state: "playing" as const,
      until: null,
      standby: false,
      regular: false,
      still_coming: null,
    };
    coming = [
      {
        ...seat,
        id: "t1",
        called: "Bo",
        turnout: "absent",
        record: { experience: "some", gave_up: 1, absent: 2 },
      },
      {
        ...seat,
        id: "t2",
        called: "Sol",
        turnout: "here",
        record: { experience: "new", gave_up: 0, absent: 0 },
      },
    ];
    server((path) => {
      if (!path.includes("/seats/")) return listing("l1", { mine: true });
      coming = coming.map((one) => (one.id === "t1" ? { ...one, turnout: "excused" } : one));
      return null;
    });
    const { container } = await renderAt("/games/l1");
    expect(
      await screen.findByText(
        "Has come to some listed games. Gave up a chair late 1 time. Didn't come 2 times.",
      ),
    ).toBeVisible();
    expect(screen.getByText("New to listed games here.")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Don't count it for Sol" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Don't count it for Bo" }));
    expect(await screen.findByText("They haven't come, and it won't count.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Count it for Bo" })).toBeVisible();
    expect(sent).toEqual([["/api/listings/l1/seats/t1/turnout", { counts: false }]]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("in person, is for whoever runs it to say who didn't come to", async () => {
    coming = [
      {
        id: "t1",
        called: "Bo",
        note: "",
        answers: [],
        state: "playing",
        until: null,
        standby: false,
        regular: false,
        still_coming: null,
        turnout: "here",
        record: null,
      },
    ];
    server((path) => {
      if (path.includes("/seats/")) return null;
      const made = listing("l1", { mine: true });
      return { ...made, says: { ...made.says, area: "North Leeds" } };
    });
    await renderAt("/games/l1");
    await userEvent.click(await screen.findByRole("button", { name: "Bo didn't come" }));
    await waitFor(() =>
      expect(sent).toEqual([["/api/listings/l1/seats/t1/turnout", { counts: true }]]),
    );
  });

  it("warns that giving it up now goes on their record, and shows them that", async () => {
    server((path) =>
      path === "/api/record"
        ? {
            record: { experience: "new", gave_up: 1, absent: 0 },
            games: [{ game: "werewolf", starts_at: noon(), became: "gave-up" }],
          }
        : listing("l1", { seat: "playing", late_to_leave: true }),
    );
    await renderAt("/games/l1");
    expect(
      await screen.findByText(/so it goes on your record, as not coming would\.$/),
    ).toBeVisible();
    cleanup();
    const { container } = await renderAt("/games/record");
    expect(
      await screen.findByText("New to listed games here. Gave up a chair late 1 time."),
    ).toBeVisible();
    expect(screen.getByText("Folk Werewolf")).toBeVisible();
    expect(screen.getByText(/You gave up your chair late\.$/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("is listed with someone's other games to come", async () => {
    seats = [
      listing("l1", { seat: "playing" }),
      titled("l2", "Embers", { seat: "asked" }),
      titled("l3", "Ash", { seat: "waiting", turn: 1 }),
      titled("l4", "Fog", { seat: "offered", until: noon() + 90 * 60 }),
    ];
    server(() => finds([]));
    const { container } = await renderAt("/games");
    const yours = within(await screen.findByRole("region", { name: "Your games" }));
    expect(yours.getByRole("link", { name: "Night of Ash" })).toHaveAttribute("href", "/games/l1");
    expect(yours.getByText(/You have a chair\.$/)).toBeVisible();
    expect(yours.getByText(/You've asked for a chair\.$/)).toBeVisible();
    expect(yours.getByText(/You're next in line for a chair\.$/)).toBeVisible();
    expect(
      yours.getByText(/A chair is kept for you\. Take it by this time: Today, 1:30 PM\.$/),
    ).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("a game's room", () => {
  const at = (minutes: number, change: Partial<ListingView> = {}) =>
    listing("l1", { starts_at: noon() + minutes * 60, ...change });

  it("is shown only to those who play, and says when it opens", async () => {
    server(() => at(120));
    const { unmount } = await renderAt("/games/l1");
    await screen.findByRole("heading", { name: "Your chair" });
    expect(screen.queryByRole("heading", { name: "The game's room" })).toBeNull();
    unmount();

    server(() => at(120, { seat: "playing", called: "Sol" }));
    const { container } = await renderAt("/games/l1");
    const section = await screen.findByRole("region", { name: "The game's room" });
    expect(within(section).getByRole("status")).toHaveTextContent(
      /^Nia can open the room a little before the start: Today, 1:45 PM\. /,
    );
    expect(within(section).queryByRole("button")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("is opened by whoever runs the game, under their own name", async () => {
    server((path) => (path.endsWith("/room") ? { room: "r1", key: "k1" } : at(10, { mine: true })));
    const { history } = await renderAt("/games/l1");
    const section = await screen.findByRole("region", { name: "The game's room" });
    expect(within(section).getByLabelText("Your name")).toHaveValue("Nia");
    await userEvent.click(within(section).getByRole("button", { name: "Open the room" }));
    expect(sent).toContainEqual(["/api/listings/l1/room", { name: "Nia" }]);
    await waitFor(() => expect(history.location.pathname).toBe("/online/r1"));
    expect(joinedRooms()).toMatchObject([{ room: "r1", key: "k1", name: "Nia" }]);
  });

  it("lets someone with a chair in, or says they can't come in without saying why", async () => {
    server((path) =>
      path.endsWith("/room")
        ? new No("audience" as SpaceRefused)
        : at(10, { seat: "playing", called: "Sol", room: "r1" }),
    );
    await renderAt("/games/l1");
    const section = await screen.findByRole("region", { name: "The game's room" });
    expect(within(section).getByRole("status")).toHaveTextContent("The room is open.");
    expect(within(section).getByLabelText("Your name")).toHaveValue("Sol");
    await userEvent.click(within(section).getByRole("button", { name: "Go in" }));
    expect(await within(section).findByRole("alert")).toHaveTextContent(
      "You can't go into this room.",
    );
  });

  it("takes someone who's in it straight back", async () => {
    inRooms = [{ room: "r1", name: "Sol" }];
    server(() => at(-30, { seat: "playing", called: "Sol", room: "r1" }));
    await renderAt("/games/l1");
    const back = await screen.findByRole("link", { name: "Go to the room" });
    expect(back).toHaveAttribute("href", "/online/r1");
    expect(screen.queryByRole("button", { name: "Go in" })).toBeNull();
  });

  it("is an address for a game in person, and no room", async () => {
    const game = at(10, { seat: "playing", address: "12 Quiet Lane", audience: "adults-only" });
    server(() => ({ ...game, says: { ...game.says, area: "Old Town" } }));
    await renderAt("/games/l1");
    expect(await screen.findByText("12 Quiet Lane")).toBeVisible();
    expect(screen.queryByRole("heading", { name: "The game's room" })).toBeNull();
  });
});

describe("listing a game", () => {
  const place = {
    name: "Night Owls",
    audience: "mixed",
    runs_games: true,
    lists_games: true,
    in_feed: false,
    on_discord: null,
    games: [],
    packs: [],
  };

  it.each([true, null])("says beforehand if it'll be posted on Discord: %s", async (on_discord) => {
    server((path) => (path === "/api/spaces/s1" ? { ...place, on_discord } : listing("l9")));
    await renderAt("/spaces/s1/list-game");
    await screen.findByLabelText("What to call it");
    const told = screen.queryAllByText(/posted on a Discord server too/);
    expect(told).toHaveLength(on_discord ? 1 : 0);
  });

  it.each([true, false])("says beforehand if it'll be in the public feed: %s", async (in_feed) => {
    server((path) => (path === "/api/spaces/s1" ? { ...place, in_feed } : listing("l9")));
    const { container } = await renderAt("/spaces/s1/list-game");
    await screen.findByLabelText("What to call it");
    expect(screen.queryAllByText(/in our public feed.*Your name isn't in it\.$/)).toHaveLength(
      in_feed ? 1 : 0,
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("sends what the form says, in this device's time", async () => {
    let refuse = true;
    server((path) => {
      if (!path.endsWith("/listings")) return path === "/api/spaces/s1" ? place : listing("l9");
      return refuse ? new No("name-blocked") : { id: "l9" };
    });
    const { container, history } = await renderAt("/spaces/s1/list-game");
    const name = await screen.findByLabelText("What to call it");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(name, "Embers");
    const starts = screen.getByLabelText("When it starts");
    const day = new Date(after(24) * 1000);
    const date = [day.getFullYear(), day.getMonth() + 1, day.getDate()]
      .map((part) => String(part).padStart(2, "0"))
      .join("-");
    await userEvent.type(starts, `${date}T19:30`);
    await userEvent.selectOptions(screen.getByLabelText("How long it lasts"), "About 2 hours");
    await userEvent.click(screen.getByLabelText("New players, who'll be taught"));
    await userEvent.click(screen.getByLabelText("Yes, and people can watch it on another site"));
    await userEvent.type(screen.getByLabelText("Where to watch it"), "https://video.example.org");
    await userEvent.type(screen.getByLabelText("Question 2"), "Played before?");
    await userEvent.click(screen.getByLabelText("Captions"));
    await userEvent.click(screen.getByRole("button", { name: "List it" }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("That name has a word that isn't allowed here.");
    expect(alert).toHaveFocus();
    expect(name).toBeInvalid();

    refuse = false;
    await userEvent.click(screen.getByRole("button", { name: "List it" }));
    await waitFor(() => expect(history.location.pathname).toBe("/games/l9"));
    expect(sent[1]).toEqual([
      "/api/spaces/s1/listings",
      {
        starts_at: new Date(`${date}T19:30`).getTime() / 1000,
        says: expect.objectContaining({
          title: "Embers",
          minutes: 120,
          experience: "new",
          stream: "https://video.example.org",
          questions: ["", "Played before?", ""],
          comforts: ["captions"],
        }) as unknown,
      },
    ]);
  });

  it("can cost something, and be free again", async () => {
    const own = listing("l1", { mine: true });
    server((path) => (sent.length > 0 && path === "/api/listings/l1" ? null : own));
    const { container } = await renderAt("/games/l1/change");
    await userEvent.click(await screen.findByLabelText("Something"));
    await userEvent.type(screen.getByLabelText("How much"), "£4");
    await userEvent.type(screen.getByLabelText("Where people pay"), "https://shop.example.org");
    expect(await axeViolations(container)).toEqual([]);
    const cost = { price: "£4", page: "https://shop.example.org" };
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.[1]).toMatchObject({ says: { cost } });
  });

  it("asks roughly where people meet, only where everyone is an adult", async () => {
    server(() => place);
    const mixed = await renderAt("/spaces/s1/list-game");
    await screen.findByLabelText("What to call it");
    expect(screen.queryByLabelText("In person")).toBeNull();
    expect(screen.queryByLabelText("Step-free")).toBeNull();
    mixed.unmount();

    const own = listing("l1", { mine: true, audience: "adults-only" });
    server((path) => (sent.length > 0 && path === "/api/listings/l1" ? null : own));
    const { container } = await renderAt("/games/l1/change");
    await userEvent.click(await screen.findByLabelText("In person"));
    await userEvent.type(screen.getByLabelText("Roughly where you'll meet"), "North Leeds");
    await userEvent.type(screen.getByLabelText("The address (optional)"), "12 Quiet Lane");
    await userEvent.click(screen.getByLabelText("Step-free"));
    expect(screen.queryByLabelText("Captions")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    // What only means something online isn't promised of a game in person.
    expect(sent[0]?.[1]).toMatchObject({
      says: { area: "North Leeds" },
      address: "12 Quiet Lane",
    });
    const { comforts } = (sent[0]?.[1] as { says: ListingView["says"] }).says;
    expect(comforts).toContain("step-free");
    expect(comforts).not.toContain("captions");
  });

  it("is only where games can be listed, by whoever runs them", async () => {
    for (const [change, why] of [
      [{ runs_games: false }, "You can't do that here."],
      [{ lists_games: false }, /doesn't list its games for everyone/],
    ] as const) {
      server(() => ({ ...place, ...change }));
      const { unmount } = await renderAt("/groups/g1/list-game");
      expect(await screen.findByRole("alert")).toHaveTextContent(why);
      unmount();
    }
  });
});

describe("following", () => {
  const person = () => screen.findByLabelText("Games Nia runs in Night Owls");
  const space = () => screen.getByLabelText("Every game in Night Owls");

  it("is for whoever runs a game, or for everything in its space", async () => {
    server((path) => (path.endsWith("/follow") ? null : listing("l1", { follows: ["space"] })));
    const { container } = await renderAt("/games/l1");
    expect(await person()).not.toBeChecked();
    expect(space()).toBeChecked();
    await userEvent.click(await person());
    expect(await screen.findByText("Saved.")).toBeInTheDocument();
    expect(await person()).toBeChecked();
    await userEvent.click(space());
    await waitFor(() => expect(space()).not.toBeChecked());
    const follow = "/api/listings/l1/follow";
    expect(sent).toContainEqual([follow, { what: "person", on: true }]);
    expect(sent).toContainEqual([follow, { what: "space", on: false }]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("goes back to how it was, and says why, if it can't be changed", async () => {
    server((path) => (path.endsWith("/follow") ? new No("too-many-follows") : listing("l1")));
    await renderAt("/games/l1");
    await userEvent.click(await person());
    expect(await screen.findByRole("alert")).toHaveTextContent(/^You follow as much as you can\./);
    expect(await person()).not.toBeChecked();
  });

  it("isn't offered for someone's own game", async () => {
    server(() => listing("l1", { mine: true }));
    await renderAt("/games/l1");
    expect(await screen.findByRole("link", { name: "Change it" })).toBeVisible();
    expect(screen.queryByText("Hear of more games")).toBeNull();
  });
});

describe("saved searches", () => {
  const weekends: SavedSearch = {
    id: "s1",
    name: "Weekends",
    wanted: { ...wantedIn(anything), when: "weekend", comforts: ["captions"] },
    new: 2,
    linked: false,
    tells: false,
  };

  it("say how many games are new, and show them", async () => {
    searches = [weekends, { ...weekends, id: "s2", name: "Anything", new: 0 }];
    server((path) => {
      if (path !== "/api/searches/s1/seen") return finds([listing("l1")]);
      searches = searches.map((search) => ({ ...search, new: 0 }));
      return null;
    });
    const { container, history } = await renderAt("/games");
    const saved = within(await screen.findByRole("region", { name: "Searches you've saved" }));
    expect(saved.getByText("2 new games")).toBeVisible();
    expect(saved.getByText("Nothing new")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(saved.getByRole("button", { name: "Show Weekends" }));
    await waitFor(() => expect(search().wanted).toEqual(weekends.wanted));
    expect(sent).toContainEqual(["/api/searches/s1/seen", {}]);
    expect(saved.queryByText("2 new games")).toBeNull();
    expect(history.location.search).toBe("");
  });

  it("can be made from what's chosen, and deleted", async () => {
    server((path) => (path === FIND ? finds([]) : path === "/api/searches" ? { id: "s1" } : null));
    await renderAt("/games");
    // There's nothing to save until something's chosen.
    await screen.findByText("Nobody has listed a game yet. Look again soon.");
    expect(screen.queryByLabelText("Save this search as")).toBeNull();
    await userEvent.selectOptions(screen.getByLabelText("When it starts"), "This weekend");
    await userEvent.click(screen.getByRole("button", { name: "Show me these" }));
    await userEvent.type(await screen.findByLabelText("Save this search as"), "Weekends");
    searches = [{ ...weekends, new: 0 }];
    await userEvent.click(screen.getByRole("button", { name: "Save the search" }));
    expect(await screen.findByRole("button", { name: "Show Weekends" })).toBeVisible();
    expect(sent).toContainEqual([
      "/api/searches",
      {
        name: "Weekends",
        wanted: { ...wantedIn(anything), when: "weekend" },
        utc_offset: 0 - new Date().getTimezoneOffset(),
      },
    ]);
    searches = [];
    await userEvent.click(screen.getByText("News, calendar link and deleting"));
    await userEvent.click(screen.getByRole("button", { name: "Delete this search" }));
    await userEvent.click(screen.getByRole("button", { name: "Yes, delete it" }));
    await waitFor(() => expect(sent).toContainEqual(["/api/searches/s1/remove", {}]));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Show Weekends" })).toBeNull());
  });

  it("can have a calendar link, which is shown once and can be stopped", async () => {
    searches = [weekends];
    server((path) =>
      path === FIND
        ? finds([])
        : path.endsWith("/link")
          ? { path: "/api/calendars/abc.ics" }
          : null,
    );
    const { container } = await renderAt("/games");
    await userEvent.click(await screen.findByText("News, calendar link and deleting"));
    searches = [{ ...weekends, linked: true }];
    await userEvent.click(screen.getByRole("button", { name: "Make a calendar link" }));
    expect(await screen.findByLabelText("Calendar link")).toHaveValue(
      `${window.location.origin}/api/calendars/abc.ics`,
    );
    expect(await axeViolations(container)).toEqual([]);
    searches = [weekends];
    await userEvent.click(await screen.findByRole("button", { name: "Stop the link" }));
    await waitFor(() => expect(sent).toContainEqual(["/api/searches/s1/unlink", {}]));
    await waitFor(() => expect(screen.queryByLabelText("Calendar link")).toBeNull());
  });

  it("can put new games in someone's news", async () => {
    searches = [weekends];
    server((path) => (path === FIND ? finds([]) : null));
    const { container } = await renderAt("/games");
    await userEvent.click(await screen.findByText("News, calendar link and deleting"));
    const tells = () => screen.getByLabelText("Put new games it finds in my news");
    expect(tells()).not.toBeChecked();
    searches = [{ ...weekends, tells: true }];
    await userEvent.click(tells());
    await waitFor(() => expect(tells()).toBeChecked());
    expect(sent).toContainEqual(["/api/searches/s1/tells", { on: true }]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("say why one can't be saved", async () => {
    server((path) => (path === FIND ? finds([]) : new No("too-many-searches")));
    await renderAt("/games");
    await userEvent.type(await screen.findByLabelText("Words to look for"), "ash{Enter}");
    await userEvent.type(await screen.findByLabelText("Save this search as"), "Ash{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent(/as many searches as you can/);
  });
});

describe("playing now", () => {
  const soon = after(0.1);

  it("shows what starts soon and has a free chair, and looks again", async () => {
    let games: ListingView[] = [];
    server((path) => (path === FIND ? finds(games) : null));
    const { container } = await renderAt("/games/now");
    expect(await screen.findByRole("heading", { name: "Play now", level: 1 })).toBeVisible();
    expect(await screen.findByText("No game like that yet.")).toBeVisible();
    expect(search()).toMatchObject({
      wanted: { ...wantedIn(anything), when: "soon", free: true },
      order: "soonest",
    });
    games = [titled("l1", "Any minute", { starts_at: soon })];
    await userEvent.click(screen.getByRole("button", { name: "Look again" }));
    expect(await screen.findByRole("link", { name: "Any minute" })).toHaveAttribute(
      "href",
      "/games/l1",
    );
    expect(screen.getByText("1 game")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("keeps what it found when it can't look again, and says so", async () => {
    let down = false;
    server((path) =>
      path !== FIND ? null : down ? new No("unavailable") : finds([titled("l1", "Any minute")]),
    );
    await renderAt("/games/now");
    expect(await screen.findByRole("link", { name: "Any minute" })).toBeVisible();
    down = true;
    await userEvent.click(screen.getByRole("button", { name: "Look again" }));
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(screen.getByRole("link", { name: "Any minute" })).toBeVisible();
  });

  it("is a link from the games", async () => {
    server((path) => (path === FIND ? finds([]) : null));
    await renderAt("/games");
    expect(await screen.findByRole("link", { name: "Play now" })).toHaveAttribute(
      "href",
      "/games/now",
    );
  });
});

describe("waiting for enough people", () => {
  const told = (change: object = {}) => ({
    game: "werewolf",
    audience: "mixed",
    language: "en",
    people: 1,
    least: 5,
    ready: false,
    room: null,
    ...change,
  });
  /** What the server says of it now, once they've asked to wait. */
  let going: object | null = null;
  const queue = () =>
    server((path) => {
      if (path === FIND) return finds([]);
      if (path === "/api/quick-play/look") return new Answer(going);
      if (path === "/api/quick-play") return (going = told());
      if (path === "/api/quick-play/leave") going = null;
      if (path === "/api/quick-play/room") return new No("name-taken");
      return null;
    });
  beforeEach(() => {
    going = null;
  });

  it("says how many there are, and can be stopped", async () => {
    queue();
    const { container } = await renderAt("/games/now");
    expect(await screen.findByText("You'll be playing Folk Werewolf.")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Find me a game" }));
    const part = within(await screen.findByRole("region", { name: "Or play with whoever's here" }));
    expect(
      await part.findByText(/There's 1 person so far, you included, and it takes 5\./),
    ).toBeVisible();
    expect(sent.find(([path]) => path === "/api/quick-play")?.[1]).toEqual({
      game: "werewolf",
      audience: "mixed",
      language: "en",
    });
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(part.getByRole("button", { name: "Stop waiting" }));
    expect(await part.findByRole("button", { name: "Find me a game" })).toBeVisible();
  });

  it("offers only games the rules can run", async () => {
    vi.spyOn(instance.content, "enabled_games", "get").mockReturnValue(["low-tide"]);
    queue();
    await renderAt("/games/now");
    expect(
      await screen.findByText("No game here can be played without someone to run it."),
    ).toBeVisible();
    expect(screen.queryByRole("button", { name: "Find me a game" })).toBeNull();
  });

  it("is the way in once there are enough", async () => {
    going = told({ people: 5, ready: true });
    queue();
    await renderAt("/games/now");
    expect(await screen.findByText(/^Your game of Folk Werewolf is ready\./)).toBeVisible();
    await userEvent.type(screen.getByLabelText("Your name"), "Sol");
    await userEvent.click(screen.getByRole("button", { name: "Go in" }));
    expect(await screen.findByText(/^Someone in the room already has that name/)).toBeVisible();
    expect(sent.at(-1)).toEqual(["/api/quick-play/room", { name: "Sol" }]);
  });
});

describe("a page for whoever runs a game", () => {
  const host = (change: Partial<HostView> = {}): HostView => ({
    name: "Nia",
    space: "Night Owls",
    mine: false,
    trusted: true,
    kudos: [{ kind: "great-narrator", count: 10 }],
    about: "I run gentle games.",
    links: [
      { url: "https://stream.example/nia", opens: true },
      { url: "https://other.example/nia", opens: false },
    ],
    games: [listing("l1"), titled("l2", "Second Night")],
    ...change,
  });

  it("is reached from the game, and says what they wrote and what else they run", async () => {
    server((path) => (path.endsWith("/host") ? host() : listing("l1")));
    const { container, history } = await renderAt("/games/l1");
    await userEvent.click(await screen.findByRole("link", { name: "More about Nia" }));
    expect(await screen.findByRole("heading", { name: "About Nia" })).toBeVisible();
    expect(history.location.pathname).toBe("/games/l1/host");
    expect(screen.getByText("I run gentle games.")).toBeVisible();
    expect(screen.getByText(/^Thanked for: .*10/)).toBeVisible();
    const link = screen.getByRole("link", { name: "https://stream.example/nia" });
    expect(link).toHaveAttribute("rel", "noopener noreferrer nofollow");
    // One that can't be followed here is still there to read.
    expect(screen.getByText("https://other.example/nia")).toBeVisible();
    expect(screen.queryByRole("link", { name: "https://other.example/nia" })).toBeNull();
    const second = screen.getByRole("link", { name: "Second Night" });
    expect(second).toHaveAttribute("href", "/games/l2");
    expect(screen.getByLabelText("Games Nia runs in Night Owls")).toBeVisible();
    expect(screen.getByText("Report this page")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("asks nothing of whoever it's about, and says when there's nothing", async () => {
    server(() => host({ mine: true, trusted: false, kudos: [], about: "", links: [] }));
    await renderAt("/games/l1/host");
    expect(await screen.findByText("This is you, as others see you.")).toBeVisible();
    expect(screen.getByText("They haven't written anything about themselves.")).toBeVisible();
    expect(screen.queryByText("Report this page")).toBeNull();
    cleanup();
    server(() => new No("not-found"));
    await renderAt("/games/l1/host");
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(screen.queryByRole("link", { name: "Back to the game" })).toBeNull();
  });

  it("is written by them, for one space", async () => {
    let refuse: SpaceRefused | undefined = "bad-host-words";
    const words = { about: "Hello", links: ["https://a.example"] };
    server(() => {
      if (sent.length === 0) return { words, hidden: true };
      return refuse ? new No(refuse) : null;
    });
    const { container } = await renderAt("/spaces/s1/host");
    const about = await screen.findByLabelText("About you and the games you run");
    expect(about).toHaveValue("Hello");
    expect(screen.getByText(/A moderator hid this/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(about, " all");
    await userEvent.type(screen.getByLabelText("Link 2"), "b.example");
    const save = screen.getByRole("button", { name: "Save" });
    await userEvent.click(save);
    expect(await screen.findByRole("alert")).toHaveTextContent("starts with https://");
    refuse = "name-blocked";
    await userEvent.click(save);
    expect(await screen.findByText(/has a word that isn't allowed here/)).toBeVisible();
    refuse = undefined;
    await userEvent.click(save);
    expect(await screen.findByText("Saved.")).toBeVisible();
    expect(screen.queryByText(/A moderator hid this/)).toBeNull();
    expect(sent.at(-1)).toEqual([
      "/api/spaces/s1/host",
      { about: "Hello all", links: ["https://a.example", "b.example", ""] },
    ]);
  });
});

describe("games that repeat", () => {
  const one = (change: Partial<SeriesView> = {}): SeriesView => ({
    id: "q1",
    title: "Night of Ash",
    language: "en",
    space: "Night Owls",
    weeks: 2,
    listings: ["l1"],
    next: after(2),
    regulars: [],
    stuck: null,
    hidden: false,
    ...change,
  });
  afterEach(() => {
    series = [];
  });

  it("are listed with when each is next, or why it isn't", async () => {
    series = [
      one(),
      one({ id: "q2", title: "Embers", weeks: 1, listings: [], next: null, stuck: "not-allowed" }),
      one({ id: "q3", title: "Smoke", listings: [], next: null, hidden: true }),
    ];
    server(() => finds([]));
    const { container } = await renderAt("/games");
    const section = within(await screen.findByRole("region", { name: "Your games that repeat" }));
    expect(section.getByRole("link", { name: "Night of Ash" })).toHaveAttribute(
      "href",
      "/games/l1",
    );
    expect(section.getAllByText("Every 2 weeks, in Night Owls")).toHaveLength(2);
    expect(section.getByText("Every week, in Night Owls")).toBeVisible();
    expect(section.getByText(/^Next: Today/)).toBeVisible();
    expect(section.getByText(/^The next one couldn't be listed\./)).toBeVisible();
    expect(section.getByText(/^A moderator hid one of these/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("can be stopped from one of them, which stays", async () => {
    series = [one(), one({ id: "q2", title: "Embers", listings: ["l2"] })];
    let weeks: number | null = 2;
    server((path) => {
      if (path !== "/api/series/q1/stop") return listing("l1", { mine: true, weeks });
      series = [];
      weeks = null;
      return null;
    });
    await renderAt("/games/l1");
    expect(await screen.findByText("Every 2 weeks")).toBeVisible();
    expect(screen.getByText(/^This only takes this one down/)).toBeVisible();
    // Only the one it's part of.
    expect(screen.queryByText("Embers")).toBeNull();
    const stop = await screen.findByRole("button", { name: "Stop repeating Night of Ash" });
    await userEvent.click(stop);
    await userEvent.click(screen.getByRole("button", { name: "Yes, stop" }));
    const said = await screen.findByText("Night of Ash doesn't repeat any more.");
    expect(said).toHaveFocus();
    await waitFor(() => expect(screen.queryByText("Every 2 weeks")).toBeNull());
    expect(screen.getByText("Taking it down can't be undone.")).toBeVisible();
  });

  it("can keep someone a chair every time, until whoever runs them says not", async () => {
    const bo = { id: "t1", called: "Bo", note: "", answers: [], state: "playing" as const };
    const none = { until: null, still_coming: null, turnout: null, record: null };
    coming = [{ ...bo, ...none, standby: false, regular: false }];
    series = [one()];
    server((path) => {
      const kept = path.endsWith("/regular");
      if (!kept && !path.endsWith("/remove")) return listing("l1", { mine: true, weeks: 2 });
      coming = coming.map((seat) => ({ ...seat, regular: kept }));
      series = [one({ regulars: kept ? [{ id: "r1", called: "Bo" }] : [] })];
      return null;
    });
    const { container } = await renderAt("/games/l1");
    await userEvent.click(
      await screen.findByRole("button", { name: "Keep Bo a chair every time" }),
    );
    const regulars = await screen.findByRole("list", { name: "Regulars of Night of Ash" });
    expect(screen.getByText(/\(a regular\)/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    const remove = within(regulars).getByRole("button", { name: "Stop keeping Bo a chair" });
    await userEvent.click(remove);
    expect(await screen.findByText(/^No more chairs are kept for Bo\./)).toHaveFocus();
    expect(await screen.findByRole("button", { name: /^Keep Bo a chair/ })).toBeVisible();
    expect(sent.map(([path]) => path)).toEqual([
      "/api/listings/l1/seats/t1/regular",
      "/api/series/q1/regulars/r1/remove",
    ]);
  });

  it("tell a regular that they are one, and let them stop", async () => {
    let regular = true;
    server((path) => {
      if (!path.endsWith("/stop-regular")) return listing("l1", { weeks: 1, regular });
      regular = false;
      return null;
    });
    const { container } = await renderAt("/games/l1");
    expect(await screen.findByText(/^You're a regular\./)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Stop being a regular" }));
    await waitFor(() => expect(screen.queryByText(/^You're a regular\./)).toBeNull());
    expect(sent).toEqual([["/api/listings/l1/stop-regular", {}]]);
  });

  it("are made and changed with the rest of what a listing says", async () => {
    const place = {
      ...{ name: "Night Owls", audience: "mixed", runs_games: true, lists_games: true },
      ...{ games: [], packs: [] },
    };
    server((path) => {
      if (path === "/api/spaces/s1") return place;
      return path.endsWith("/listings") ? { id: "l1" } : listing("l1", { mine: true, weeks: 1 });
    });
    const { container, unmount } = await renderAt("/spaces/s1/list-game");
    await userEvent.type(await screen.findByLabelText("What to call it"), "Embers");
    await userEvent.type(screen.getByLabelText("When it starts"), "2099-01-02T19:30");
    await userEvent.selectOptions(screen.getByLabelText("How often it's played"), "Every 3 weeks");
    expect(await axeViolations(container)).toEqual([]);
    const form = container.querySelector("form");
    form?.setAttribute("novalidate", "");
    await userEvent.click(screen.getByRole("button", { name: "List it" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    const { timeZone: zone } = Intl.DateTimeFormat().resolvedOptions();
    expect(sent[0]?.[1]).toMatchObject({ repeats: { weeks: 3, zone } });
    unmount();

    sent = [];
    await renderAt("/games/l1/change");
    expect(await screen.findByRole("radio", { name: "Only this one" })).toBeChecked();
    expect(screen.queryByLabelText("How often it's played")).toBeNull();
    await userEvent.click(screen.getByRole("radio", { name: "This one and every one after it" }));
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toEqual(["/api/listings/l1", expect.objectContaining({ later: true })]);
  });
});

describe("games kept to list again", () => {
  const place = {
    ...{ name: "Night Owls", audience: "mixed", runs_games: true, lists_games: true },
    ...{ games: ["werewolf"], packs: [] },
  };
  const { says } = listing("l1");
  const one = (change: Partial<Template> = {}): Template => ({
    id: "k1",
    name: "Tuesdays",
    says: { ...says, title: "Embers", seats: 7 },
    weeks: 2,
    keeps: "mine",
    by: null,
    mine: true,
    removes: true,
    hidden: false,
    ...change,
  });
  afterEach(() => {
    templates = [];
  });
  const answers = () =>
    server((path) => {
      if (path === "/api/spaces/s1") return place;
      if (path.endsWith("/remove")) templates = templates.slice(1);
      if (path.endsWith("/templates"))
        templates = [...templates, one({ ...(sent.at(-1)?.[1] as KeepingTemplate), id: "k9" })];
      return null;
    });

  it("fill in a new listing, which still needs its start", async () => {
    templates = [
      one(),
      one({ id: "k2", name: "Newcomers", keeps: "space", by: "Nia", removes: false }),
      one({ id: "k3", name: "Odd", says: { ...says, game: "nonesuch" }, keeps: "space" }),
    ];
    answers();
    const { container } = await renderAt("/spaces/s1/list-game");
    await userEvent.click(await screen.findByText("Start from one of 3 games you can use again"));
    expect(screen.getByText(/Shared by Nia/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Delete Newcomers" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Fill it in from Odd" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Fill it in from Tuesdays" }));
    expect(screen.getAllByText(/^Filled in from Tuesdays\./)[0]).toBeVisible();
    expect(screen.getByLabelText("What to call it")).toHaveValue("Embers");
    expect(screen.getByLabelText("How many can play")).toHaveValue(7);
    expect(screen.getByLabelText("How often it's played")).toHaveDisplayValue("Every 2 weeks");
    expect(screen.getByLabelText("When it starts")).toHaveValue("");
    await userEvent.click(screen.getByRole("button", { name: "Delete Tuesdays" }));
    const gone = await screen.findByText(/^Tuesdays is deleted\./);
    await waitFor(() => expect(gone).toHaveFocus());
    expect(screen.queryByRole("button", { name: "Delete Tuesdays" })).toBeNull();
    expect(sent).toEqual([["/api/templates/k1/remove", {}]]);
  });

  it("are kept for themself or for whoever runs games in the space", async () => {
    answers();
    const { container } = await renderAt("/spaces/s1/list-game");
    const keep = within(await screen.findByRole("form", { name: "Keep this to use again" }));
    expect(screen.queryByText(/^Start from/)).toBeNull();
    await userEvent.type(screen.getByLabelText("What to call it"), "Embers");
    await userEvent.type(keep.getByLabelText("A name to find it by"), "Tuesdays");
    await userEvent.click(keep.getByRole("radio", { name: /^Everyone who runs games in this/ }));
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(keep.getByRole("button", { name: "Keep it" }));
    expect(await screen.findByText(/^Tuesdays is kept\./)).toBeVisible();
    expect(await screen.findByText("Start from the game you've kept")).toBeVisible();
    expect(sent).toHaveLength(1);
    expect(sent[0]?.[0]).toBe("/api/spaces/s1/templates");
    expect(sent[0]?.[1]).toMatchObject({
      ...{ name: "Tuesdays", keeps: "space", weeks: null },
      says: { title: "Embers", seats: 10 },
    });
  });

  it("can be published for everyone, and others' started from and reported", async () => {
    const others = { keeps: "everyone", mine: false, removes: false } as const;
    templates = [one({ ...others, name: "Embers for beginners" })];
    server((path) => {
      if (path === "/api/spaces/s1") return place;
      return path.endsWith("/report") ? new Made("r1") : null;
    });
    const { container } = await renderAt("/spaces/s1/list-game");
    await userEvent.click(await screen.findByText("Start from a game someone has published"));
    expect(screen.queryByRole("button", { name: "Delete Embers for beginners" })).toBeNull();
    await userEvent.click(screen.getByText("Report Embers for beginners"));
    const report = within(screen.getByText("Report Embers for beginners").parentElement!);
    await userEvent.selectOptions(report.getByRole("combobox"), "spam");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(report.getByRole("button", { name: "Send the report" }));
    expect(await screen.findByRole("link", { name: /^your report/ })).toBeVisible();
    await userEvent.click(
      screen.getByRole("button", { name: "Fill it in from Embers for beginners" }),
    );
    expect(screen.getByLabelText("What to call it")).toHaveValue("Embers");

    const keep = within(screen.getByRole("form", { name: "Keep this to use again" }));
    await userEvent.type(keep.getByLabelText("A name to find it by"), "Mine");
    await userEvent.click(keep.getByRole("radio", { name: /anywhere here$/ }));
    expect(keep.getByText(/They aren't told that it's yours/)).toBeVisible();
    await userEvent.click(keep.getByRole("button", { name: "Keep it" }));
    expect(await screen.findByText(/^Mine is kept\./)).toBeVisible();
    expect(sent).toEqual([
      ["/api/templates/k1/report", { category: "spam", words: "" }],
      ["/api/spaces/s1/templates", expect.objectContaining({ name: "Mine", keeps: "everyone" })],
    ]);
  });
});
