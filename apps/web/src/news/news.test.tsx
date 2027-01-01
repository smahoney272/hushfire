import { axeViolations } from "@hushfire/ui/testing";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  Follow,
  ListingView,
  NewsByEmail,
  NewsItem,
  NewsKind,
} from "../directory/generated/protocol";
import { instance } from "../instance";
import { renderAt } from "../test/render";

const { rooms, accounts } = structuredClone(instance);
const now = Math.floor(Date.now() / 1000);

const game = {
  id: "l1",
  starts_at: now + 30 * 60,
  says: {
    title: "Night of Ash",
    about: "",
    game: "werewolf",
    minutes: 90,
    seats: 12,
    narrated: true,
    talking: "either",
    experience: "any",
    taking: "instant",
    language: "en",
    comforts: [],
    questions: [],
    standby: 0,
    late: false,
    lets_go: false,
  },
  by: "Nia",
  space: "Night Owls",
  until: now + 60 * 60,
  room: null,
} as unknown as ListingView;

const item = (kind: NewsKind, more: Partial<NewsItem> = {}): NewsItem => ({
  id: kind,
  kind,
  at: now - 60,
  seen: false,
  game,
  thread: null,
  title: null,
  starts_at: null,
  asking: 0,
  ...more,
});

let follows: Follow[] = [];
let news: NewsItem[] = [];
let sent: unknown[] = [];
let signedIn = true;
const never = {
  seats: "never",
  answers: "never",
  invitations: "never",
  asking: "never",
  reminders: "never",
  changes: "never",
  games: "never",
  friends: "never",
  messages: "never",
} as const;
let byEmail: NewsByEmail;

