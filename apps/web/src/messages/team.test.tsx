import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  MessageRefused,
  TeamMessage,
  TeamThread,
  TeamThreadView,
} from "../spaces/generated/protocol";
import { renderAt } from "../test/render";

const said = (id: string, words: string | null, more: Partial<TeamMessage> = {}): TeamMessage => ({
  id,
  from_team: true,
  mine: false,
  by: null,
  words,
  at: 1_800_000_000,
  ...more,
});

let threads: TeamThread[];
let view: TeamThreadView;
let sent: unknown[];
let refuses: MessageRefused | undefined;

beforeEach(() => {
  threads = [];
  view = {
    team: false,
    scope: "s1",
    space: "Night Owls",
    member: "Bo",
    messages: [said("m1", "Please keep it kind.")],
    earlier: false,
  };
  sent = [];
  refuses = undefined;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (init?.method === "POST" && path.startsWith("/api/team-messages/t1")) {
      const read = path.endsWith("/read");
      sent.push([path.replace("/api/team-messages/t1", ""), JSON.parse(init.body as string)]);
      if (refuses && !read)
        return Promise.resolve(Response.json({ reason: refuses }, { status: 403 }));
      if (path.endsWith("/report"))
        return Promise.resolve(Response.json({ report: "r1" }, { status: 201 }));
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    if (path === "/api/spaces/s1/team-messages") return Promise.resolve(Response.json(threads));
    if (path === "/api/team-messages/t1") return Promise.resolve(Response.json(view));
    if (path === "/api/messages")
      return Promise.resolve(
        Response.json([
          {
            id: "t1",
            name: "Night Owls",
            team: true,
            waiting: false,
            unread: true,
            last: "Please keep it kind.",
            mine: false,
            at: 1_800_000_000,
          },
        ]),
      );
    return Promise.resolve(new Response(null, { status: 401 }));
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
});

describe("what a space's moderators and a member write to each other", () => {
  it("is among a member's messages, from the moderators and not from one of them", async () => {
    await renderAt("/messages");
    const link = await screen.findByRole("link", { name: "The moderators of Night Owls" });
    expect(link).toHaveAttribute("href", "/team-messages/t1");
  });

  it("lets a member answer, and report what a moderator wrote", async () => {
    const { container } = await renderAt("/team-messages/t1");
    expect(
      await screen.findByRole("heading", { level: 1, name: "The moderators of Night Owls" }),
    ).toBeVisible();
    const box = screen.getByRole("textbox", { name: "Answer the moderators of Night Owls" });
    await waitFor(() => expect(sent).toContainEqual(["/read", { to: "m1" }]));
    expect(await axeViolations(container)).toEqual([]);
    await userEvent.type(box, "Sorry, I will.{Enter}");
    await waitFor(() => expect(sent).toContainEqual(["/send", { words: "Sorry, I will." }]));

    expect(screen.queryByRole("button", { name: "Take it back" })).toBeNull();
    await userEvent.click(screen.getByText("More", { exact: false, selector: "summary" }));
    await userEvent.click(screen.getByRole("button", { name: "Report it" }));
    const report = screen.getByRole("region", { name: "Report what a moderator wrote" });
    expect(within(report).getByText("Please keep it kind.")).toBeVisible();
  });

  it("tells a moderator which of them wrote, and takes back only their own", async () => {
    view = {
      ...view,
      team: true,
      messages: [
        said("m1", "Please keep it kind.", { by: "Mo" }),
        said("m2", "And be on time.", { by: "Ana", mine: true }),
        said("m3", "Sorry, I will.", { from_team: false }),
      ],
    };
    const { container } = await renderAt("/team-messages/t1");
    const region = await screen.findByRole("region", { name: "What the moderators and Bo wrote" });
    const lines = within(region).getAllByRole("listitem");
    expect(lines.map((line) => line.querySelector("strong")?.textContent)).toEqual([
      "Mo",
      "You",
      "Bo",
    ]);
    expect(screen.getByRole("link", { name: "All messages from the moderators" })).toHaveAttribute(
      "href",
      "/spaces/s1/messages",
    );
    expect(await axeViolations(container)).toEqual([]);
    expect(within(region).getAllByText(/^More/, { selector: "summary" })).toHaveLength(1);
    await userEvent.click(within(region).getByText(/^More/, { selector: "summary" }));
    await userEvent.click(within(region).getByRole("button", { name: "Take it back" }));
    await waitFor(() => expect(sent).toContainEqual(["/of/m2/take-back", {}]));
    refuses = "in-game";
    const box = screen.getByRole("textbox", { name: "Write to Bo as a moderator" });
    await userEvent.type(box, "Hello{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent(/until your game is over/);
    expect(box).toHaveValue("Hello");
  });

  it("can't be added to once the member has left", async () => {
    view = { ...view, team: true, member: null };
    await renderAt("/team-messages/t1");
    expect(await screen.findByText("They've left, so you can't write to them.")).toBeVisible();
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("is listed for the moderators, with what's new said in words", async () => {
    threads = [
      { id: "t1", member: "Bo", unread: true, last: "Sorry", from_team: false, at: 1_800_000_000 },
      { id: "t2", member: null, unread: false, last: "Hi", from_team: true, at: 1_800_000_000 },
    ];
    const { container } = await renderAt("/spaces/s1/messages");
    const bo = await screen.findByRole("link", { name: "Bo" });
    expect(bo).toHaveAttribute("href", "/team-messages/t1");
    expect(bo.closest("li")).toHaveTextContent(/New.*Sorry/);
    expect(screen.getByRole("link", { name: "Someone who left" })).toBeVisible();
    expect(screen.getByText("Moderators: Hi")).toBeVisible();
    expect(await axeViolations(container)).toEqual([]);
  });
});
