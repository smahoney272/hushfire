import { axeViolations } from "@hushfire/ui/testing";
import { fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Moment, Table } from "@hushfire/engine";
import userEvent from "@testing-library/user-event";
import type { GameThere, RecapView } from "../spaces/generated/protocol";
import { renderAt } from "../test/render";

const named = (fact: string, name: string) => ({ fact, value: { name } });
const recap: RecapView = {
  game: "werewolf",
  pack: null,
  started_at: 1_800_000_000,
  minutes: 42,
  names: ["Bo", null, null],
  you: 1,
  ran: false,
  sharing: null,
  notes: [],
  went: {
    format: 1,
    place: { edition: 0, step: 9 },
    view: {
      table: {
        status: "ended",
        winner: "village",
        seats: [0, 1, 2].map((seat) => ({ seat, alive: seat !== 0, badges: [], revealed: [] })),
        roles: ["werewolf", "seer", "villager"],
        deadlines: [],
      },
      reveal: {
        seats: [
          {
            seat: 0,
            facts: [named("role", "werewolf"), named("team", "werewolves")],
            story: [
              {
                when: { phase: "night", number: 1 },
                what: { died: { announced: { phase: "night", number: 1 } } },
              },
            ],
          },
          { seat: 1, facts: [named("role", "seer"), named("team", "village")], story: [] },
          { seat: 2, facts: [named("role", "villager"), named("team", "village")], story: [] },
        ],
      },
    },
    linesBefore: 0,
    lines: [
      { text: { key: "all-seen", details: {} }, to: [] },
      { text: { key: "dawn", details: { night: { number: 1 } } }, to: [] },
      { text: { key: "team-won", details: { team: { name: "village" } } }, to: [] },
    ],
  },
};

const played = (id: string, group: string | null): GameThere => ({
  id,
  game: "werewolf",
  pack: null,
  group,
  players: 3,
  started_at: 1_800_000_000,
  minutes: 42,
});