beforeEach(() => {
  news = [];
  sent = [];
  signedIn = true;
  byEmail = {
    sends: true,
    address: "ana@example.org",
    discord: null,
    refused: false,
    choices: { paces: never, quiet: null, zone: "UTC", way: "email" },
  };
  instance.rooms.online = "public";
  instance.accounts.methods = ["email"];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/account") {
      const profile = { name: null, pronouns: null, pronouns_for: "everyone", picture: null };
      const account = {
        id: "id-ana",
        age_band: "18+",
        methods: [],
        team: null,
        unseen: 0,
        profile,
      };
      return Promise.resolve(
        signedIn ? Response.json(account) : new Response(null, { status: 401 }),
      );
    }
    if (path === "/api/setup") return Promise.resolve(Response.json({ open: false }));
    if (path === "/api/follows") return Promise.resolve(Response.json(follows));
    if (path.startsWith("/api/follows/")) {
      sent.push(path);
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    if (path === "/api/news") return Promise.resolve(Response.json(news));
    if (path === "/api/news/choices" && !init?.body) return Promise.resolve(Response.json(byEmail));
    if (path === "/api/news/choices" || path.startsWith("/api/news/stop/")) {
      sent.push([path, JSON.parse(init?.body as string)]);
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    if (path === "/api/news/seen") {
      sent.push(JSON.parse(init?.body as string));
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    return Promise.resolve(Response.json(null));
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
  instance.rooms = { ...rooms };
  instance.accounts = { ...accounts };
});

const nav = () => screen.getByRole("navigation", { name: "Main" });

describe("News", () => {
  it("counts what's new beside its link, and the page says what each is", async () => {
    news = [
      item("offered"),
      item("asked", { asking: 2, seen: true }),
      item("removed", { game: null, title: "Embers", starts_at: now + 90_000 }),
    ];
    const { container } = await renderAt("/news");
    const [offered, asked, removed] = await screen.findAllByRole("heading", { level: 2 });
    const about = (heading: HTMLElement | undefined) =>
      within(heading?.closest("li") ?? document.body);
    expect(about(offered).getByText(/^A chair is kept for you until/)).toBeVisible();
    expect(about(offered).getByRole("link", { name: "Night of Ash" })).toHaveAttribute(
      "href",
      "/games/l1",
    );
    expect(about(asked).getByText("2 people are asking for a chair in your game.")).toBeVisible();
    expect(about(asked).queryByText("New")).not.toBeInTheDocument();
    expect(removed).toHaveTextContent("Embers");
    expect(about(removed).queryByRole("link")).not.toBeInTheDocument();

    // Having opened the page, they've seen it, but it still says which was new.
    await waitFor(() => expect(sent).toEqual([{ ids: ["offered", "removed"] }]));
    await waitFor(() => expect(within(nav()).getByRole("link", { name: "News" })).toBeVisible());
    expect(about(offered).getByText("New")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("has words for everything that can happen", async () => {
    const kinds: NewsKind[] = [
      "offered",
      "invited",
      "accepted",
      "waitlisted",
      "refused",
      "missed",
      "asked",
      "check",
      "soon",
      "moved",
      "listed",
      "found",
    ];
    news = kinds.map((kind) => item(kind, { asking: 1 }));
    await renderAt("/news");
    expect(await screen.findByText("1 person is asking for a chair in your game.")).toBeVisible();
    expect(screen.getAllByRole("heading", { level: 2 })).toHaveLength(kinds.length);
    expect(screen.queryByText(/news\.what|\{\{/)).not.toBeInTheDocument();
  });

  it("says elsewhere how much is new, and nothing on an empty page", async () => {
    news = [item("invited"), item("soon")];
    await renderAt("/settings");
    expect(await within(nav()).findByRole("link", { name: "News (2 new)" })).toBeVisible();
    expect(sent).toEqual([]);
    cleanup();
    news = [];
    await renderAt("/news");
    expect(await screen.findByText(/^There's nothing yet\./)).toBeVisible();
  });

  it("says aloud what comes in later, and not what was there", async () => {
    news = [item("invited")];
    await renderAt("/settings");
    await within(nav()).findByRole("link", { name: "News (1 new)" });
    expect(screen.queryByText(/new thing in News/)).not.toBeInTheDocument();
    news = [item("soon"), ...news];
    document.dispatchEvent(new Event("visibilitychange"));
    expect(await screen.findByText("You have 1 new thing in News.")).toBeInTheDocument();
  });

  it("is only for someone signed in, and only of friends where no games are listed", async () => {
    signedIn = false;
    await renderAt("/news");
    expect(
      await within(screen.getByRole("main")).findByRole("link", { name: /sign in/i }),
    ).toBeVisible();
    expect(within(nav()).queryByRole("link", { name: /News/ })).not.toBeInTheDocument();
    cleanup();
    signedIn = true;
    instance.rooms.online = "invite_only";
    news = [
      item("befriend", { game: null, title: "Bo" }),
      item("befriended", { game: null, title: "Cai" }),
      item("messaged", { game: null, title: "Dee" }),
      item("team-wrote", { game: null, title: "Night Owls", thread: "t1" }),
      item("team-answered", { game: null, title: "Eli", thread: "t2" }),
    ];
    await renderAt("/news");
    expect(await screen.findByText("They ask to be your friend.")).toBeVisible();
    expect(screen.getByText("They said yes, so you're friends.")).toBeVisible();
    expect(screen.getByRole("link", { name: "Bo" })).toHaveAttribute("href", "/friends");
    expect(screen.getByRole("link", { name: "Dee" })).toHaveAttribute("href", "/messages");
    const owls = screen.getByRole("link", { name: "Night Owls" });
    expect(owls).toHaveAttribute("href", "/team-messages/t1");
    const eli = screen.getByRole("link", { name: "Eli" });
    expect(eli).toHaveAttribute("href", "/team-messages/t2");
    expect(screen.queryByRole("link", { name: "See all the games" })).toBeNull();
    cleanup();
    await renderAt("/news/email");
    const friends = "Someone asks to be your friend, or says yes";
    expect(await screen.findByLabelText(friends)).toHaveDisplayValue("Don't send it");
    expect(screen.queryByLabelText("Someone invites you")).toBeNull();
  });
});

describe("What someone follows", () => {
  it("can be stopped, one at a time", async () => {
    follows = [
      { id: "f1", space: "Night Owls", person: null },
      { id: "f2", space: "Night Owls", person: "Nia" },
    ];
    const { container } = await renderAt("/news/follows");
    expect(await screen.findByText("Every game in Night Owls")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    const nias = "Games Nia runs in Night Owls";
    await userEvent.click(screen.getByRole("button", { name: `Stop following: ${nias}` }));
    expect(await screen.findByText(`You've stopped following this: ${nias}.`)).toBeVisible();
    expect(sent).toEqual(["/api/follows/f2/remove"]);
    expect(screen.getAllByRole("button", { name: /^Stop following/ })).toHaveLength(1);
    expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
  });

  it("says so when there's nothing", async () => {
    follows = [];
    await renderAt("/news/follows");
    expect(await screen.findByText(/^You don't follow anything yet\./)).toBeVisible();
  });
});

describe("News when they're away", () => {
  it("is chosen for each thing, with quiet hours, in this device's time zone", async () => {
    const { container } = await renderAt("/news/email");
    expect(await screen.findByText(/It goes to ana@example\.org/)).toBeVisible();
    const chair = screen.getByLabelText("A chair comes free for you, or you lose yours");
    expect(chair).toHaveDisplayValue("Don't send it");
    await userEvent.selectOptions(chair, "Straight away");
    await userEvent.selectOptions(screen.getByLabelText("Someone invites you"), "Once a day");
    await userEvent.click(screen.getByLabelText("Send nothing at some hours"));
    await userEvent.selectOptions(screen.getByLabelText("Quiet from"), "11:00 PM");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    const expected = {
      paces: { ...never, seats: "at-once", invitations: "daily" },
      quiet: { from: 23, until: 8 },
      zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
      way: "email",
    };
    expect(sent).toEqual([["/api/news/choices", expected]]);
  });

  it("says why there's nothing to choose", async () => {
    byEmail.address = null;
    await renderAt("/news/email");
    expect(await screen.findByText(/^There's no email address on your account/)).toBeVisible();
    cleanup();
    byEmail.sends = false;
    await renderAt("/news/email");
    expect(await screen.findByText("This site can't send you news.")).toBeVisible();
    cleanup();
    byEmail = { ...byEmail, discord: false };
    await renderAt("/news/email");
    expect(await screen.findByText(/if you add your Discord account/)).toBeVisible();
  });

  it("can go by Discord message, and says if Discord has stopped that", async () => {
    byEmail = { ...byEmail, discord: true };
    const first = await renderAt("/news/email");
    const there = await screen.findByRole("radio", { name: "In a Discord message from our bot" });
    expect(screen.getByRole("radio", { name: "By email, to ana@example.org" })).toBeChecked();
    await userEvent.click(there);
    expect(await axeViolations(first.container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    expect(sent).toEqual([["/api/news/choices", expect.objectContaining({ way: "discord" })]]);
    first.unmount();

    const choices = { ...byEmail.choices, way: "discord" as const };
    byEmail = { ...byEmail, refused: true, choices };
    await renderAt("/news/email");
    expect(await screen.findByRole("alert")).toHaveTextContent(/so nothing is being sent/);
    await userEvent.click(screen.getByRole("radio", { name: /^By email/ }));
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  });

  it("stops from an email's link without signing in, once they say so", async () => {
    signedIn = false;
    const { container } = await renderAt("/news/email#abc123");
    const stop = await screen.findByRole("button", { name: "Stop them all" });
    expect(sent).toEqual([]);
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(stop);
    expect(await screen.findByText(/^They've stopped\./)).toBeVisible();
    expect(sent).toEqual([["/api/news/stop/abc123", {}]]);
  });

  it("shows what they'll get now, once it's stopped", async () => {
    byEmail.choices.paces = { ...never, seats: "daily" };
    await renderAt("/news/email#abc123");
    const chair = () => screen.findByLabelText("A chair comes free for you, or you lose yours");
    expect(await chair()).toHaveDisplayValue("Once a day");
    byEmail = { ...byEmail, choices: { ...byEmail.choices, paces: never } };
    await userEvent.click(screen.getByRole("button", { name: "Stop them all" }));
    await waitFor(async () => expect(await chair()).toHaveDisplayValue("Don't send it"));
  });
});
