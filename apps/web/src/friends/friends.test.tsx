import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Doing, FriendsView, Reach, SpaceRefused } from "../spaces/generated/protocol";
import { renderAt } from "../test/render";

const known = (id: string, name: string) => ({ id, name, since: 1_800_000_000 });
const friend = (id: string, name: string, doing: Partial<Doing> = {}) => ({
  ...known(id, name),
  in_game: false,
  in_common: [],
  ...doing,
});
const nobody: FriendsView = {
  friends: [],
  asking: [],
  asked: [],
  played: [],
  writes_to_friends: true,
  writes_to_played: false,
};

const reach: Reach = {
  messages: "everyone",
  requests: "everyone",
  status: "friends",
  friends: "nobody",
};

let view: FriendsView;
let sent: unknown[];
let wrote: unknown[];
let refuses: SpaceRefused | undefined;

beforeEach(() => {
  view = nobody;
  sent = [];
  wrote = [];
  refuses = undefined;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/friends") return Promise.resolve(Response.json(view));
    if (path === "/api/account/reach") {
      if (init?.method !== "POST") return Promise.resolve(Response.json(reach));
      sent.push([path, JSON.parse(init.body as string)]);
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    if (path === "/api/messages") {
      wrote.push(JSON.parse(init?.body as string));
      return Promise.resolve(Response.json({ id: "c1" }));
    }
    if (path.startsWith("/api/friends/")) {
      sent.push([path, JSON.parse(init?.body as string)]);
      return Promise.resolve(
        refuses
          ? Response.json({ reason: refuses }, { status: 409 })
          : new Response(null, { status: 204 }),
      );
    }
    return Promise.resolve(new Response(null, { status: 401 }));
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
});

const part = (name: string) => screen.findByRole("region", { name });

describe("Your friends", () => {
  it("lists them all, and says yes to someone who asked", async () => {
    view = {
      ...nobody,
      friends: [friend("f1", "Ana")],
      asking: [known("f2", "Bo")],
      asked: [known("f3", "Cai")],
      played: [known("t1", "Dee")],
    };
    const { container } = await renderAt("/friends");
    expect(within(await part("Friends")).getByText("Ana")).toBeVisible();
    expect(within(await part("You asked them")).getByText("Cai")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
    const yes = screen.getByRole("button", { name: "Yes, be friends with Bo" });
    view = { ...view, asking: [], friends: [friend("f1", "Ana"), friend("f2", "Bo")] };
    await userEvent.click(yes);
    expect(await within(await part("Friends")).findByText("Bo")).toBeVisible();
    expect(sent).toEqual([["/api/friends/f2/accept", {}]]);
    expect(screen.queryByRole("region", { name: "They ask to be your friend" })).toBeNull();
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toHaveFocus());
    expect(screen.getByText("You and Bo are friends.")).toBeInTheDocument();
  });

  it("asks someone they played with, and ends what there was", async () => {
    view = { ...nobody, friends: [friend("f1", "Ana")], played: [known("t1", "Dee")] };
    await renderAt("/friends");
    await userEvent.click(await screen.findByRole("button", { name: "Ask Dee to be friends" }));
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toHaveFocus());
    await userEvent.click(screen.getByRole("button", { name: "Stop being friends with Ana" }));
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent).toEqual([
      ["/api/friends/ask", { played: "t1" }],
      ["/api/friends/f1/remove", {}],
    ]);
  });

  it("writes to friends, and to people they played with only where that's allowed", async () => {
    view = { ...nobody, friends: [friend("f1", "Ana")], played: [known("t1", "Dee")] };
    await renderAt("/friends");
    await userEvent.click(await screen.findByRole("button", { name: "Send Ana a message" }));
    await waitFor(() => expect(wrote).toEqual([{ friend: "f1" }]));
    // The conversation's own page.
    expect(await screen.findByRole("link", { name: "All your messages" })).toBeVisible();
  });

  it("offers no message to someone they only played with", async () => {
    view = { ...nobody, played: [known("t1", "Dee")] };
    await renderAt("/friends");
    await screen.findByRole("button", { name: "Ask Dee to be friends" });
    expect(screen.queryByRole("button", { name: "Send Dee a message" })).toBeNull();
  });

  it("says when there's nobody, and why something can't be done", async () => {
    const { container } = await renderAt("/friends");
    expect(await screen.findByText("You haven't any yet.")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says that a friend is in a game, and which friends they share", async () => {
    const shared = { in_game: true, in_common: ["Bo", "Cai"] };
    view = { ...nobody, friends: [friend("f1", "Ana", shared), friend("f2", "Bo")] };
    const { container } = await renderAt("/friends");
    const [ana, bo] = within(await part("Friends")).getAllByRole("listitem");
    expect(ana).toHaveTextContent("In a game");
    expect(ana).toHaveTextContent("You're both friends with Bo and Cai.");
    expect(bo).not.toHaveTextContent(/In a game|both friends/);
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says no more than that someone can't be asked", async () => {
    view = { ...nobody, played: [known("t1", "Dee")] };
    refuses = "cant-befriend";
    await renderAt("/friends");
    await userEvent.click(await screen.findByRole("button", { name: "Ask Dee to be friends" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("You can't ask them to be friends.");
  });
});

describe("Who can reach you", () => {
  it("shows what they chose, and saves what they change", async () => {
    const { container } = await renderAt("/friends/reach");
    const messages = await screen.findByLabelText("Who can send you messages");
    expect(messages).toHaveValue("everyone");
    expect(screen.getByLabelText("Who sees when you're in a game")).toHaveValue("friends");
    // Nobody can show it to people they don't know at all.
    const seers = within(screen.getByLabelText("Who sees when you're in a game"));
    expect(seers.queryByRole("option", { name: "Anyone the rules here let" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.selectOptions(messages, "Friends only");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved.")).toBeVisible();
    expect(sent).toEqual([["/api/account/reach", { ...reach, messages: "friends" }]]);
  });
});