let answers: Record<string, unknown>;
beforeEach(() => {
  answers = {};
  vi.stubGlobal("fetch", (path: string) => {
    const answer = answers[path];
    if (answer !== undefined) return Promise.resolve(Response.json(answer));
    return Promise.resolve(Response.json({ reason: "not-found" }, { status: 404 }));
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
});

describe("Looking back on a game", () => {
  it.each([
    ["/you/games/g1", "/api/account/games/g1/recap", "Your games"],
    ["/spaces/s1/games/p1", "/api/spaces/s1/games/p1/recap", "Past games"],
  ])("at %s says who was who, and what happened from the start", async (path, from, back) => {
    answers[from] = recap;
    const { container } = await renderAt(path);
    expect(await screen.findByRole("heading", { name: "How it really went" })).toBeVisible();
    const people = screen.getAllByRole("heading", { level: 3 });
    // Whoever they don't know is only a seat.
    expect(people.map((one) => one.textContent)).toEqual(["Bo", "Seat 2 (you)", "Seat 3"]);
    expect(within(people[0]?.closest("li") as HTMLElement).getByText(/Died\./)).toBeVisible();
    const story = screen.getByRole("region", { name: "Everything that happened" });
    const lines = within(story).getAllByRole("listitem");
    expect(lines).toHaveLength(3);
    expect(lines[2]).toHaveTextContent(/village/i);
    expect(screen.getByRole("link", { name: back })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("lists the chapters of a video for someone who was in it", async () => {
    answers["/api/account/games/g1/recap"] = recap;
    answers["/api/account/games/g1/chapters"] = [
      { when: { phase: "night", number: 1 }, at: 1_800_000_000 },
      { when: { phase: "night", number: 2 }, at: 1_800_000_125 },
      { when: null, at: 1_800_000_300 },
    ];
    const { container } = await renderAt("/you/games/g1");
    await userEvent.click(await screen.findByRole("button", { name: "Make the chapters" }));
    const list = await screen.findByLabelText<HTMLTextAreaElement>("Chapters");
    expect(list.value.split("\n")).toEqual(["0:00 Night 1", "2:05 Night 2", "5:00 Who was who"]);
    // It began a minute before the game did.
    const began = screen.getByLabelText<HTMLInputElement>("When your video begins");
    const sooner = new Date(new Date(`${began.value}Z`).getTime() - 60_000);
    fireEvent.change(began, { target: { value: sooner.toISOString().slice(0, 19) } });
    expect(list.value.split("\n")[1]).toBe("1:00 Night 1");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says when there's nothing there for them", async () => {
    const { container } = await renderAt("/you/games/g2");
    expect(await screen.findByRole("alert")).toHaveTextContent(/no game here for you/);
    expect(await axeViolations(container)).toEqual([]);
  });
});

const table = (living: boolean[]): Table => ({
  status: "playing",
  phase: "night",
  seats: living.map((alive, seat) => ({ seat, alive, badges: [], revealed: [] })),
  roles: ["werewolf", "seer", "villager"],
  deadlines: [],
});
const toldRole = (seat: number, about: number, shown: string, truth = shown) => ({
  seat,
  what: {
    told: { about: { seat: about }, ...named("role", shown) },
    truth: { name: truth },
    correct: shown === truth,
    chosenBy: shown === truth ? "truth" : "facilitator",
  },
});
const truly = (dead: boolean) =>
  ["werewolf", "seer", "villager"].map((role, seat) => ({
    seat,
    alive: !(dead && seat === 0),
    facts: [named("role", role)],
  }));
const quiet = { lines: [], told: [], did: [] };
const moments: Moment[] = [
  {
    ...quiet,
    table: table([true, true, true]),
    lines: [{ text: { key: "all-seen", details: {} }, to: [] }],
  },
  {
    ...quiet,
    told: [0, 1, 2].map((seat) =>
      toldRole(seat, seat, ["werewolf", "seer", "villager"][seat] ?? ""),
    ),
  },
  { ...quiet, truth: truly(false) },
  // Bo's own seat is 0. The seer is told wrong about them.
  { ...quiet, told: [toldRole(1, 0, "villager", "werewolf")] },
  { ...quiet, truth: truly(true) },
  {
    ...quiet,
    table: table([false, true, true]),
    lines: [{ text: { key: "dawn", details: { night: { number: 1 } } }, to: [] }],
  },
];

const inside = (part: HTMLElement) => within(part);
type Part = ReturnType<typeof inside>;

describe("Stepping through a game", () => {
  const open = async () => {
    answers["/api/account/games/g1/recap"] = recap;
    answers["/api/account/games/g1/replay"] = moments;
    const shown = await renderAt("/you/games/g1");
    await userEvent.click(await screen.findByRole("button", { name: "Step through it" }));
    const part = await screen.findByRole("region", { name: "Moment by moment" });
    expect(within(part).getByRole("heading", { name: "Moment by moment" })).toHaveFocus();
    return { ...shown, part: inside(part) };
  };
  const next = (part: Part) => userEvent.click(part.getByRole("button", { name: "Next" }));
  const seat = (part: Part, name: string) =>
    part.getAllByRole("button", { name: new RegExp(`^${name}`) })[0]?.closest("li");

  it("shows only what everyone saw, until another side is chosen", async () => {
    const { part, container } = await open();
    expect(part.getByText("Moment 1 of 2")).toBeVisible();
    expect(seat(part, "Bo")).not.toHaveTextContent("Werewolf");
    expect(await axeViolations(container)).toEqual([]);
    await next(part);
    expect(part.getByText("Moment 2 of 2")).toBeVisible();
    expect(seat(part, "Bo")).toHaveTextContent(/dead/i);
    // There's no more, and it stays where it is.
    await next(part);
    expect(part.getByText("Moment 2 of 2")).toBeVisible();
  });

  it("shows what one player knew then, whether or not it was so", async () => {
    const { part } = await open();
    await userEvent.selectOptions(part.getByLabelText("See it as"), "Seat 2 (you)");
    expect(part.getByText("Moment 1 of 4")).toBeVisible();
    await next(part);
    expect(seat(part, "Seat 2")).toHaveTextContent("Seer");
    expect(seat(part, "Bo")).not.toHaveTextContent("Villager");
    await next(part);
    expect(seat(part, "Bo")).toHaveTextContent("Villager");
    expect(part.queryByText(/In truth/)).toBeNull();
    // Bo was never told anything more, so there's less to step through.
    await userEvent.selectOptions(part.getByLabelText("See it as"), "Bo");
    expect(part.getByText("Moment 2 of 3")).toBeVisible();
  });

  it("shows how it really was, with what wasn't so and a death nobody knew of", async () => {
    const { part, container } = await open();
    await userEvent.selectOptions(part.getByLabelText("See it as"), "It really was");
    const slider = part.getByRole("slider", { name: "Where in the game" });
    expect(slider).toHaveAttribute("aria-valuetext", "Moment 1 of 6");
    for (let to = 1; to <= 3; to += 1) await next(part);
    expect(part.getByText(/In truth/)).toBeVisible();
    expect(seat(part, "Bo")).toHaveTextContent("Werewolf");
    expect(seat(part, "Bo")).toHaveTextContent(/alive/i);
    await next(part);
    expect(seat(part, "Bo")).toHaveTextContent(/dead/i);
    expect(part.getByText(/^Nothing was said/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says when it didn't load", async () => {
    answers["/api/account/games/g1/recap"] = recap;
    await renderAt("/you/games/g1");
    await userEvent.click(await screen.findByRole("button", { name: "Step through it" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("That didn't load.");
  });
});

describe("Sharing a game", () => {
  const link = "ab".repeat(32);
  const said = `${window.location.origin}/recaps/${link}`;

  it("is offered to whoever was in it, who can turn the link off", async () => {
    answers["/api/account/games/g1/recap"] = { ...recap, sharing: { link: null } };
    answers["/api/account/games/g1/share"] = null;
    const { container } = await renderAt("/you/games/g1");
    const part = inside(await screen.findByRole("region", { name: "Share it" }));
    answers["/api/account/games/g1/recap"] = { ...recap, sharing: { link } };
    await userEvent.click(part.getByRole("button", { name: "Make a link" }));
    expect(await part.findByLabelText("Link to this game")).toHaveValue(said);
    expect(await axeViolations(container)).toEqual([]);
    answers["/api/account/games/g1/recap"] = { ...recap, sharing: { link: null } };
    await userEvent.click(part.getByRole("button", { name: "Turn the link off" }));
    expect(await part.findByRole("button", { name: "Make a link" })).toBeVisible();
  });

  it("isn't offered where games can't be shared", async () => {
    answers["/api/account/games/g1/recap"] = recap;
    await renderAt("/you/games/g1");
    await screen.findByRole("heading", { name: "Everything that happened" });
    expect(screen.queryByRole("region", { name: "Share it" })).toBeNull();
  });

  it("shows anyone with the link how it went, by seat number", async () => {
    const { game, pack, started_at, minutes, went } = recap;
    answers[`/api/recaps/${link}`] = { game, pack, started_at, minutes, went };
    answers[`/api/recaps/${link}/replay`] = moments;
    const { container } = await renderAt(`/recaps/${link}`);
    expect(await screen.findByRole("heading", { name: "Everything that happened" })).toBeVisible();
    expect(screen.queryByText(/\bBo\b/)).toBeNull();
    expect(screen.queryByText(/\(you\)/)).toBeNull();
    expect(screen.getAllByText(/Seat 1/).length).toBeGreaterThan(0);
    expect(screen.queryByRole("region", { name: "Share it" })).toBeNull();
    expect(screen.queryByRole("region", { name: "Keep a copy" })).toBeNull();
    expect(document.querySelector('meta[name="robots"]')).toHaveAttribute("content", "noindex");
    await userEvent.click(screen.getByRole("button", { name: "Step through it" }));
    expect(await screen.findByRole("region", { name: "Moment by moment" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says so when the link leads nowhere", async () => {
    await renderAt(`/recaps/${link}`);
    expect(await screen.findByRole("alert")).toHaveTextContent("There's no game at this link.");
  });
});

describe("What the Narrator wrote", () => {
  const note = { id: "n1", words: "A close one.", mine: false, hidden: false };

  it("is shown to whoever looks back, who can report it and not change it", async () => {
    answers["/api/account/games/g1/recap"] = { ...recap, notes: [note] };
    const { container } = await renderAt("/you/games/g1");
    expect(await screen.findByText("A close one.")).toBeVisible();
    expect(screen.getByText("Report this note")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Save the note" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("is written by whoever ran it, and can be taken out", async () => {
    answers["/api/account/games/g1/recap"] = { ...recap, ran: true, you: null };
    answers["/api/account/games/g1/note"] = null;
    const { container } = await renderAt("/you/games/g1");
    const field = await screen.findByLabelText("Write a note about this game");
    await userEvent.type(field, "A close one.");
    const mine = { ...note, mine: true };
    answers["/api/account/games/g1/recap"] = { ...recap, ran: true, you: null, notes: [mine] };
    await userEvent.click(screen.getByRole("button", { name: "Save the note" }));
    expect(await screen.findByLabelText("Change your note")).toHaveValue("A close one.");
    expect(screen.getByRole("button", { name: "Take the note out" })).toBeVisible();
    expect(screen.queryByText("Report this note")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says so when a moderator hid it, and can't be written again", async () => {
    const hidden = { ...note, mine: true, hidden: true };
    answers["/api/account/games/g1/recap"] = { ...recap, ran: true, you: null, notes: [hidden] };
    await renderAt("/you/games/g1");
    expect(await screen.findByText(/^A moderator hid this/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Save the note" })).toBeNull();
  });
});

describe("Keeping a copy of a recap", () => {
  it("is for whoever ran the game, and has what the page has", async () => {
    const files: Blob[] = [];
    vi.stubGlobal(
      "URL",
      Object.assign(URL, {
        createObjectURL: (file: Blob) => (files.push(file), "blob:x"),
        revokeObjectURL: () => undefined,
      }),
    );
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    answers["/api/account/games/g1/recap"] = { ...recap, ran: true, you: null };
    const { container } = await renderAt("/you/games/g1");
    await userEvent.click(await screen.findByRole("button", { name: "Save as text" }));
    const said = await files[0]?.text();
    expect(said).toContain("- Bo · Werewolf");
    expect(said).toContain("- Seat 3 · Villager");
    expect(said).toMatch(/^3\. .*village/im);
    await userEvent.click(screen.getByRole("button", { name: "Save as data" }));
    expect(JSON.parse((await files[1]?.text()) ?? "")).toMatchObject({ names: ["Bo", null, null] });
    expect(await axeViolations(container)).toEqual([]);
    vi.restoreAllMocks();
  });

  it("isn't offered to anyone else", async () => {
    answers["/api/account/games/g1/recap"] = recap;
    await renderAt("/you/games/g1");
    await screen.findByRole("button", { name: "Step through it" });
    expect(screen.queryByRole("button", { name: "Save as text" })).toBeNull();
  });
});

describe("The past games of a space", () => {
  it("lists them, each with how it went", async () => {
    answers["/api/spaces/s1/games"] = [played("p1", null), played("p2", "Quiet table")];
    const { container } = await renderAt("/spaces/s1/games");
    const links = await screen.findAllByRole("link", { name: /^How it went: Folk Werewolf/ });
    expect(links.map((link) => link.getAttribute("href"))).toEqual([
      "/spaces/s1/games/p1",
      "/spaces/s1/games/p2",
    ]);
    expect(screen.getByText("In Quiet table")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });
});
