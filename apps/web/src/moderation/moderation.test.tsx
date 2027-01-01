import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountView } from "../account/generated/protocol";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type { AppealRow, CaseRow, CaseView, Desk, Statement } from "./generated/protocol";

const YEAR = 365 * 24 * 3600;
const now = Math.floor(Date.now() / 1000);

const account = (more: Partial<AccountView> = {}): AccountView => ({
  id: "a7c1",
  age_band: "18+",
  age_asked: null,
  country: null,
  methods: [{ id: "m1", kind: "email", label: "ada@example.org", added: 0, last_used: null }],
  recovery_codes_left: 0,
  team: null,
  banned: false,
  unseen: 0,
  profile: { name: null, pronouns: null, pronouns_for: "everyone", picture: null },
  photo: null,
  ...more,
});

const statement = (more: Partial<Statement> = {}): Statement => ({
  action: "a1",
  kind: "ban",
  in_room: false,
  place: null,
  rule: "threats",
  reason: "You threatened Cai.",
  called: null,
  flagged: false,
  automatic: false,
  given: now - 3600,
  ends: now + YEAR,
  lifted: null,
  appeal_by: now + YEAR / 2,
  can_appeal: true,
  appeals: [],
  ...more,
});

const row = (more: Partial<CaseRow> = {}): CaseRow => ({
  id: "c1",
  category: "abuse",
  urgent: false,
  reports: 1,
  opened: now - 3600,
  due: now + 3600,
  status: "open",
  mine: false,
  place: null,
  ...more,
});

const named = (name: string, seat: number) => ({
  person: seat + 1,
  name,
  pronouns: null,
  narrator: false,
  seat,
});

/** What a player's screen showed when they reported Cai. */
const evidence = {
  version: 1,
  at: now,
  reporter: named("Ana", 0),
  reported: named("Cai", 1),
  room: {
    people: [
      { seat: 0, name: "Ana", connected: true },
      { seat: 1, name: "Cai", connected: true },
    ],
    deadlines: [],
    now,
    game: "werewolf",
  },
  waiting: [],
  screen: {
    format: 1,
    place: { edition: 0, step: 1 },
    linesBefore: 0,
    lines: [],
    view: {
      table: {
        status: "playing",
        phase: "discussion",
        day: 1,
        seats: [0, 1].map((seat) => ({ seat, alive: true, revealed: [], badges: [] })),
      },
      you: { seat: 0, told: [], prompts: [] },
    },
  },
};

const view = (more: Partial<CaseView> = {}): CaseView => ({
  row: row(),
  acting_for: null,
  reports: [{ made: now, category: "abuse", words: "He won't stop.", evidence, photo: null }],
  room: "r1",
  name: null,
  measures: [],
  messages: [],
  history: [],
  others: 2,
  dismissed: 1,
  hold: false,
  referrals: null,
  decision: null,
  ...more,
});

const claimed = (more: Partial<CaseView> = {}): CaseView =>
  view({
    row: row({ status: "claimed", mine: true }),
    measures: ["note", "warning", "remove-from-game", "ban"],
    ...more,
  });

/** A server that gives each route its answer, and records what was sent. */
function server(routes: Record<string, [number, unknown]>) {
  const sent: { path: string; body: unknown }[] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const method = init?.method ?? "GET";
    if (method === "POST") sent.push({ path, body: JSON.parse(init?.body as string) as unknown });
    const [status, body] = routes[`${method} ${path}`] ?? [404, null];
    return Promise.resolve(new Response(body === null ? null : JSON.stringify(body), { status }));
  });
  return sent;
}

const press = (name: string | RegExp) => userEvent.click(screen.getByRole("button", { name }));

const before = instance.accounts.methods;
beforeEach(() => {
  instance.accounts.methods = ["email"];
});
afterEach(() => {
  instance.accounts.methods = before;
  vi.unstubAllGlobals();
});

