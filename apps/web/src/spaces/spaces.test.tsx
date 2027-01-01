import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ProfileView } from "../account/generated/protocol";
import { instance } from "../instance";
import { renderAt } from "../test/render";
import type {
  DiscordRolesView,
  ChooseRecaps,
  MessageRefused,
  GroupInSpace,
  KeepsFor,
  GroupView,
  MemberView,
  NamingRole,
  OnDiscord,
  RoomInPlace,
  SpaceRefused,
  SpaceView,
} from "./generated/protocol";

const view: SpaceView = {
  late_hours: 24,
  recaps: "players",
  keeps: { chat: null, games: null },
  id: "s1",
  name: "Night Owls",
  audience: "mixed",
  me: "m-ana",
  manages_members: true,
  changes_settings: true,
  deletes: true,
  gives: ["owner", "admin", "moderator", "trusted-narrator", "narrator"],
  gives_custom: [],
  changes_roles: true,
  roles: { named: [], custom: [] },
  invite: null,
  members: [
    {
      id: "m-ana",
      name: "Ana",
      pronouns: null,
      picture: null,
      photo: null,
      roles: ["owner"],
      custom: [],
      kept_out: false,
    },
    {
      id: "m-bo",
      name: "Bo",
      pronouns: null,
      picture: null,
      photo: null,
      roles: [],
      custom: [],
      kept_out: false,
    },
  ],
  reports: 2,
  bans: [],
  reads_log: true,
  writes_as_team: true,
  runs_games: true,
  opens_rooms: true,
  lists_games: false,
  in_feed: false,
  on_discord: null,
  discord_roles: null,
  games: [],
  packs: [],
  rooms: [],
  adds_groups: true,
  adds_packs: true,
  groups: [],
};
const asBo: SpaceView = {
  ...view,
  writes_as_team: false,
  me: "m-bo",
  manages_members: false,
  changes_settings: false,
  deletes: false,
  gives: [],
  changes_roles: false,
  reports: null,
  bans: null,
  reads_log: false,
  runs_games: false,
  opens_rooms: false,
  lists_games: false,
  in_feed: false,
  on_discord: null,
  adds_groups: false,
  adds_packs: false,
};
const tuesdays: GroupInSpace = {
  id: "g1",
  name: "Tuesdays",
  joining: "open",
  members: 4,
  joined: false,
};
/** The same group, for Bo once they're in it. */
const inside: GroupView = {
  id: "g1",
  name: "Tuesdays",
  space: "s1",
  space_name: "Night Owls",
  audience: "mixed",
  joining: "open",
  me: "m-bo",
  manages_members: false,
  changes_settings: false,
  deletes: false,
  gives: [],
  gives_custom: [],
  roles: view.roles,
  invite: null,
  members: view.members,
  reports: null,
  bans: null,
  reads_log: false,
  runs_games: false,
  opens_rooms: false,
  lists_games: false,
  in_feed: false,
  on_discord: null,
  games: [],
  packs: [],
  rooms: [],
};
/** A quiet one, for Ana, who runs the space and isn't in it. */
const quiet: GroupView = {
  ...inside,
  id: "g2",
  name: "Quiet table",
  joining: "by-link",
  me: "m-ana",
  manages_members: true,
  changes_settings: true,
  deletes: true,
  gives: view.gives,
  members: [
    {
      id: "m-bo",
      name: "Bo",
      pronouns: null,
      picture: null,
      photo: null,
      roles: ["narrator"],
      custom: [],
      kept_out: false,
    },
  ],
};

const anas: RoomInPlace = {
  id: "r1",
  game: "werewolf",
  narrator: "Ana",
  players: 6,
  playing: false,
  here: false,
};

/** A refusal, as `answers` gives one. */
class No {
  constructor(readonly reason: SpaceRefused | MessageRefused) {}
}

let sent: [string, unknown][];
/** What the account goes by. */
let profile: ProfileView;

/** Answers each path, for someone signed in, or not. */
function server(answers: (path: string, sent?: unknown) => unknown, signedIn = true) {
  sent = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    const body = init?.body ? (JSON.parse(init.body as string) as unknown) : undefined;
    if (path.endsWith("/coming")) {
      const coming = answers(path);
      return Promise.resolve(Response.json(Array.isArray(coming) ? coming : []));
    }
    if (path === "/api/account") {
      if (!signedIn) {
        return Promise.resolve(
          Response.json({ reason: "signed-out", tries_left: null }, { status: 401 }),
        );
      }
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
    // No operator has changed the words a statement starts from.
    if (path.startsWith("/api/moderation/words")) return Promise.resolve(Response.json([]));
    if (body !== undefined) sent.push([path, body]);
    const answer = answers(path, body);
    if (answer instanceof No) {
      return Promise.resolve(Response.json({ reason: answer.reason }, { status: 409 }));
    }
    if (answer === null) return Promise.resolve(new Response(null, { status: 204 }));
    return Promise.resolve(Response.json(answer));
  });
}

const { accounts } = structuredClone(instance);
beforeEach(() => {
  profile = { name: null, pronouns: null, pronouns_for: "everyone", picture: null };
  instance.accounts = { ...accounts, methods: ["passkey"] };
});
afterEach(() => {
  instance.accounts = accounts;
  sessionStorage.clear();
  vi.unstubAllGlobals();
});

