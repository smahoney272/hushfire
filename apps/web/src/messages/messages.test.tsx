import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  Conversation,
  ConversationView,
  DirectMessage,
  MessageRefused,
} from "../spaces/generated/protocol";
import { renderAt } from "../test/render";
import { joined } from "./useThread";

const said = (id: string, words: string | null, mine = false): DirectMessage => ({
  id,
  mine,
  words,
  links: [],
  at: 1_800_000_000,
});
const about = (id: string, name: string, more: Partial<Conversation> = {}): Conversation => ({
  id,
  name,
  team: false,
  waiting: false,
  unread: false,
  last: "Hello",
  mine: false,
  at: 1_800_000_000,
  ...more,
});

let all: Conversation[];
let view: ConversationView;
let older: ConversationView | undefined;
let sent: unknown[];
let refuses: MessageRefused | undefined;

beforeEach(() => {
  all = [];
  view = { name: "Bo", waiting: false, messages: [], earlier: false };
  older = undefined;
  sent = [];
  refuses = undefined;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (init?.method === "POST" && path.startsWith("/api/messages")) {
      sent.push([path.replace("/api/messages", ""), JSON.parse(init.body as string)]);
      const read = path.endsWith("/read");
      if (refuses && !read)
        return Promise.resolve(Response.json({ reason: refuses }, { status: 409 }));
      if (path.endsWith("/report"))
        return Promise.resolve(Response.json({ report: "r1" }, { status: 201 }));
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    if (path === "/api/messages") return Promise.resolve(Response.json(all));
    if (path.includes("?before=")) return Promise.resolve(Response.json(older));
    if (path.startsWith("/api/messages/")) return Promise.resolve(Response.json(view));
    return Promise.resolve(new Response(null, { status: 401 }));
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
});

const lines = async () => {
  const here = await screen.findByRole("region", { name: "What you and Bo wrote" });
  return within(here).getAllByRole("listitem");
};
const box = () => screen.findByRole("textbox", { name: "Send Bo a message" });

describe("Your messages", () => {
  it("lists conversations, with strangers' apart and what's new said in words", async () => {
    all = [
      about("c1", "Ana", { unread: true, last: "Tonight?" }),
      about("c2", "Cai", { mine: true, last: "See you" }),
      about("c3", "Dee", { waiting: true, last: "Good game!" }),
    ];
    const { container } = await renderAt("/messages");
    const ana = await screen.findByRole("link", { name: "Ana" });
    expect(ana).toHaveAttribute("href", "/messages/c1");
    expect(ana.closest("li")).toHaveTextContent(/New.*Tonight\?/);
    expect(screen.getByText("You: See you")).toBeVisible();
    const waiting = screen.getByRole("region", { name: "From people you don't know" });
    expect(within(waiting).getAllByRole("listitem")).toHaveLength(1);
    expect(within(waiting).getByRole("link", { name: "Dee" })).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says when there's nothing", async () => {
    await renderAt("/messages");
    expect(await screen.findByText(/^There's nothing yet\./)).toBeVisible();
  });
});

describe("a conversation", () => {
  it("shows what was said, marks it read, and sends more", async () => {
    view = { ...view, messages: [said("m1", "Hello"), said("m2", null, true)] };
    const { container } = await renderAt("/messages/c1");
    expect(await screen.findByText("Hello")).toBeVisible();
    expect(screen.getByText("You took this message back.")).toBeVisible();
    await waitFor(() => expect(sent).toEqual([["/c1/read", { to: "m1" }]]));
    expect(await axeViolations(container)).toEqual([]);

    view = { ...view, messages: [...view.messages, said("m3", "Hi, Bo", true)] };
    await userEvent.type(await box(), "Hi, Bo{Enter}");
    expect(await screen.findByText("Hi, Bo", { selector: ".chat__words" })).toBeVisible();
    expect(sent.at(-1)).toEqual(["/c1/send", { words: "Hi, Bo" }]);
    await waitFor(async () => expect(await box()).toHaveValue(""));
  });

  it("keeps what couldn't be sent, and says why", async () => {
    refuses = "in-game";
    await renderAt("/messages/c1");
    await userEvent.type(await box(), "Who are you?{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent(/until your game is over/);
    expect(await box()).toHaveValue("Who are you?");
    expect(await box()).toHaveAttribute("aria-invalid", "true");
  });

  it("lets a stranger write again only when asked to", async () => {
    view = { ...view, waiting: true, messages: [said("m1", "Good game!")] };
    const { container } = await renderAt("/messages/c1");
    const yes = await screen.findByRole("button", { name: "Let Bo write to me" });
    expect(screen.queryByRole("textbox", { name: "Send Bo a message" })).toBeNull();
    expect(await axeViolations(container)).toEqual([]);
    view = { ...view, waiting: false };
    await userEvent.click(yes);
    expect(await box()).toBeVisible();
    expect(sent.at(-1)).toEqual(["/c1/answer", {}]);
    expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
  });

  it("reports what the other wrote, and takes back only one's own", async () => {
    view = { ...view, messages: [said("m1", "You tapioca."), said("m2", "Oh.", true)] };
    const { container } = await renderAt("/messages/c1");
    const [theirs, mine] = await lines();
    await userEvent.click(within(theirs!).getByText(/^More/));
    expect(within(theirs!).queryByRole("button", { name: "Take it back" })).toBeNull();
    await userEvent.click(within(theirs!).getByRole("button", { name: "Report it" }));
    const form = screen.getByRole("region", { name: "Report what Bo wrote" });
    expect(within(form).getByText("You tapioca.")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);

    await userEvent.click(within(mine!).getByText(/^More/));
    expect(within(mine!).queryByRole("button", { name: "Report it" })).toBeNull();
    await userEvent.click(within(mine!).getByRole("button", { name: "Take it back" }));
    await waitFor(() => expect(sent.at(-1)).toEqual(["/c1/of/m2/take-back", {}]));
  });

  it("deletes it for them, and blocks the other", async () => {
    await renderAt("/messages/c1");
    await userEvent.click(await screen.findByText("Delete this, or block them"));
    await userEvent.click(screen.getByRole("button", { name: "Block Bo" }));
    await waitFor(() => expect(sent).toContainEqual(["/c1/block", {}]));
    await userEvent.click(screen.getByRole("button", { name: "Delete it for me" }));
    expect(await screen.findByRole("heading", { name: "Your messages" })).toBeVisible();
    expect(sent.at(-1)).toEqual(["/c1/clear", {}]);
  });

  it("puts earlier messages before the others", async () => {
    view = { ...view, messages: [said("m2", "Second")], earlier: true };
    older = { ...view, messages: [said("m1", "First")], earlier: false };
    await renderAt("/messages/c1");
    await userEvent.click(await screen.findByRole("button", { name: "Show earlier messages" }));
    await screen.findByText("First");
    const words = (await lines()).map((one) => one.textContent);
    expect(words[0]).toContain("First");
    expect(words[1]).toContain("Second");
    expect(screen.queryByRole("button", { name: "Show earlier messages" })).toBeNull();
  });
});

describe("joining the latest page to what's known", () => {
  it("keeps earlier ones, takes what changed, and starts again after a gap", () => {
    const known = [said("m1", "1"), said("m2", "2"), said("m3", "3")];
    expect(joined(known, [said("m2", null), said("m3", "3"), said("m4", "4")])).toEqual([
      said("m1", "1"),
      said("m2", null),
      said("m3", "3"),
      said("m4", "4"),
    ]);
    expect(joined(known, [said("m9", "9")])).toEqual([said("m9", "9")]);
    expect(joined(known, [])).toEqual([]);
  });
});