describe("a decision's page", () => {
  it("says what, which rule, why and until when, and takes an appeal", async () => {
    const appealed = statement({
      can_appeal: false,
      appeals: [{ made: now, in_place: false, decision: null }],
    });
    const sent = server({
      "GET /api/actions/a1": [200, statement()],
      "POST /api/actions/a1/appeal": [201, appealed],
    });
    const { container } = await renderAt("/decision/a1");
    expect(await screen.findByText("Your account was banned")).toBeVisible();
    expect(screen.getByText(/Which rule: A real threat of harm/)).toBeVisible();
    expect(screen.getByText("You threatened Cai.")).toBeVisible();
    expect(screen.getByText(/A person decided this/)).toBeVisible();
    expect(screen.getByText(/It ends on/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    await press("Send the appeal");
    expect(screen.getByRole("alert")).toHaveTextContent("Say why.");
    expect(screen.getByLabelText("Why was it wrong?")).toBeInvalid();
    expect(sent).toEqual([]);
    await userEvent.type(screen.getByLabelText("Why was it wrong?"), "It wasn't me.");
    await press("Send the appeal");
    expect(await screen.findByText(/You appealed on/)).toBeVisible();
    expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
    expect(screen.queryByRole("button", { name: "Send the appeal" })).toBeNull();
    expect(sent).toEqual([{ path: "/api/actions/a1/appeal", body: { words: "It wasn't me." } }]);
  });

  it("shows what was decided about an appeal, and that the same person decided it", async () => {
    const decision = { overturned: true, reason: "You're right.", at: now, same_person: true };
    const lifted = statement({
      lifted: now,
      can_appeal: false,
      appeals: [{ made: now - 60, in_place: false, decision }],
    });
    server({ "GET /api/actions/a1": [200, lifted] });
    await renderAt("/decision/a1");
    expect(await screen.findByText(/The appeal succeeded/)).toBeVisible();
    expect(screen.getByText("You're right.")).toBeVisible();
    expect(screen.getByText(/There was nobody else/)).toBeVisible();
  });

  it.each([
    ["it's too late", statement({ appeal_by: now - 1, can_appeal: false })],
    ["it has been undone", statement({ lifted: now, can_appeal: false })],
  ])("offers no appeal once %s", async (_, shown) => {
    server({ "GET /api/actions/a1": [200, shown] });
    await renderAt("/decision/a1");
    await screen.findByText("You threatened Cai.");
    expect(screen.queryByRole("heading", { name: "Appeal" })).toBeNull();
  });

  it("says when a link is wrong", async () => {
    server({});
    await renderAt("/decision/nope");
    expect(await screen.findByRole("alert")).toHaveTextContent("no decision with this link");
  });
});

describe("a report's page", () => {
  const report = { id: "r1", category: "abuse", made: now, decision: null };

  it("says it's waiting, then what was decided", async () => {
    server({ "GET /api/reports/r1": [200, report] });
    const { container, unmount } = await renderAt("/report/r1");
    expect(await screen.findByText(/waiting to be decided/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    unmount();
    const decision = { acted: true, reason: "Thank you.", at: now };
    server({ "GET /api/reports/r1": [200, { ...report, decision }] });
    await renderAt("/report/r1");
    expect(await screen.findByText(/Something was done about it/)).toBeVisible();
    expect(screen.getByText("Thank you.")).toBeVisible();
  });
});

describe("the account's standing", () => {
  it("shows a banned account why, then says it has been seen", async () => {
    let unseen = 1;
    const sent = server({
      "GET /api/account/actions": [200, [statement()]],
      "GET /api/account/reports": [200, []],
      "GET /api/account/sessions": [200, []],
      "POST /api/account/actions/a1/seen": [204, null],
    });
    const rest = globalThis.fetch;
    vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
      if (path.endsWith("/seen")) unseen = 0;
      return path === "/api/account"
        ? Promise.resolve(Response.json(account({ banned: true, unseen })))
        : rest(path, init);
    });
    const { container } = await renderAt("/account");
    expect(await screen.findByText(/Your account is banned here/)).toBeVisible();
    const decisions = await screen.findByRole("region", { name: "Decisions about you" });
    expect(within(decisions).getByText("You threatened Cai.")).toBeVisible();
    expect(within(decisions).getByRole("link")).toHaveAttribute("href", "/decision/a1");
    await waitFor(() =>
      expect(sent).toContainEqual({ path: "/api/account/actions/a1/seen", body: {} }),
    );
    expect(await screen.findByRole("link", { name: "Account" })).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("counts notices beside the account's link", async () => {
    server({ "GET /api/account": [200, account({ unseen: 2 })] });
    await renderAt("/");
    expect(await screen.findByRole("link", { name: "Account (2 notices)" })).toBeVisible();
    expect(screen.queryByRole("link", { name: "Moderation" })).toBeNull();
  });
});

describe("the team's desk", () => {
  const appeal = (more: Partial<AppealRow> = {}): AppealRow => ({
    statement: statement({
      can_appeal: false,
      appeals: [{ made: now, in_place: false, decision: null }],
    }),
    words: "It wasn't me.",
    contact: "cai@example.org",
    due: now - 60,
    someone_else: false,
    ...more,
  });
  const desk = (more: Partial<Desk> = {}): Desk => ({
    role: "moderator",
    elsewhere: [],
    held: [],
    cases: [row({ id: "c2", category: "threats", urgent: true, reports: 3 }), row()],
    appeals: [],
    ages: [],
    ...more,
  });

  it("is linked for the team, and lists cases as the server ordered them", async () => {
    server({
      "GET /api/account": [200, account({ team: "moderator" })],
      "GET /api/moderation": [200, desk()],
    });
    const { container } = await renderAt("/");
    await userEvent.click(await screen.findByRole("link", { name: "Moderation" }));
    const cases = await screen.findByRole("region", { name: "2 cases" });
    const [first, second] = within(cases).getAllByRole("listitem");
    expect(first).toHaveTextContent(/A real threat of harm.*Urgent.*3 reports · Due by/);
    expect(second).toHaveTextContent(/Abuse.*1 report · .*Nobody has claimed it/);
    expect(screen.getByText("No appeals are waiting.")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("decides an appeal, once something is chosen and a reason given", async () => {
    const sent = server({
      "GET /api/moderation": [200, desk({ appeals: [appeal()] })],
      "POST /api/moderation/appeals/a1": [204, null],
    });
    const { container } = await renderAt("/moderation");
    expect(await screen.findByText("It wasn't me.")).toBeVisible();
    expect(screen.getByText(/Overdue since/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(screen.getByLabelText("Why?"), "You're right.");
    await press("Decide the appeal");
    expect(await screen.findByRole("alert")).toHaveTextContent("Choose something");
    await userEvent.click(screen.getByRole("radio", { name: "Undo it" }));
    await press("Decide the appeal");
    await waitFor(() =>
      expect(sent).toEqual([
        {
          path: "/api/moderation/appeals/a1",
          body: { overturn: true, reason: "You're right." },
        },
      ]),
    );
  });

  it("leaves an appeal to someone else when whoever looks took the action", async () => {
    server({ "GET /api/moderation": [200, desk({ appeals: [appeal({ someone_else: true })] })] });
    await renderAt("/moderation");
    expect(await screen.findByText(/someone else has to decide/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Decide the appeal" })).toBeNull();
  });

  it("asks whether someone is as old as they say, without the date they gave", async () => {
    const asks = { account: "p1", name: "Kit", from: "13-15", to: "18+", made: now, asked: now };
    const sent = server({
      "GET /api/moderation": [200, desk({ ages: [asks] })],
      "POST /api/moderation/ages/p1": [204, null],
    });
    const { container } = await renderAt("/moderation");
    const part = await screen.findByRole("region", { name: "1 person says they're older" });
    expect(within(part).getByRole("heading", { name: "Kit" })).toBeVisible();
    expect(part).toHaveTextContent("13 to 15 now, and says 18 or over");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(within(part).getByLabelText("Why"), "They showed me.");
    await press("Send the answer");
    expect(await screen.findByRole("alert")).toHaveTextContent("Choose something");
    await userEvent.click(screen.getByRole("radio", { name: "Yes, change their age group" }));
    await press("Send the answer");
    await waitFor(() =>
      expect(sent).toEqual([
        {
          path: "/api/moderation/ages/p1",
          body: { agree: true, reason: "They showed me." },
        },
      ]),
    );
  });

  it("says who can't see it", async () => {
    server({ "GET /api/moderation": [403, { reason: "not-allowed" }] });
    await renderAt("/moderation");
    expect(await screen.findByRole("alert")).toHaveTextContent("don't have permission");
    expect(screen.queryByText("No reports are waiting.")).toBeNull();
  });
});

describe("a case", () => {
  it("shows the evidence, and offers nothing until it's claimed", async () => {
    server({
      "GET /api/moderation/cases/c1": [200, view()],
      "POST /api/moderation/cases/c1/claim": [200, claimed()],
    });
    const { container } = await renderAt("/moderation/c1");
    expect(await screen.findByText("He won't stop.")).toBeVisible();
    expect(screen.getByText("About: Cai")).toBeVisible();
    expect(screen.getByText(/2 other cases about this person. 1 needed no action/)).toBeVisible();
    await userEvent.click(screen.getByText("What their screen showed"));
    expect(screen.getByRole("list", { name: /Seats/ })).toHaveTextContent(/Ana.*Cai/);
    expect(screen.queryByLabelText("What will you do?")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);

    await press("Claim the case");
    expect(await screen.findByLabelText("What will you do?")).toBeVisible();
    expect(screen.getByRole("heading", { name: "What to do" })).toHaveFocus();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("bans for a time, under a rule, starting from the usual words", async () => {
    const sent = server({
      "GET /api/moderation/cases/c1": [200, claimed()],
      "POST /api/moderation/cases/c1/actions": [200, claimed()],
    });
    await renderAt("/moderation/c1");
    const kind = await screen.findByLabelText("What will you do?");
    // A note is private, so it has no rule and no usual words.
    expect(screen.getByText("Only moderators see this.")).toBeVisible();
    const usual = () => screen.getAllByRole("button", { name: "Start from the usual words" });
    expect(usual(), "only for closing the case").toHaveLength(1);
    await userEvent.selectOptions(kind, "Ban the account");
    await userEvent.selectOptions(screen.getByLabelText("For how long?"), "30 days");
    await userEvent.selectOptions(screen.getByLabelText("Under which rule?"), "threats");
    const [start] = usual();
    if (start) await userEvent.click(start);
    await press("Do it");
    const reason = "You threatened someone with real harm. That's never allowed here.";
    await waitFor(() =>
      expect(sent).toEqual([
        {
          path: "/api/moderation/cases/c1/actions",
          body: { kind: "ban", reason, rule: "threats", days: 30 },
        },
      ]),
    );
  });

  it("shows what the name check found, and allows it", async () => {
    const checked = { outcome: "refused", part: "name", text: "Ana Spic" } as const;
    const evidence = { version: 1, check: checked };
    const reports = [
      { made: now, category: "other" as const, words: "It's my surname.", evidence, photo: null },
    ];
    const name = { checked, allowed: false };
    const shown = claimed({ measures: ["note"], reports, name });
    const sent = server({
      "GET /api/moderation/cases/c1": [200, shown],
      "POST /api/moderation/cases/c1/name": [200, { ...shown, name: { ...name, allowed: true } }],
    });
    const { container } = await renderAt("/moderation/c1");
    expect(await screen.findByText(/“Ana Spic” was refused as a name/)).toBeVisible();
    expect(screen.getByText("It's my surname.")).toBeVisible();
    expect(screen.queryByText(/can't show this report's evidence/)).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    const section = within(screen.getByRole("region", { name: "The name check" }));
    await userEvent.click(section.getByText("Allow it"));
    await userEvent.type(section.getByLabelText("Why?"), "A real surname.");
    await userEvent.click(section.getByRole("button", { name: "Allow it for anyone" }));
    expect(await section.findByText("It's allowed here now, for anyone.")).toBeVisible();
    expect(sent.at(-1)).toEqual({
      path: "/api/moderation/cases/c1/name",
      body: { allow: true, reason: "A real surname." },
    });
  });

  it("says when nobody reported a name, and offers its own usual words", async () => {
    const checked = { outcome: "flagged", part: "name", text: "Nazi Hunter" } as const;
    const evidence = { version: 1, check: checked };
    const reports = [{ made: now, category: "other" as const, words: "", evidence, photo: null }];
    const measures = ["note" as const, "force-rename" as const];
    const name = { checked, allowed: false };
    server({
      "GET /api/moderation/cases/c1": [200, claimed({ measures, reports, name })],
    });
    await renderAt("/moderation/c1");
    expect(await screen.findByText(/Nobody reported this/)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("What will you do?"), "force-rename");
    const [usual] = screen.getAllByRole("button", { name: "Start from the usual words" });
    if (usual) await userEvent.click(usual);
    expect(screen.getByDisplayValue(/The name you used isn't allowed/)).toBeVisible();
  });

  it("shows what a reported pack said, though it may be gone", async () => {
    const pack = {
      fingerprint: "sha256:abc",
      id: "lantern",
      version: "1.0.0",
      licence: "CC-BY-4.0",
      words: "[en] role-lamplighter = Lamplighter",
      whole: false,
    };
    const evidence = { version: 1, pack };
    const reports = [
      { made: now, category: "content-policy" as const, words: "", evidence, photo: null },
    ];
    server({
      "GET /api/moderation/cases/c1": [
        200,
        claimed({ measures: ["note", "unpublish-pack"], reports }),
      ],
    });
    const { container } = await renderAt("/moderation/c1");
    expect(await screen.findByText(/The game pack lantern, version 1\.0\.0/)).toBeVisible();
    await userEvent.click(screen.getByText("What the pack said"));
    expect(screen.getByText(/Lamplighter/)).toBeVisible();
    expect(screen.getByText(/more than a report can keep/)).toBeVisible();
    expect(screen.getByRole("option", { name: "Unpublish the pack" })).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("shows what a reported listing said, and hides it", async () => {
    const listing = {
      starts_at: now,
      says: { title: "Night of Ash", about: "Cheap coins here.", game: "werewolf" },
      by: "Nia",
      space: "Night Owls",
      group: "Tuesdays",
    };
    const host = { about: "Coins every night.", links: ["https://coins.example"] };
    const evidence = { version: 1, listing, host };
    const reports = [{ made: now, category: "abuse" as const, words: "", evidence, photo: null }];
    const sent = server({
      "GET /api/moderation/cases/c1": [
        200,
        claimed({ measures: ["note", "hide-listing"], reports }),
      ],
    });
    const { container } = await renderAt("/moderation/c1");
    const from = "Nia listed this for everyone, from Tuesdays, in Night Owls:";
    expect(await screen.findByText(from)).toBeVisible();
    expect(screen.getByText("Night of Ash")).toBeVisible();
    expect(screen.getByText("Cheap coins here.")).toBeVisible();
    expect(screen.getByText("Nia said this about themselves:")).toBeVisible();
    expect(screen.getByText("Coins every night.")).toBeVisible();
    // It's there to read, not to follow.
    expect(screen.getByText("https://coins.example")).toBeVisible();
    expect(screen.queryByRole("link", { name: "https://coins.example" })).toBeNull();
    expect(screen.getByText(/^Folk Werewolf, to start on /)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(screen.getByLabelText("What will you do?"), "hide-listing");
    expect(screen.getByText("It isn't on the public list any more.")).toBeVisible();
    await userEvent.type(screen.getByLabelText("Why?"), "No adverts.");
    await press("Do it");
    expect(sent.at(-1)).toEqual({
      path: "/api/moderation/cases/c1/actions",
      body: { kind: "hide-listing", reason: "No adverts.", rule: "abuse" },
    });
  });

  it("shows what someone wrote when they asked for a seat", async () => {
    const asked = {
      title: "Night of Ash",
      called: "Sol",
      note: "You'd better let me in.",
      answers: [{ question: "Have you played before?", answer: "Guess." }],
    };
    const evidence = { version: 1, asked };
    const reports = [{ made: now, category: "abuse" as const, words: "", evidence, photo: null }];
    server({ "GET /api/moderation/cases/c1": [200, claimed({ reports })] });
    const { container } = await renderAt("/moderation/c1");
    const lead = "Sol asked for a chair in “Night of Ash”, and wrote this to whoever runs it:";
    expect(await screen.findByText(lead)).toBeVisible();
    expect(screen.getByText("You'd better let me in.")).toBeVisible();
    expect(screen.getByText("Have you played before?")).toBeVisible();
    expect(screen.getByText("Guess.")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("shows a reported direct message among those round it, even if it was taken back", async () => {
    const line = { at: 1_800_000_000, taken_back: false };
    const messages = [
      { ...line, id: "m1", by_reporter: true, words: "What is it?" },
      { ...line, id: "m2", by_reporter: false, words: "You tapioca.", taken_back: true },
    ];
    const direct = { message: "m2", reported: "Ana", reporter: "Bo", messages };
    const evidence = { version: 1, direct };
    const reports = [{ made: now, category: "abuse" as const, words: "", evidence, photo: null }];
    server({ "GET /api/moderation/cases/c1": [200, claimed({ reports })] });
    const { container } = await renderAt("/moderation/c1");
    const lead = "Bo reported what Ana wrote to them outside a game.";
    expect(await screen.findByText(lead)).toBeVisible();
    expect(screen.getByText("What is it?")).toBeVisible();
    expect(screen.getByText("You tapioca. (taken back)")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("shows a reported photo only when asked to, and takes it down", async () => {
    const reports = [
      { made: now, category: "abuse" as const, words: "", evidence: { version: 1 }, photo: "r2" },
    ];
    const shown = claimed({ measures: ["note", "remove-photo"], reports });
    const sent = server({
      "GET /api/moderation/cases/c1": [200, shown],
      "POST /api/moderation/cases/c1/actions": [200, { ...shown, measures: ["note"] }],
    });
    const { container } = await renderAt("/moderation/c1");
    const photo = await screen.findByText("The photo they had");
    // Asking for it is what's logged, so nothing asks before they do.
    expect(container.querySelector("img")).toBeNull();
    await userEvent.click(photo);
    expect(await screen.findByAltText("The photo that was reported")).toHaveAttribute(
      "src",
      "/api/moderation/cases/c1/photos/r2",
    );
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(screen.getByLabelText("What will you do?"), "remove-photo");
    expect(screen.getByText(/nobody can upload the same one again/)).toBeVisible();
    const [usual] = screen.getAllByRole("button", { name: "Start from the usual words" });
    if (usual) await userEvent.click(usual);
    await press("Do it");
    expect(sent.at(-1)?.body).toMatchObject({
      kind: "remove-photo",
      reason: "Your photo isn't allowed here. You can choose another.",
    });
  });

  it("shows a reported message among those round it, and takes it down or mutes whoever wrote it", async () => {
    const message = (id: string, words: string, more = {}) => ({
      id,
      channel: { id: "narrator", line: 1 },
      from: { person: 2, name: "Cai", seat: 1 },
      yours: false,
      at: now,
      says: { words: { words, links: [] } },
      ...more,
    });
    const chat = {
      message: "m2",
      words: "You're all idiots.",
      claim: "seer",
      earlier_words: ["You're all fools."],
      messages: [
        message("m1", "Good morning", {
          from: undefined,
          says: { words: { words: "Good morning", links: [], claim: "seer" } },
        }),
        message("m2", "You're all idiots."),
        message("m3", "", { says: { removed: "narrator" } }),
      ],
    };
    const reports = [
      {
        made: now,
        category: "abuse" as const,
        words: "",
        evidence: { ...evidence, chat },
        photo: null,
      },
    ];
    const measures = [
      "note" as const,
      "remove-message" as const,
      "mute-chat" as const,
      "mute-voice" as const,
    ];
    const shown = claimed({ reports, measures, messages: ["m2"] });
    const sent = server({
      "GET /api/moderation/cases/c1": [200, shown],
      "POST /api/moderation/cases/c1/actions": [200, shown],
    });
    const { container } = await renderAt("/moderation/c1");
    const heading = await screen.findByRole("heading", { name: "What was written" });
    const channel = heading.nextElementSibling as HTMLElement;
    expect(channel).toHaveTextContent("In the channel “Cai, in private”");
    const items = within(channel.nextElementSibling as HTMLElement).getAllByRole("listitem");
    // The three messages, and what one of them said before.
    expect(items).toHaveLength(4);
    expect(items[1]).toHaveTextContent(/Before it was changed, it said:.*You're all fools\./);
    expect(items[0]).toHaveTextContent(
      /Someone, without their name.*Claims to be: Seer\. Good morning/,
    );
    expect(items[1]).toHaveTextContent(/Reported: Cai.*You're all idiots\./);
    expect(items[3]).toHaveTextContent("Taken down by the Narrator");

    await userEvent.selectOptions(screen.getByLabelText("What will you do?"), "remove-message");
    expect(screen.getByLabelText("Which message?")).toHaveDisplayValue(
      "Claims to be: Seer. You're all idiots.",
    );
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(screen.getByLabelText("Why?"), "Insults.");
    await press("Do it");
    await userEvent.selectOptions(screen.getByLabelText("What will you do?"), "mute-chat");
    const length = screen.getByLabelText("For how long?");
    expect(within(length).queryByRole("option", { name: "For good" })).toBeNull();
    await userEvent.type(screen.getByLabelText("Why?"), "Insults.");
    await press("Do it");
    await userEvent.selectOptions(screen.getByLabelText("What will you do?"), "mute-voice");
    await userEvent.selectOptions(screen.getByLabelText("For how long?"), "1");
    await userEvent.type(screen.getByLabelText("Why?"), "Shouting.");
    await press("Do it");
    await waitFor(() => expect(sent).toHaveLength(3));
    expect(sent.map(({ body }) => body)).toEqual([
      { kind: "remove-message", reason: "Insults.", rule: "abuse", message: "m2" },
      { kind: "mute-chat", reason: "Insults.", rule: "abuse", days: 7 },
      { kind: "mute-voice", reason: "Shouting.", rule: "abuse", days: 1 },
    ]);
  });

  it("says when someone else has it, and closes with words for the reporters", async () => {
    const closed = claimed({
      row: row({ status: "closed", mine: true }),
      measures: [],
      decision: { acted: false, reason: "Thank you.", at: now },
    });
    const sent = server({
      "GET /api/moderation/cases/c1": [200, claimed()],
      "POST /api/moderation/cases/c1/actions": [409, { reason: "not-yours" }],
      "POST /api/moderation/cases/c1/close": [200, closed],
    });
    await renderAt("/moderation/c1");
    const why = await screen.findByLabelText("Why?");
    await userEvent.type(why, "Seen this before.");
    await press("Do it");
    expect(await screen.findByRole("alert")).toHaveTextContent("Someone else has this case");
    // What they wrote is still there.
    expect(why).toHaveValue("Seen this before.");

    await userEvent.type(screen.getByLabelText(/should the people who reported it/), "Thank you.");
    await press("Close the case");
    expect(await screen.findByText(/Nothing was done about it/)).toBeVisible();
    expect(screen.getByText("It's closed.")).toBeVisible();
    expect(sent.at(-1)).toEqual({
      path: "/api/moderation/cases/c1/close",
      body: { reason: "Thank you." },
    });
    expect(screen.queryByRole("button", { name: "Close the case" })).toBeNull();
  });

  it("says what a protective hold stops, only while it lasts", async () => {
    const past = {
      id: "a9",
      kind: "protective-hold" as const,
      place: null,
      reason: "We have to look into a report.",
      given: now - 60,
      ends: null,
      lifted: null,
      here: true,
      active: true,
    };
    const over = { ...past, active: false, lifted: now };
    server({ "GET /api/moderation/cases/c1": [200, claimed({ history: [past] })] });
    const { container, unmount } = await renderAt("/moderation/c1");
    expect(await screen.findByText(/Until this case is closed, they can't send/)).toBeVisible();
    expect(screen.getByText("End this early: Protective hold")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    unmount();
    server({ "GET /api/moderation/cases/c1": [200, claimed({ history: [over] })] });
    await renderAt("/moderation/c1");
    expect(await screen.findByText("Protective hold")).toBeVisible();
    expect(screen.queryByText(/Until this case is closed/)).toBeNull();
  });

  it("lets an operator download the evidence and record whom it was reported to", async () => {
    const operators = claimed({ referrals: [] });
    const after = claimed({
      hold: true,
      referrals: [{ to: "nca", reference: "NCA-1", at: now }],
    });
    const sent = server({
      "GET /api/moderation/cases/c1": [200, operators],
      "POST /api/moderation/cases/c1/evidence": [200, { format: 1, case: "c1" }],
      "POST /api/moderation/cases/c1/referrals": [200, after],
    });
    const files: Blob[] = [];
    const names: string[] = [];
    vi.stubGlobal(
      "URL",
      Object.assign(URL, {
        createObjectURL: (file: Blob) => (files.push(file), "blob:x"),
        revokeObjectURL: () => undefined,
      }),
    );
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      names.push(this.download);
    });
    const { container } = await renderAt("/moderation/c1");
    await userEvent.click(
      await screen.findByText("Report it to the police or someone else outside"),
    );
    expect(await axeViolations(container)).toEqual([]);

    await press("Download the evidence");
    expect(await screen.findByText("Say why.")).toBeVisible();
    expect(files).toHaveLength(0);
    await userEvent.type(screen.getByLabelText("Why do you need the evidence?"), "For the NCA.");
    await press("Download the evidence");
    expect(await screen.findByText("The evidence is downloading.")).toBeVisible();
    expect(names).toEqual(["case-c1.json"]);
    expect(files).toHaveLength(1);

    await userEvent.selectOptions(screen.getByLabelText("Whom did you report it to?"), "nca");
    await userEvent.type(screen.getByLabelText(/Their reference number/), " NCA-1 ");
    await press("Record it");
    expect(await screen.findByText("Reference: NCA-1")).toBeVisible();
    expect(screen.getByText(/^This case is on hold/)).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
    expect(sent).toEqual([
      { path: "/api/moderation/cases/c1/evidence", body: { reason: "For the NCA." } },
      { path: "/api/moderation/cases/c1/referrals", body: { to: "nca", reference: "NCA-1" } },
    ]);
    click.mockRestore();
  });

  it("offers that to nobody the server doesn't call an operator", async () => {
    server({ "GET /api/moderation/cases/c1": [200, claimed()] });
    await renderAt("/moderation/c1");
    expect(await screen.findByRole("heading", { name: "What to do" })).toBeVisible();
    expect(screen.queryByText("Report it to the police or someone else outside")).toBeNull();
  });

  it("ends an action early, and opens the whole game with a reason", async () => {
    const past = {
      id: "a9",
      kind: "remove-from-game" as const,
      place: null,
      reason: "Shouting.",
      given: now - 60,
      ends: null,
      lifted: null,
      here: true,
      active: true,
    };
    const sent = server({
      "GET /api/moderation/cases/c1": [200, claimed({ history: [past] })],
      "POST /api/moderation/actions/a9/lift": [204, null],
      "POST /api/moderation/cases/c1/record": [200, { screen: evidence.screen }],
    });
    const { container } = await renderAt("/moderation/c1");
    await userEvent.click(await screen.findByText("End this early: Remove from the room"));
    await userEvent.type(screen.getByLabelText("Why end it?"), "Wrong person.");
    await press("End it now");
    await waitFor(() =>
      expect(sent).toEqual([
        { path: "/api/moderation/actions/a9/lift", body: { reason: "Wrong person." } },
      ]),
    );
    await userEvent.click(screen.getByText("Open the whole game"));
    await userEvent.type(screen.getByLabelText("Why do you need to see it?"), "To check.");
    await press("Open the game");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Open the game" })).toBeNull());
    expect(await axeViolations(container)).toEqual([]);
  });

  it("shows the names someone has had, with a reason", async () => {
    const names = [
      { name: "Cai", place: null, until: null },
      { name: "Cy", place: "Night Owls", until: now - 60 },
    ];
    const sent = server({
      "GET /api/moderation/cases/c1": [200, claimed()],
      "POST /api/moderation/cases/c1/names": [200, { names }],
    });
    const { container } = await renderAt("/moderation/c1");
    await userEvent.click(await screen.findByText("See the names they've had"));
    await userEvent.type(screen.getByLabelText("Why do you need to see them?"), "Same person?");
    await press("Show the names");
    const first = (await screen.findByText("Cai", { selector: "strong" })).closest("li");
    expect(first).toHaveTextContent("Cai · now");
    expect(screen.getByText("Cy").closest("li")).toHaveTextContent(/^Cy · Night Owls · until /);
    expect(first?.closest("div")).toHaveFocus();
    expect(sent).toEqual([
      { path: "/api/moderation/cases/c1/names", body: { reason: "Same person?" } },
    ]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("doesn't offer the names of someone with no account, or in a space's own case", async () => {
    const place = { id: "s1", name: "Night Owls", group: false };
    for (const more of [{ measures: ["note" as const] }, { acting_for: place }]) {
      server({ "GET /api/moderation/cases/c1": [200, claimed(more)] });
      const { unmount } = await renderAt("/moderation/c1");
      expect(await screen.findByText(/^Open the whole game|^Note/)).toBeInTheDocument();
      expect(screen.queryByText("See the names they've had")).toBeNull();
      unmount();
    }
  });
});

describe("a space's reports", () => {
  const owls = { id: "s1", name: "Night Owls", group: false };
  const quiet = { id: "g1", name: "Quiet table", group: true };
  const theirs = (more: Partial<CaseView> = {}) =>
    claimed({
      row: row({ status: "claimed", mine: true, place: owls }),
      acting_for: owls,
      measures: ["note", "warning"],
      ...more,
    });

  it("lists its cases and its groups', and says whose a group's is", async () => {
    const cases = [row({ place: owls }), row({ id: "c2", category: "spam", place: quiet })];
    server({ "GET /api/spaces/s1/moderation": [200, { place: owls, cases, appeals: [] }] });
    const { container } = await renderAt("/spaces/s1/reports");
    const list = await screen.findByRole("region", { name: "2 cases" });
    const [first, second] = within(list).getAllByRole("listitem");
    expect(first).not.toHaveTextContent("In Night Owls");
    expect(second).toHaveTextContent("In Quiet table");
    expect(screen.getByRole("link", { name: "Go to Night Owls" })).toHaveAttribute(
      "href",
      "/spaces/s1",
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("tells anyone else only that there's nothing for them", async () => {
    server({ "GET /api/groups/g1/moderation": [404, { reason: "not-found" }] });
    await renderAt("/groups/g1/reports");
    expect(await screen.findByRole("alert")).toHaveTextContent("nothing here for you");
  });

  it("passes a case up with a note, and goes back to the rest", async () => {
    const sent = server({
      "GET /api/moderation/cases/c1": [200, theirs()],
      "POST /api/moderation/cases/c1/up": [204, null],
      "GET /api/spaces/s1/moderation": [200, { place: owls, cases: [], appeals: [] }],
    });
    const { container } = await renderAt("/moderation/c1");
    expect(await screen.findByRole("link", { name: "All cases in Night Owls" })).toBeVisible();
    // Holding a case is for the instance's operators.
    expect(screen.queryByText("Keeping this case")).toBeNull();
    await userEvent.click(screen.getByText("Pass the case up"));
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(screen.getByLabelText("What should they know?"), "It's bigger than us.");
    await press("Pass it up");
    expect(await screen.findByRole("heading", { name: "Reports and appeals" })).toBeVisible();
    expect(await screen.findByText("No reports are waiting.")).toBeVisible();
    expect(sent).toEqual([
      { path: "/api/moderation/cases/c1/up", body: { reason: "It's bigger than us." } },
    ]);
  });

  it("warns the instance's team that claiming one takes it from the space", async () => {
    server({
      "GET /api/moderation": [
        200,
        {
          role: "operator",
          cases: [],
          elsewhere: [row({ place: owls })],
          held: [],
          appeals: [],
          ages: [],
        },
      ],
      "GET /api/moderation/cases/c1": [200, view({ row: row({ place: owls }) })],
    });
    await renderAt("/moderation");
    const elsewhere = await screen.findByRole("region", { name: "1 case in spaces and groups" });
    expect(elsewhere).toHaveTextContent("In Night Owls");
    await userEvent.click(within(elsewhere).getByRole("link"));
    expect(await screen.findByText(/The moderators of Night Owls have this case/)).toBeVisible();
    expect(screen.queryByText("Pass the case up")).toBeNull();
  });

  it("says where a warning counts", async () => {
    const warned = { kind: "warning", ends: null } as const;
    const inOwls = { name: "Night Owls", group: false };
    server({ "GET /api/actions/a1": [200, statement({ ...warned, place: inOwls })] });
    const { unmount } = await renderAt("/decision/a1");
    expect(await screen.findByText("Where it counts: Night Owls")).toBeVisible();
    unmount();
    const gone = { name: null, group: false };
    server({ "GET /api/actions/a1": [200, statement({ ...warned, place: gone })] });
    await renderAt("/decision/a1");
    expect(await screen.findByText(/which has been deleted since/)).toBeVisible();
  });
});

describe("a ban from a space", () => {
  const owls = { id: "s1", name: "Night Owls", group: false };
  const inOwls = { name: "Night Owls", group: false };
  const refused = {
    made: now - 60,
    in_place: true,
    decision: { overturned: false, reason: "It stands.", at: now, same_person: false },
  };

  it("is offered in its cases as a ban from it, not of the account", async () => {
    const row1 = row({ status: "claimed", mine: true, place: owls });
    const theirs = claimed({ row: row1, acting_for: owls, measures: ["note", "ban"] });
    const sent = server({
      "GET /api/moderation/cases/c1": [200, theirs],
      "POST /api/moderation/cases/c1/actions": [200, theirs],
    });
    await renderAt("/moderation/c1");
    const kind = await screen.findByLabelText("What will you do?");
    await userEvent.selectOptions(kind, "Ban them from Night Owls");
    expect(screen.getByText(/They're out at once/)).toBeVisible();
    await userEvent.type(screen.getByLabelText("Why?"), "Enough.");
    await press("Do it");
    await waitFor(() =>
      expect(sent[0]?.body).toEqual({ kind: "ban", reason: "Enough.", rule: "abuse", days: 7 }),
    );
  });

  it("can be appealed once more, and says who decides", async () => {
    const first = statement({ place: inOwls, appeals: [refused] });
    const again = { made: now, in_place: false, decision: null };
    const then = statement({ place: inOwls, can_appeal: false, appeals: [refused, again] });
    server({
      "GET /api/actions/a1": [200, first],
      "POST /api/actions/a1/appeal": [201, then],
    });
    const { container } = await renderAt("/decision/a1");
    expect(await screen.findByText("You were banned")).toBeVisible();
    expect(screen.getByText("It stands.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Appeal once more" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(screen.getByLabelText("Why was it wrong?"), "It wasn't me.");
    await press("Send the appeal");
    expect(await screen.findByText(/The people who run this site will decide/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Send the appeal" })).toBeNull();
  });

  it("shows its moderators the appeals they hear", async () => {
    const waiting = { made: now, in_place: true, decision: null };
    const mine = {
      statement: statement({ place: inOwls, can_appeal: false, appeals: [waiting] }),
      words: "It wasn't me.",
      contact: null,
      due: now + 60,
      someone_else: false,
    };
    const sent = server({
      "GET /api/spaces/s1/moderation": [200, { place: owls, cases: [], appeals: [mine] }],
      "POST /api/moderation/appeals/a1": [204, null],
    });
    const { container } = await renderAt("/spaces/s1/reports");
    expect(await screen.findByRole("region", { name: "1 appeal" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("radio", { name: "It stands" }));
    await userEvent.type(screen.getByLabelText("Why?"), "We checked.");
    await press("Decide the appeal");
    await waitFor(() => expect(sent).toHaveLength(1));
  });
});

describe("the people an account has blocked", () => {
  const online = instance.rooms.online;
  beforeEach(() => {
    instance.rooms.online = "invite_only";
  });
  afterEach(() => {
    instance.rooms.online = online;
  });
  const blocks = [
    { id: "b1", name: "Cai", made: now - 60 },
    { id: "b2", name: "Dee", made: now - 3600 },
  ];
  const routes: Record<string, [number, unknown]> = {
    "GET /api/account": [200, account()],
    "GET /api/account/sessions": [200, []],
    "GET /api/account/blocks": [200, blocks],
    "DELETE /api/account/blocks/b1": [204, null],
  };

  it("lists them by the names they had, and undoes one", async () => {
    server(routes);
    const { container } = await renderAt("/account");
    const title = await screen.findByRole("heading", { name: "People you've blocked" });
    expect(await axeViolations(container)).toEqual([]);
    await press("Unblock Cai");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Unblock Cai" })).toBeNull());
    expect(title).toHaveFocus();
    expect(screen.getByRole("button", { name: "Unblock Dee" })).toBeVisible();
  });

  it("keeps one on the list if it couldn't be undone", async () => {
    server({ ...routes, "DELETE /api/account/blocks/b2": [503, { reason: "unavailable" }] });
    await renderAt("/account");
    await userEvent.click(await screen.findByRole("button", { name: "Unblock Dee" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("That didn't work");
    expect(screen.getByRole("button", { name: "Unblock Dee" })).toBeVisible();
  });
});