describe("notes about a member", () => {
  const path = "/api/spaces/s1/members/m-bo/notes";

  it("are read, written and removed by those who moderate", async () => {
    let notes = [{ id: "n1", words: "Talked over Cai.", by: "Mo", at: 1_790_000_000 }];
    server((asked, body) => {
      if (asked === "/api/spaces/s1/notes/n1/remove") {
        notes = notes.filter(({ id }) => id !== "n1");
        return null;
      }
      if (asked !== path) return view;
      if (body === undefined) return notes;
      const { words } = body as { words: string };
      notes = [{ id: "n2", words, by: "Ana", at: 1_790_000_100 }, ...notes];
      return null;
    });
    const { container } = await renderAt("/spaces/s1");
    const people = within(await screen.findByRole("region", { name: "2 people here" }));
    // Nobody writes one about themself.
    expect(people.queryByText("Notes about Ana")).toBeNull();
    await userEvent.click(people.getByText("Notes about Bo"));
    expect(await people.findByText("Talked over Cai.")).toBeVisible();
    expect(people.getByText(/^Only the people who moderate here can read these/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(people.getByRole("button", { name: "Add it" }));
    expect(people.getByRole("alert")).toHaveTextContent("Write a note of up to 500 characters.");
    await userEvent.type(people.getByLabelText("Add a note"), "Better today.");
    await userEvent.click(people.getByRole("button", { name: "Add it" }));
    expect(await people.findByText("Better today.")).toBeVisible();
    expect(people.getByLabelText("Add a note")).toHaveValue("");

    const remove = people.getByRole("button", { name: "Remove the note: Talked over Cai." });
    await userEvent.click(remove);
    expect(await people.findByText("The note is removed.")).toBeVisible();
    expect(people.queryByText("Talked over Cai.")).toBeNull();
    expect(people.getByLabelText("Add a note")).toHaveFocus();
    expect(sent).toEqual([
      [path, { words: "Better today." }],
      ["/api/spaces/s1/notes/n1/remove", {}],
    ]);
  });

  it("aren't mentioned to anyone else", async () => {
    server(() => asBo);
    await renderAt("/spaces/s1");
    await screen.findByRole("region", { name: "2 people here" });
    expect(screen.queryByText(/^Notes about/)).toBeNull();
  });
});

describe("someone learning to run games", () => {
  const { rooms } = instance;
  beforeEach(() => {
    instance.rooms = { ...rooms, online: "public" };
  });
  afterEach(() => {
    instance.rooms = rooms;
  });

  it("opens rooms and doesn't list games", async () => {
    server(() => ({ ...asBo, opens_rooms: true, lists_games: true }));
    await renderAt("/spaces/s1");
    expect(await screen.findByRole("link", { name: "Open a room" })).toBeVisible();
    expect(screen.queryByRole("link", { name: /list a game/i })).toBeNull();
  });
});

describe("trusted Narrators", () => {
  it("are chosen by others, and never by themselves", async () => {
    server(() => view);
    await renderAt("/spaces/s1");
    const people = within(await screen.findByRole("region", { name: "2 people here" }));
    const trusts = /^Trusted Narrator: .*trusts them to/;
    await userEvent.click(people.getByText("Change Ana"));
    await userEvent.click(people.getByText("Change Bo"));
    expect(people.getAllByRole("checkbox", { name: /^Narrator:/ })).toHaveLength(2);
    await userEvent.click(people.getByRole("checkbox", { name: trusts }));
    expect(sent).toEqual([
      ["/api/spaces/s1/roles", { member: "m-bo", role: "trusted-narrator", has: true }],
    ]);
  });
});

describe("asking a member to be friends", () => {
  it("says they were asked, or that they can't be and no more", async () => {
    let answer: No | null = null;
    server((path) => {
      if (path.endsWith("/doing")) return { in_game: false, in_common: [] };
      return path === "/api/friends/ask" ? answer : view;
    });
    const { container } = await renderAt("/spaces/s1");
    const form = within(await screen.findByRole("region", { name: "Get to know someone" }));
    const whom = form.getByLabelText("Who?");
    // Not themself.
    expect(within(whom).getAllByRole("option")).toHaveLength(2);
    await userEvent.selectOptions(whom, "Bo");
    await userEvent.click(form.getByRole("button", { name: "Ask to be friends" }));
    expect(await form.findByText(/^You've asked Bo to be friends\./)).toBeVisible();
    expect(sent).toEqual([["/api/friends/ask", { member: { space: "s1", member: "m-bo" } }]]);
    expect(await axeViolations(container)).toEqual([]);
    answer = new No("cant-befriend");
    await userEvent.selectOptions(whom, "Bo");
    await userEvent.click(form.getByRole("button", { name: "Ask to be friends" }));
    expect(await form.findByRole("alert")).toHaveTextContent("You can't ask them to be friends.");
  });
});

describe("writing to a member", () => {
  it("goes to the conversation, or says why there can't be one", async () => {
    let answer: unknown = new No("cant-message");
    const nothing = { name: "Bo", waiting: false, messages: [], earlier: false };
    server((path) => {
      if (path.endsWith("/doing")) return { in_game: true, in_common: ["Cai"] };
      if (path === "/api/messages") return answer;
      return path.startsWith("/api/messages/") ? nothing : view;
    });
    await renderAt("/spaces/s1");
    const form = within(await screen.findByRole("region", { name: "Get to know someone" }));
    await userEvent.selectOptions(form.getByLabelText("Who?"), "Bo");
    expect(await form.findByText("You're both friends with Cai.")).toBeVisible();
    const write = form.getByRole("button", { name: "Send Bo a message" });
    await userEvent.click(write);
    expect(await form.findByRole("alert")).toHaveTextContent("You can't send them a message.");
    expect(sent).toEqual([["/api/messages", { member: { space: "s1", member: "m-bo" } }]]);
    answer = { id: "c1" };
    await userEvent.click(write);
    expect(await screen.findByRole("link", { name: "All your messages" })).toBeVisible();
  });
});

describe("bans", () => {
  const ban = { action: "a1", name: "Cai", reason: "Shouting.", given: 1_700_000_000, ends: null };

  it("bans a member for a time, and ends another's ban", async () => {
    let now: SpaceView = { ...view, bans: [ban] };
    server((path) => {
      if (path.endsWith("/bans")) {
        now = { ...now, members: view.members.slice(0, 1) };
        return null;
      }
      if (path.endsWith("/lift")) {
        now = { ...now, bans: [] };
        return null;
      }
      return now;
    });
    const { container } = await renderAt("/spaces/s1");
    // Nobody can ban themself.
    expect(await screen.findByText("Ban Bo")).toBeInTheDocument();
    expect(screen.queryByText("Ban Ana")).toBeNull();
    await userEvent.click(screen.getByText("Ban Bo"));
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(screen.getByLabelText("For how long?"), "30 days");
    await userEvent.type(screen.getByLabelText("Why?"), "Enough.");
    await userEvent.click(screen.getByRole("button", { name: "Ban Bo now" }));
    expect(await screen.findByText("Bo is banned.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "1 person here" })).toHaveFocus();
    expect(sent).toEqual([
      ["/api/spaces/s1/bans", { member: "m-bo", rule: "abuse", reason: "Enough.", days: 30 }],
    ]);

    const bans = within(screen.getByRole("region", { name: "Bans" }));
    expect(bans.getByText(/It's for good/)).toBeVisible();
    await userEvent.click(bans.getByText("End the ban on Cai"));
    await userEvent.type(bans.getByLabelText("Why end it?"), "They said sorry.");
    await userEvent.click(bans.getByRole("button", { name: "End it now" }));
    expect(await bans.findByText("Cai isn't banned any more.")).toBeVisible();
    expect(bans.getByText("Nobody is banned.")).toBeVisible();
  });

  it("aren't shown to members, and whoever is banned is told so", async () => {
    server(() => asBo);
    const { unmount } = await renderAt("/spaces/s1");
    expect(await screen.findByRole("heading", { level: 1, name: "Night Owls" })).toBeVisible();
    expect(screen.queryByRole("heading", { name: "Bans" })).toBeNull();
    expect(screen.queryByText("Ban Ana")).toBeNull();
    unmount();
    server(() => new No("banned-here"));
    await renderAt("/spaces/s1");
    expect(await screen.findByText(/You're banned from here/)).toBeVisible();
  });
});

describe("your spaces", () => {
  it("lists them, and makes one", async () => {
    server((path, body) => {
      if (path === "/api/spaces" && body) return { space: "s1", group: null };
      if (path === "/api/spaces") {
        return { spaces: [{ id: "s2", name: "Chess", members: 3 }], cant_make: null };
      }
      return path === "/api/spaces/s1" ? view : new No("unavailable");
    });
    const { container } = await renderAt("/spaces");
    expect(await screen.findByRole("link", { name: "Chess" })).toHaveAttribute(
      "href",
      "/spaces/s2",
    );
    expect(screen.getByText("3 people")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    const name = screen.getByLabelText("The space's name");
    await userEvent.type(name, "Night Owls");
    await userEvent.click(screen.getByRole("button", { name: "Make it" }));
    // It's the other name that's missing.
    expect(name).toBeValid();
    const called = screen.getByLabelText("What you're called here");
    expect(called).toBeInvalid();
    expect(called).toHaveAccessibleDescription(/Enter a name/);
    await userEvent.type(called, "Ana");
    await userEvent.click(screen.getByRole("button", { name: "Make it" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Night Owls" })).toBeVisible();
    expect(sent).toEqual([
      [
        "/api/spaces",
        { name: "Night Owls", called: "Ana", audience: expect.any(String) as string },
      ],
    ]);
  });

  it("says why someone can't make one, in place of the form", async () => {
    server(() => ({ spaces: [], cant_make: "under-18" }));
    await renderAt("/spaces");
    expect(await screen.findByText(/18 or over to make spaces/)).toBeVisible();
    expect(screen.getByText(/^None yet/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Make it" })).toBeNull();
  });
});

describe("a space", () => {
  /** One that changes as it's asked to. */
  function changing(from: SpaceView, refusal?: SpaceRefused) {
    let now = from;
    server((path, body) => {
      if (!body) return path === "/api/spaces/s1" ? now : { spaces: [], cant_make: null };
      if (refusal) return new No(refusal);
      if (path.endsWith("/invite")) {
        now = { ...now, invite: (body as { open: boolean }).open ? "secret" : null };
      }
      if (path.endsWith("/remove")) now = { ...now, members: now.members.slice(0, 1) };
      return null;
    });
  }

  it("lets its owner make a link, and stop it", async () => {
    changing(view);
    const { container } = await renderAt("/spaces/s1");
    expect(await screen.findByText(/nobody new can join/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Make a link" }));
    expect(await screen.findByLabelText("Invite link")).toHaveValue(
      `${window.location.origin}/join/secret`,
    );
    await userEvent.click(screen.getByRole("button", { name: "Stop the link" }));
    expect(await screen.findByText("The link has stopped working.")).toBeVisible();
    expect(screen.queryByLabelText("Invite link")).toBeNull();
  });

  it("gives someone a role, and takes them out", async () => {
    changing(view);
    await renderAt("/spaces/s1");
    await userEvent.click(await screen.findByText("Change Bo"));
    const bos = screen.getByRole("group", { name: "What Bo can do" });
    await userEvent.click(within(bos).getByRole("checkbox", { name: /^Admin: runs/ }));
    expect(await screen.findByText("Bo now has the role Admin.")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Take Bo out" }));
    expect(await screen.findByText("Bo is out.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "1 person here" })).toHaveFocus();
    expect(sent).toEqual([
      ["/api/spaces/s1/roles", { member: "m-bo", role: "admin", has: true }],
      ["/api/spaces/s1/remove", { member: "m-bo" }],
    ]);
  });

  it("says who a space for teenagers isn't open to yet", async () => {
    const bo = view.members[1]!;
    server(() => ({ ...view, audience: "teens-only", members: [{ ...bo, kept_out: true }] }));
    const { container } = await renderAt("/spaces/s1");
    expect(await screen.findByText(/^An adult who can't come in/)).toBeVisible();
    expect(screen.getByText("Bo").parentElement).toHaveTextContent("Bo An adult who");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("tells an adult what they're waiting for, and lets them leave", async () => {
    const asked: string[] = [];
    server((path) => {
      asked.push(path);
      if (path === "/api/spaces/s1") return new No("needs-role");
      if (path === "/api/spaces") return { spaces: [], cant_make: null };
      return path.endsWith("/leave") ? null : new No("unavailable");
    });
    await renderAt("/spaces/s1");
    expect(await screen.findByRole("alert")).toHaveTextContent("once an owner gives you a role");
    await userEvent.click(screen.getByRole("button", { name: "Leave it" }));
    await screen.findByRole("heading", { level: 1, name: "Your spaces" });
    expect(asked).toContain("/api/spaces/s1/leave");
  });

  it("shows members' pictures, and the pronouns they share", async () => {
    const [ana, ...others] = asBo.members;
    const members = [{ ...ana, pronouns: "she/her", picture: "owl" }, ...others];
    server(() => ({ ...asBo, members }));
    const { container } = await renderAt("/spaces/s1");
    const list = await screen.findByRole("region", { name: "2 people here" });
    const [first, second] = within(list).getAllByRole("listitem");
    expect(first).toHaveTextContent("Ana (she/her) Owner");
    expect(first?.querySelector("svg")).toHaveAttribute("data-picture", "owl");
    expect(second).not.toHaveTextContent("(");
    expect(second?.querySelector("svg")).toHaveAttribute("data-picture", "made");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("lets a member report the whole space", async () => {
    server((path) => (path.endsWith("/report") ? { report: "r1" } : asBo));
    const { container } = await renderAt("/spaces/s1");
    await userEvent.click(await screen.findByText("Report Night Owls"));
    expect(screen.getByText(/It goes to the people who run this site/)).toBeVisible();
    await userEvent.selectOptions(screen.getByLabelText("What's wrong?"), "identity-harassment");
    await userEvent.click(screen.getByRole("button", { name: "Send the report" }));
    await waitFor(() =>
      expect(sent).toEqual([
        ["/api/spaces/s1/report", { category: "identity-harassment", words: "" }],
      ]),
    );
    expect(await axeViolations(container)).toEqual([]);
  });

  it("shows members' photos, and lets others report them", async () => {
    const members = asBo.members.map((member) => ({ ...member, photo: `p-${member.name}` }));
    server((path) => (path.startsWith("/api/photos/") ? { report: "r1" } : { ...asBo, members }));
    const { container } = await renderAt("/spaces/s1");
    const list = within(await screen.findByRole("region", { name: "2 people here" }));
    const [first] = list.getAllByRole("listitem");
    expect(first?.querySelector("img")).toHaveAttribute("src", "/api/photos/p-Ana");
    // Nobody reports their own.
    expect(screen.queryByText("Report Bo's photo")).toBeNull();
    await userEvent.click(screen.getByText("Report Ana's photo"));
    await userEvent.selectOptions(list.getByLabelText("What's wrong?"), "abuse");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(list.getByRole("button", { name: "Send the report" }));
    await waitFor(() =>
      expect(sent).toEqual([["/api/photos/p-Ana/report", { category: "abuse", words: "" }]]),
    );
  });

  const greeter = { id: "c1", name: "Greeter", can: ["manage-members" as const] };
  const regular = { id: "c2", name: "Regular", can: [] };

  it("makes, changes and deletes a role of its own, and gives it to someone", async () => {
    let now: SpaceView = view;
    const roles = (custom: SpaceView["roles"]["custom"], theirs: string[] = []) => {
      const [ana, bo] = view.members as [MemberView, MemberView];
      const members = [ana, { ...bo, custom: theirs }];
      const gives_custom = custom.map(({ id }) => id);
      now = { ...view, members, gives_custom, roles: { named: [], custom } };
      return null;
    };
    server((path) => {
      if (path.endsWith("/custom-roles")) return roles([greeter]);
      if (path.endsWith("/give-custom")) return roles([greeter], ["c1"]);
      if (path.endsWith("/c1")) return roles([{ ...greeter, can: ["run-games"] }], ["c1"]);
      if (path.endsWith("/delete")) return roles([]);
      return now;
    });
    const { container } = await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "Roles" }));
    await userEvent.click(part.getByText("Make a role"));
    const [form] = part.getAllByLabelText("What the role is called");
    await userEvent.type(form!, "Greeter");
    expect(part.getByText(/only a label for now/)).toBeVisible();
    await userEvent.click(part.getByLabelText(/^Invite people/));
    expect(part.getByText(/has to be 18 or over/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(part.getByRole("button", { name: "Make the role" }));
    expect(await part.findByText("The role Greeter is made.")).toBeVisible();

    await userEvent.click(screen.getByText("Change Bo"));
    const box = screen.getAllByRole("checkbox", { name: /^Greeter: Invite people/ });
    await userEvent.click(box.at(-1)!);
    expect(await screen.findByText("Bo now has the role Greeter.")).toBeVisible();
    const people = within(screen.getByRole("region", { name: "2 people here" }));
    expect(people.getAllByRole("listitem")[1]).toHaveTextContent("Bo Greeter");

    await userEvent.click(part.getByText("Change Greeter"));
    const own = within(part.getByRole("listitem"));
    await userEvent.click(own.getByLabelText(/^Invite people/));
    await userEvent.click(own.getByLabelText("Run games"));
    await userEvent.click(own.getByRole("button", { name: "Save the role" }));
    expect(await part.findByText("Greeter is saved.")).toBeVisible();
    expect(part.getByText(/from 1 person here/)).toBeInTheDocument();
    await userEvent.click(part.getByRole("button", { name: "Delete Greeter" }));
    await userEvent.click(part.getByRole("button", { name: "Yes, delete Greeter for good" }));
    expect(await part.findByText("The role Greeter is gone.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Roles" })).toHaveFocus();
    expect(sent).toEqual([
      ["/api/spaces/s1/custom-roles", { name: "Greeter", can: ["manage-members"] }],
      ["/api/spaces/s1/give-custom", { member: "m-bo", role: "c1", has: true }],
      ["/api/spaces/s1/custom-roles/c1", { name: "Greeter", can: ["run-games"] }],
      ["/api/spaces/s1/custom-roles/c1/delete", {}],
    ]);
  });

  it("has its own names for the usual roles, and says why one can't be used", async () => {
    let now: SpaceView = view;
    server((path, asked) => {
      if (!path.endsWith("/role-names")) return now;
      const { role, name } = asked as NamingRole;
      if (name === "Host") return new No("role-name-taken");
      now = { ...view, roles: { named: name === null ? [] : [{ role, name }], custom: [] } };
      return null;
    });
    await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "Roles" }));
    await userEvent.click(part.getByText("Call the usual roles something else"));
    const field = part.getByLabelText("What to call “Owner”");
    const call = async (name: string) => {
      await userEvent.clear(field);
      if (name) await userEvent.type(field, name);
      await userEvent.click(part.getByRole("button", { name: "Save the name for “Owner”" }));
    };
    await call("Host");
    expect(await part.findByRole("alert")).toHaveTextContent(/Another role here has that name/);
    expect(field).toBeInvalid();
    await call("Keeper");
    expect(await part.findByText("Keeper is saved.")).toBeVisible();
    const people = within(screen.getByRole("region", { name: "2 people here" }));
    expect(people.getAllByRole("listitem")[0]).toHaveTextContent("Ana Keeper");
    expect(people.getAllByText(/^Keeper: everything/)[0]).toBeInTheDocument();
    await call("");
    expect(await part.findByText("Owner is saved.")).toBeVisible();
    expect(sent.at(-1)).toEqual(["/api/spaces/s1/role-names", { role: "owner", name: null }]);
  });

  it("offers only what someone's own role lets them do about others' roles", async () => {
    const [ana, bo] = asBo.members as [MemberView, MemberView];
    // Bo lets people in and deals with reports. Cai deals with reports too, and Dee has only a label.
    const keeper = { id: "c3", name: "Keeper", can: ["moderate" as const] };
    const members = [
      ana,
      { ...bo, custom: ["c1"] },
      { ...bo, id: "m-cai", name: "Cai", custom: ["c3"] },
      { ...bo, id: "m-dee", name: "Dee", custom: ["c2"] },
      { ...bo, id: "m-eli", name: "Eli" },
    ];
    const roles = { named: [], custom: [greeter, regular, keeper] };
    server(() => ({ ...asBo, members, roles, manages_members: true, bans: [] }));
    await renderAt("/spaces/s1");
    const list = within(await screen.findByRole("region", { name: "5 people here" }));
    expect(list.getByText("Dee").closest("li")).toHaveTextContent("Dee Regular");
    expect(list.queryByText("Ban Cai")).toBeNull();
    expect(list.getByText("Ban Dee")).toBeInTheDocument();
    expect(list.queryByText("Change Dee")).toBeNull();
    expect(list.getByText("Change Eli")).toBeInTheDocument();
    // They can give up their own.
    await userEvent.click(list.getByText("Change Bo"));
    expect(list.getByRole("checkbox", { name: /^Greeter/ })).toBeChecked();
    expect(screen.queryByRole("region", { name: "Roles" })).toBeNull();
  });

  it("shows a member who's in it, and no way to run it", async () => {
    changing(asBo);
    const { container } = await renderAt("/spaces/s1");
    const members = await screen.findByRole("region", { name: "2 people here" });
    expect(within(members).getAllByRole("listitem")[0]).toHaveTextContent("Ana Owner");
    expect(within(members).queryByText(/^Change/)).toBeNull();
    expect(screen.queryByRole("heading", { name: "Invite people" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Delete the space" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("asks twice before deleting, and says why it can't be left", async () => {
    changing(view, "last-owner");
    await renderAt("/spaces/s1");
    await userEvent.click(await screen.findByRole("button", { name: "Delete it" }));
    expect(sent).toEqual([]);
    expect(screen.getByRole("button", { name: "Never mind" })).toHaveFocus();
    await userEvent.click(screen.getByRole("button", { name: "Never mind" }));
    expect(screen.getByRole("button", { name: "Delete it" })).toHaveFocus();
    await userEvent.click(screen.getByRole("button", { name: "Leave the space" }));
    await userEvent.click(screen.getByRole("button", { name: "Yes, leave" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The space needs an owner");
  });
});

describe("games", () => {
  const online = { ...instance.rooms };
  beforeEach(() => {
    instance.rooms = { ...online, online: "invite_only" };
  });
  afterEach(() => {
    instance.rooms = online;
    localStorage.clear();
  });

  it("lists the rooms open now, for a member to join or go back to", async () => {
    const bos = { ...anas, id: "r2", narrator: "Bo", playing: true, here: true, players: 1 };
    let rooms = [anas];
    server(() => ({ ...asBo, rooms }));
    const { container } = await renderAt("/spaces/s1");
    const games = await screen.findByRole("region", { name: "Games" });
    expect(within(games).getByRole("listitem")).toHaveTextContent(
      "Werewolf, run by Ana 6 players, waiting to start",
    );
    expect(within(games).getByRole("link", { name: "Join Ana's game" })).toHaveAttribute(
      "href",
      "/online/r1",
    );
    expect(within(games).queryByRole("link", { name: "Open a room" })).toBeNull();
    rooms = [bos];
    await userEvent.click(within(games).getByRole("button", { name: "Look again" }));
    expect(await screen.findByText("These are the games open now.")).toBeVisible();
    expect(within(games).getByRole("listitem")).toHaveTextContent(
      "1 player, playing now, you're in it",
    );
    expect(within(games).getByRole("link", { name: "Go back to Bo's game" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("opens a room there under the name they have, for whoever the space is for", async () => {
    server((path, body) => {
      if (path === "/api/rooms") return new No("cant-host" as SpaceRefused);
      if (path === "/api/spaces/s1/leagues") {
        const league = { id: "l1", name: "Winter nights", season: 1, joined: false, seasons: [] };
        return { manages: false, most: 5, leagues: [league] };
      }
      return body || path !== "/api/spaces/s1" ? new No("unavailable") : view;
    });
    const { container } = await renderAt("/spaces/s1");
    await userEvent.click(await screen.findByRole("link", { name: "Open a room" }));
    await userEvent.selectOptions(await screen.findByLabelText("Month"), "4");
    await userEvent.type(screen.getByLabelText("Year"), "2001");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText(/Only people in Night Owls can join/)).toBeVisible();
    expect(screen.getByLabelText("Your name")).toHaveValue("Ana");
    expect(screen.queryByLabelText("Who is the room for?")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    const counts = await screen.findByLabelText("Do these games count in a league?");
    await userEvent.selectOptions(counts, "Winter nights");
    await userEvent.click(screen.getByLabelText("Private notes and marks on players"));
    await userEvent.click(screen.getByRole("button", { name: "Open a room" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("You can't open a room there");
    expect(sent).toEqual([
      [
        "/api/rooms",
        {
          who: { name: "Ana" },
          born: { year: 2001, month: 4 },
          game: expect.any(String) as string,
          modifiers: [],
          spread_teams: false,
          without: ["notes"],
          rules: false,
          place: { space: "s1" },
          league: "l1",
        },
      ],
    ]);
  });

  it.each([
    ["everyone", "she/her"],
    ["spaces", "she/her"],
    ["nobody", ""],
  ] as const)("offers a profile's pronouns there if they're for %s", async (whom, offered) => {
    profile = { name: "Anastasia", pronouns: "she/her", pronouns_for: whom, picture: null };
    server((path) => (path === "/api/spaces/s1" ? view : new No("unavailable")));
    await renderAt("/spaces/s1");
    await userEvent.click(await screen.findByRole("link", { name: "Open a room" }));
    await userEvent.selectOptions(await screen.findByLabelText("Month"), "4");
    await userEvent.type(screen.getByLabelText("Year"), "2001");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    // The name they have in the space comes before their profile's.
    expect(await screen.findByLabelText("Your name")).toHaveValue("Ana");
    expect(screen.getByLabelText(/^Your pronouns/)).toHaveValue(offered);
  });

  it("says who's shown the listed games of one for teenagers only", async () => {
    instance.rooms = { ...online, online: "public" };
    server(() => ({ ...view, audience: "teens-only" }));
    const { container } = await renderAt("/spaces/s1");
    const part = await screen.findByRole("region", { name: "Games for everyone" });
    expect(within(part).getByText(/No other adult is shown them\.$/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("chooses whether its listed games are in the public feed, if there is one", async () => {
    instance.rooms = { ...online, online: "public", feed: true };
    let now: SpaceView = { ...view, lists_games: true };
    server((path, body) => {
      if (path.endsWith("/in-feed")) now = { ...now, in_feed: (body as { on: boolean }).on };
      return body ? null : now;
    });
    const { container } = await renderAt("/spaces/s1");
    const part = await screen.findByRole("region", { name: "Games for everyone" });
    expect(
      within(part).getByText(/names nobody\. Games in person are never in it\.$/),
    ).toBeVisible();
    await userEvent.click(
      within(part).getByRole("button", { name: "Add them to the public feed" }),
    );
    expect(await screen.findByText(/are in the public feed now\.$/)).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(
      within(part).getByRole("button", { name: "Take them out of the public feed" }),
    );
    expect(await screen.findByText(/^They're out of the feed within a minute/)).toBeVisible();
    expect(sent).toEqual([
      ["/api/spaces/s1/in-feed", { on: true }],
      ["/api/spaces/s1/in-feed", { on: false }],
    ]);
  });

  it("chooses a Discord channel for its listed games, and stops", async () => {
    instance.rooms = { ...online, online: "public" };
    let now: SpaceView = { ...view, lists_games: true, on_discord: false };
    let on: OnDiscord = { on: null, invite: "https://discord.com/oauth2/authorize?client_id=1" };
    server((path, body) => {
      if (path.endsWith("/discord/servers")) return [{ id: "5", name: "Owls" }];
      if (path.endsWith("/discord/servers/5")) {
        return [
          { id: "6", name: "games", adults: false },
          { id: "7", name: "late", adults: true },
        ];
      }
      if (path.endsWith("/discord") && !body) return on;
      if (path.endsWith("/discord")) {
        on = { ...on, on: { server: "Owls", channel: "late", refused: true } };
        now = { ...now, on_discord: true };
      }
      if (path.endsWith("/discord/stop")) now = { ...now, on_discord: false };
      return body ? null : now;
    });
    const { container } = await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "Games on Discord" }));
    await userEvent.click(part.getByRole("button", { name: "Choose a Discord channel" }));
    await userEvent.click(await part.findByRole("button", { name: "See the channels on Owls" }));
    await userEvent.selectOptions(
      await part.findByLabelText("Which channel on Owls?"),
      "late (age-restricted)",
    );
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(part.getByRole("button", { name: "Post games there" }));
    expect(await part.findByText(/posted in the late channel on Owls\./)).toBeVisible();
    expect(part.getByRole("alert")).toHaveTextContent(/didn't let the bot post/);
    await userEvent.click(part.getByRole("button", { name: "Stop posting them" }));
    expect(await part.findByText(/are gone from Discord within a minute/)).toBeVisible();
    expect(sent).toEqual([
      ["/api/spaces/s1/discord", { server: "5", channel: "7" }],
      ["/api/spaces/s1/discord/stop", {}],
    ]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says what's missing before it can post to Discord", async () => {
    instance.rooms = { ...online, online: "public" };
    let servers: unknown = null;
    server((path) => {
      if (path.endsWith("/discord/servers")) return servers;
      if (path.endsWith("/discord")) return { on: null, invite: "https://discord.com/x" };
      return { ...view, lists_games: true, on_discord: false };
    });
    await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "Games on Discord" }));
    await userEvent.click(part.getByRole("button", { name: "Choose a Discord channel" }));
    expect(await part.findByText(/^Add Discord to your account here first/)).toBeVisible();
    servers = [];
    await userEvent.click(part.getByRole("button", { name: "Look again" }));
    expect(await part.findByText(/isn't on any Discord server you manage/)).toBeVisible();
    expect(part.getByRole("link", { name: /^Add our bot/ })).toHaveAttribute(
      "href",
      "https://discord.com/x",
    );
  });

  it("has an owner choose which roles follow Discord, and stop them", async () => {
    const learner = { id: "c1", name: "Learner", can: ["run-beside" as const] };
    let now: SpaceView = {
      ...view,
      roles: { named: [{ role: "narrator", name: "Host" }], custom: [learner] },
      discord_roles: false,
    };
    let roles: DiscordRolesView = {
      on: null,
      mine: false,
      signs_in: true,
      set_up: {
        pairs: [],
        can: ["narrator", { custom: "c1" }],
        shut_out: false,
        invite: "https://discord.com/x",
      },
    };
    server((path, body) => {
      if (path.endsWith("/discord-roles/servers")) return [{ id: "5", name: "Owls" }];
      if (path.endsWith("/discord-roles/servers/5")) return [{ id: "7", name: "Storytellers" }];
      if (path.endsWith("/discord-roles") && !body) return roles;
      if (path.endsWith("/discord-roles")) {
        const from = { id: "7", name: "Storytellers" };
        const pairs = [{ role: "narrator" as const, from }];
        const on = { server: "Owls", roles: ["narrator" as const] };
        roles = {
          ...roles,
          on,
          set_up: roles.set_up && { ...roles.set_up, pairs, shut_out: true },
        };
        now = { ...now, discord_roles: true };
      }
      if (path.endsWith("/discord-roles/stop")) {
        roles = { ...roles, on: null };
        now = { ...now, discord_roles: false };
      }
      return body ? null : now;
    });
    const { container } = await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "Roles from Discord" }));
    await userEvent.click(await part.findByRole("button", { name: "Choose a server for roles" }));
    await userEvent.click(await part.findByRole("button", { name: "See the roles on Owls" }));
    const host = await part.findByLabelText("Who gets the role Host?");
    expect(part.getByLabelText("Who gets the role Learner?")).toHaveDisplayValue(
      "Nobody from Discord",
    );
    await userEvent.click(part.getByRole("button", { name: "Have these roles follow" }));
    expect(part.getByRole("alert")).toHaveTextContent("Choose at least one role on Discord first.");
    await userEvent.selectOptions(host, "People with Storytellers on Discord");
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(part.getByRole("button", { name: "Have these roles follow" }));
    expect(await part.findByText(/server Owls get a role here .*: Host\.$/)).toBeVisible();
    expect(part.getByRole("alert")).toHaveTextContent(/Check that it's still on Owls/);
    expect(part.queryByRole("button", { name: "See the roles on Owls" })).toBeNull();
    // What's chosen now is there to change.
    await userEvent.click(part.getByRole("button", { name: "Change which roles follow" }));
    await userEvent.click(await part.findByRole("button", { name: "See the roles on Owls" }));
    expect(await part.findByLabelText("Who gets the role Host?")).toHaveValue("7");
    await userEvent.click(part.getByRole("button", { name: "Stop roles following Discord" }));
    await userEvent.click(part.getByRole("button", { name: "Yes, stop and take them back" }));
    expect(await part.findByText(/^Roles here don't follow Discord any more/)).toBeVisible();
    expect(sent).toEqual([
      ["/api/spaces/s1/discord-roles", { server: "5", pairs: [{ role: "narrator", from: "7" }] }],
      ["/api/spaces/s1/discord-roles/stop", {}],
    ]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("lets each person choose whether their own roles follow Discord", async () => {
    const on = { server: "Owls", roles: ["narrator" as const] };
    let roles: DiscordRolesView = { on, mine: false, signs_in: false, set_up: null };
    server((path, body) => {
      if (path.endsWith("/mine")) roles = { ...roles, mine: !roles.mine };
      if (path.endsWith("/discord-roles") && !body) return roles;
      return body ? null : { ...asBo, discord_roles: true };
    });
    const first = await renderAt("/spaces/s1");
    const region = { name: "Roles from Discord" };
    let part = within(await screen.findByRole("region", region));
    expect(await part.findByRole("link", { name: "Your account" })).toHaveAttribute(
      "href",
      "/account",
    );
    expect(part.queryByRole("button")).toBeNull();
    first.unmount();

    roles = { ...roles, signs_in: true };
    const { container } = await renderAt("/spaces/s1");
    part = within(await screen.findByRole("region", region));
    const start = await part.findByRole("button", { name: "Have my roles follow Discord" });
    expect(part.getByText(/work out which Discord account is yours/)).toBeVisible();
    await userEvent.click(start);
    await userEvent.click(
      await part.findByRole("button", { name: "Stop my roles following Discord" }),
    );
    expect(await part.findByText(/any that came from there are gone/)).toBeVisible();
    expect(sent).toEqual([
      ["/api/spaces/s1/discord-roles/mine", { on: true }],
      ["/api/spaces/s1/discord-roles/mine", { on: false }],
    ]);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says nothing of Discord to a member before its roles follow it", async () => {
    server(() => ({ ...asBo, discord_roles: false }));
    await renderAt("/spaces/s1");
    await screen.findByRole("heading", { name: "Night Owls" });
    expect(screen.queryByRole("region", { name: "Roles from Discord" })).toBeNull();
  });

  it("shows the games it has coming, with those it features first", async () => {
    instance.rooms = { ...online, online: "public" };
    const game = {
      id: "l1",
      title: "Night of Ash",
      language: "en",
      starts_at: Date.now() / 1000 + 7200,
      by: "Nia",
      group: null,
      free: 3,
      featured: true,
      live: false,
    };
    server((path) =>
      path.endsWith("/coming")
        ? [game, { ...game, id: "l2", title: "Embers", free: 0, featured: false }]
        : { ...view, lists_games: true },
    );
    const { container } = await renderAt("/spaces/s1");
    const link = await screen.findByRole("link", { name: "Night of Ash" });
    expect(link).toHaveAttribute("href", "/games/l1");
    expect(link.closest("li")).toHaveTextContent(/Featured.*run by Nia\. 3 chairs are free\.$/);
    const other = screen.getByRole("link", { name: "Embers" }).closest("li");
    expect(other).toHaveTextContent(/It's full\.$/);
    expect(other).not.toHaveTextContent("Featured");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("offers no public feed to one that can't be in it", async () => {
    server(() => ({ ...view, lists_games: true }));
    instance.rooms = { ...online, online: "public" };
    const first = await renderAt("/spaces/s1");
    await screen.findByRole("region", { name: "Games for everyone" });
    expect(screen.queryByRole("button", { name: /public feed/ })).toBeNull();
    first.unmount();
    instance.rooms = { ...online, online: "public", feed: true };
    server(() => ({ ...view, lists_games: true, audience: "teens-only" }));
    await renderAt("/spaces/s1");
    await screen.findByRole("region", { name: "Games for everyone" });
    expect(screen.queryByRole("button", { name: /public feed/ })).toBeNull();
  });

  it("lets every member look back on its games, or deletes what's kept only when they're sure", async () => {
    let now = view;
    server((path, body) => {
      if (path.endsWith("/recaps")) now = { ...now, recaps: (body as ChooseRecaps).who };
      return body ? null : now;
    });
    const { container } = await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "Past games" }));
    const who = part.getByLabelText("Who can see how a game went, once it's over?");
    expect(who).toHaveDisplayValue("Only those who were in it");
    expect(part.queryByRole("link", { name: "See past games" })).toBeNull();
    await userEvent.selectOptions(who, "Every member");
    expect(await part.findByRole("link", { name: "See past games" })).toHaveAttribute(
      "href",
      "/spaces/s1/games",
    );
    await userEvent.selectOptions(who, "Every member, and anyone with a link");
    expect(await part.findByRole("link", { name: "See past games" })).toBeVisible();
    await userEvent.selectOptions(who, "Nobody");
    expect(sent).toHaveLength(2);
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(part.getByRole("button", { name: "Delete them all" }));
    await userEvent.click(part.getByRole("button", { name: "Yes, delete them all" }));
    expect(await part.findByText("Changed.")).toBeVisible();
    expect(sent).toEqual([
      ["/api/spaces/s1/recaps", { who: "members" }],
      ["/api/spaces/s1/recaps", { who: "anyone" }],
      ["/api/spaces/s1/recaps", { who: "nobody" }],
    ]);
  });

  it("keeps things for less, once they're sure that what's older can go", async () => {
    let now = view;
    server((path, body) => {
      if (path.endsWith("/keeping")) now = { ...now, keeps: body as KeepsFor };
      return body ? null : now;
    });
    const { container } = await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "How long things are kept" }));
    const chat = part.getByLabelText("What people write");
    expect(chat).toHaveDisplayValue("As long as this site does, 30 days");
    // Nothing longer than the site's own.
    expect(within(chat).queryByRole("option", { name: "60 days" })).toBeNull();
    await userEvent.selectOptions(chat, "7 days");
    expect(sent).toEqual([]);
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(part.getByRole("button", { name: "Keep it for less" }));
    await userEvent.click(part.getByRole("button", { name: "Yes, delete what's older" }));
    expect(await part.findByText("Changed.")).toBeVisible();
    // Longer again deletes nothing.
    await userEvent.selectOptions(chat, "14 days");
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent).toEqual([
      ["/api/spaces/s1/keeping", { chat: 7, games: null }],
      ["/api/spaces/s1/keeping", { chat: 14, games: null }],
    ]);
  });

  it("tells every member how long things are kept", async () => {
    server(() => ({ ...view, changes_settings: false, keeps: { chat: 7, games: 1 } }));
    await renderAt("/spaces/s1");
    const part = within(await screen.findByRole("region", { name: "How long things are kept" }));
    expect(part.getByText("What people write is deleted after 7 days.")).toBeVisible();
    expect(part.getByText(/^How a game went is deleted after 1 day\./)).toBeVisible();
    expect(part.queryByRole("combobox")).toBeNull();
  });

  it("can be listed for everyone once whoever changes the settings says so", async () => {
    instance.rooms = { ...online, online: "public" };
    let now = view;
    server((path, body) => {
      if (path.endsWith("/lists-games"))
        now = { ...now, lists_games: (body as { on: boolean }).on };
      if (path.endsWith("/late-hours"))
        now = { ...now, late_hours: (body as { hours: number }).hours };
      return body ? null : now;
    });
    const { container } = await renderAt("/spaces/s1");
    const part = await screen.findByRole("region", { name: "Games for everyone" });
    expect(screen.queryByRole("link", { name: "List a game for everyone" })).toBeNull();
    await userEvent.click(within(part).getByRole("button", { name: "Let games be listed" }));
    expect(await screen.findByText("Games here can be listed now.")).toBeVisible();
    expect(screen.getByRole("link", { name: "List a game for everyone" })).toHaveAttribute(
      "href",
      "/spaces/s1/list-game",
    );
    expect(await axeViolations(container)).toEqual([]);

    const late = within(part).getByLabelText("When is it late to give up a chair?");
    expect(late).toHaveDisplayValue("Less than 24 hours before the game");
    await userEvent.selectOptions(late, "Less than 6 hours before the game");
    expect(await screen.findByText(/^Saved\. Games already listed/)).toBeVisible();
    expect(late).toHaveDisplayValue("Less than 6 hours before the game");
    expect(sent.pop()).toEqual(["/api/spaces/s1/late-hours", { hours: 6 }]);

    // Stopping takes down what's listed, so it asks twice.
    await userEvent.click(within(part).getByRole("button", { name: "Stop listing games" }));
    expect(sent).toHaveLength(1);
    await userEvent.click(
      within(part).getByRole("button", { name: "Yes, stop and take them down" }),
    );
    expect(await screen.findByText(/^Games here can't be listed any more/)).toBeVisible();
    expect(screen.queryByRole("link", { name: "List a game for everyone" })).toBeNull();
    expect(sent).toEqual([
      ["/api/spaces/s1/lists-games", { on: true }],
      ["/api/spaces/s1/lists-games", { on: false }],
    ]);
  });

  it("are listed by whoever runs games, where that's on", async () => {
    instance.rooms = { ...online, online: "public" };
    const list = { name: "List a game for everyone" };
    let now: GroupView = { ...inside, lists_games: true };
    server(() => now);
    const shown = await renderAt("/groups/g1");
    await screen.findByRole("region", { name: "Games" });
    expect(screen.queryByRole("link", list)).toBeNull();
    shown.unmount();

    now = { ...now, runs_games: true, opens_rooms: true };
    await renderAt("/groups/g1");
    expect(await screen.findByRole("link", list)).toHaveAttribute("href", "/groups/g1/list-game");
  });

  it("aren't listed for everyone where rooms are by invite only", async () => {
    server(() => ({ ...view, lists_games: true }));
    await renderAt("/spaces/s1");
    await screen.findByRole("region", { name: "Games" });
    expect(screen.queryByRole("region", { name: "Games for everyone" })).toBeNull();
    expect(screen.queryByRole("link", { name: "List a game for everyone" })).toBeNull();
  });

  it("doesn't start opening one for someone who can't", async () => {
    server(() => inside);
    await renderAt("/online?group=g1");
    expect(await screen.findByRole("alert")).toHaveTextContent("You can't do that here");
    expect(screen.queryByLabelText("Month")).toBeNull();
  });
});

describe("groups", () => {
  it("lists those they can join, and goes to one they do", async () => {
    server((path, body) => {
      if (path === "/api/spaces/s1") return { ...asBo, groups: [tuesdays] };
      return body ? null : inside;
    });
    const { container } = await renderAt("/spaces/s1");
    const groups = await screen.findByRole("region", { name: "Groups" });
    expect(within(groups).getByRole("listitem")).toHaveTextContent("Tuesdays 4 people");
    // They can't look into it until they're in it.
    expect(within(groups).queryByRole("link")).toBeNull();
    expect(within(groups).queryByText("Make one")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(within(groups).getByRole("button", { name: "Join Tuesdays" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Tuesdays" })).toBeVisible();
    expect(sent).toEqual([["/api/groups/g1/join", {}]]);
    expect(screen.queryByRole("heading", { name: "How people join" })).toBeNull();
    expect(screen.getByRole("button", { name: "Leave the group" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says nothing of them to a member when there are none to see", async () => {
    server(() => asBo);
    await renderAt("/spaces/s1");
    expect(await screen.findByRole("heading", { name: "2 people here" })).toBeVisible();
    expect(screen.queryByRole("heading", { name: "Groups" })).toBeNull();
  });

  it("makes one for whoever runs the space", async () => {
    let refuse = true;
    server((path, body) => {
      if (path === "/api/spaces/s1") return view;
      if (path === "/api/groups/g2") return quiet;
      if (!body) return new No("unavailable");
      const answer = refuse ? new No("too-many-groups") : { space: "s1", group: "g2" };
      refuse = false;
      return answer;
    });
    const { container } = await renderAt("/spaces/s1");
    await userEvent.click(await screen.findByText("Make one"));
    await userEvent.click(screen.getByRole("button", { name: "Make it" }));
    expect(screen.getByLabelText("What it's called")).toBeInvalid();
    await userEvent.type(screen.getByLabelText("What it's called"), "Quiet table");
    await userEvent.click(screen.getByRole("radio", { name: /^Only people with its link/ }));
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Make it" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("as many groups as it can");
    await userEvent.click(screen.getByRole("button", { name: "Make it" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Quiet table" })).toBeVisible();
    expect(sent.at(-1)).toEqual([
      "/api/spaces/s1/groups",
      { name: "Quiet table", joining: "by-link" },
    ]);
  });

  it("is run by whoever runs the space, who can join it too", async () => {
    let now = quiet;
    server((path, body) => {
      if (path.endsWith("/join")) {
        now = {
          ...now,
          members: [
            ...now.members,
            {
              id: "m-ana",
              name: "Ana",
              pronouns: null,
              picture: null,
              photo: null,
              roles: [],
              custom: [],
              kept_out: false,
            },
          ],
        };
      }
      if (path.endsWith("/joining")) now = { ...now, joining: "open" };
      return body ? null : now;
    });
    const { container } = await renderAt("/groups/g2");
    expect(await screen.findByText(/because of your role in the space/)).toBeVisible();
    expect(screen.getByRole("heading", { name: "Invite people" })).toBeVisible();
    expect(screen.queryByRole("heading", { name: "Leave" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByText("You're in Quiet table now.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "2 people here" })).toHaveFocus();
    // Showing it to the whole space waits for them to save it.
    await userEvent.click(screen.getByRole("radio", { name: /^Anyone in the space/ }));
    expect(sent).toHaveLength(1);
    const how = screen.getByRole("region", { name: "How people join" });
    await userEvent.click(within(how).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    // An open one has no link.
    expect(screen.queryByRole("heading", { name: "Invite people" })).toBeNull();
    expect(sent.at(-1)).toEqual(["/api/groups/g2/joining", { joining: "open" }]);
  });

  it("is joined by its link under the name they have in the space", async () => {
    server((path, body) => {
      if (path === "/api/groups/g1") return inside;
      if (body) return { space: "s1", group: "g1" };
      const group = { id: "g1", name: "Tuesdays" };
      return { space: "s1", name: "Night Owls", group, joined: false };
    });
    const { container } = await renderAt("/join/secret");
    expect(await screen.findByRole("heading", { name: "Join Tuesdays" })).toBeVisible();
    expect(screen.getByText(/^It's in Night Owls/)).toBeVisible();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Tuesdays" })).toBeVisible();
    expect(sent).toEqual([["/api/invites/secret", { name: null }]]);
  });

  it("says they need to be in its space first", async () => {
    server(() => new No("not-in-space"));
    await renderAt("/join/secret");
    expect(await screen.findByRole("alert")).toHaveTextContent("join the space this link belongs");
  });
});

describe("an invite", () => {
  it("joins under a name, and says which name can't be used", async () => {
    let taken = true;
    server((path, body) => {
      if (path === "/api/spaces/s1") return asBo;
      if (!body) return { space: "s1", name: "Night Owls", group: null, joined: false };
      const answer = taken ? new No("name-taken") : { space: "s1", group: null };
      taken = false;
      return answer;
    });
    const { container } = await renderAt("/join/secret");
    expect(await screen.findByRole("heading", { name: "Join Night Owls" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    const name = screen.getByLabelText("What you're called here");
    await userEvent.type(name, "Ana");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("already has that name");
    expect(name).toBeInvalid();
    await userEvent.clear(name);
    await userEvent.type(name, "Bo");
    await userEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Night Owls" })).toBeVisible();
    expect(sent.at(-1)).toEqual(["/api/invites/secret", { name: "Bo" }]);
  });

  it("offers their profile's name", async () => {
    profile = { ...profile, name: "Bo" };
    server((path) =>
      path === "/api/spaces"
        ? { spaces: [], cant_make: null }
        : { space: "s1", name: "Night Owls", group: null, joined: false },
    );
    const { unmount } = await renderAt("/join/secret");
    expect(await screen.findByLabelText("What you're called here")).toHaveValue("Bo");
    unmount();
    await renderAt("/spaces");
    expect(await screen.findByLabelText("What you're called here")).toHaveValue("Bo");
  });

  it("sends someone to sign in, and remembers where they were going", async () => {
    server(() => new No("signed-out"), false);
    await renderAt("/join/secret");
    const main = screen.getByRole("main");
    await userEvent.click(await within(main).findByRole("link", { name: "Sign in" }));
    expect(sessionStorage.getItem("hushfire.return-invite.v1")).toBe("secret");
  });

  it("says when the link doesn't work", async () => {
    server(() => new No("not-found"));
    await renderAt("/join/old");
    expect(await screen.findByRole("alert")).toHaveTextContent("doesn't work any more");
  });
});
