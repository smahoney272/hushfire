import { axeViolations } from "@hushfire/ui/testing";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import type { PublishedSetup } from "../setups/generated/protocol";
import { renderAt } from "../test/render";

const setup = (n: number, more: Partial<PublishedSetup> = {}): PublishedSetup => ({
  id: `p${n}`,
  setup: { name: `Setup ${n}`, game: "werewolf", modifiers: [], changes: { without: ["seer"] } },
  players: { least: 5, most: 12 },
  roles: 7,
  complex: 1,
  mine: false,
  hidden: false,
  at: 1_800_000_000 - n,
  key: `k${n}`,
  plays: 0,
  likes: 0,
  played: false,
  liked: false,
  ...more,
});

let setups: PublishedSetup[];
let sent: unknown[];
let signedIn: boolean;

beforeEach(() => {
  setups = [];
  sent = [];
  signedIn = true;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (init?.method === "POST") {
      sent.push([path, JSON.parse(init.body as string)]);
      if (path.endsWith("/report"))
        return Promise.resolve(Response.json({ report: "r1" }, { status: 201 }));
      if (path.endsWith("/like"))
        setups = setups.map((one) => ({ ...one, liked: true, likes: one.likes + 1 }));
      if (path.endsWith("/remove")) setups = setups.filter(({ hidden }) => hidden);
      return Promise.resolve(new Response(null, { status: 204 }));
    }
    if (path === "/api/setups") return Promise.resolve(Response.json({ publishes: true, setups }));
    if (path === "/api/account" && signedIn) return Promise.resolve(Response.json({ id: "a1" }));
    return Promise.resolve(new Response(null, { status: path === "/api/account" ? 401 : 404 }));
  });
});

const row = (name: string) => within(screen.getByText(name).closest("li") as HTMLElement);

it("shows them, keeps a copy of one and reports one", async () => {
  setups = [setup(0, { id: null, setup: { ...setup(0).setup, name: "", changes: {} } }), setup(1)];
  await renderAt("/setups");
  expect(await screen.findByText("2 setups")).toBeVisible();
  const one = row("Setup 1");
  expect(one.getByText("Left out: Seer")).toBeVisible();
  expect(one.getByText(/^A little to learn: 1 of its 7 roles/)).toBeVisible();
  expect(await axeViolations(document.body)).toEqual([]);

  await userEvent.click(one.getByRole("button", { name: "Keep a copy: Setup 1" }));
  await waitFor(() => expect(sent).toEqual([["/api/account/setups", setup(1).setup]]));
  expect((await screen.findAllByText(/^Setup 1 is with the setups/))[0]).toBeVisible();

  await userEvent.click(one.getByText("Report Setup 1"));
  await userEvent.selectOptions(one.getByRole("combobox"), "spam");
  await userEvent.click(one.getByRole("button", { name: "Send the report" }));
  await waitFor(() => expect(sent).toHaveLength(2));
  expect(sent[1]).toEqual(["/api/setups/p1/report", { category: "spam", words: "" }]);
});

it("lets whoever published one take it out, and says when it's hidden", async () => {
  setups = [setup(1, { mine: true }), setup(2, { mine: true, hidden: true })];
  await renderAt("/setups");
  await userEvent.click(await screen.findByRole("button", { name: "Take it out: Setup 1" }));
  expect(screen.getByText(/^A moderator hid this/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Take it out: Setup 2" })).toBeNull();
  await waitFor(() =>
    expect(
      screen.getByRole("heading", { level: 1, name: "Setups people have published" }),
    ).toHaveFocus(),
  );
  expect(sent).toEqual([["/api/setups/p1/remove", {}]]);
});

it("shows ten at a time, and goes on from the first new one", async () => {
  setups = Array.from({ length: 12 }, (_, n) => setup(n));
  await renderAt("/setups");
  await userEvent.click(await screen.findByRole("button", { name: "Show more" }));
  await waitFor(() => expect(screen.getByText("Setup 10").closest("li")).toHaveFocus());
  expect(screen.queryByRole("button", { name: "Show more" })).toBeNull();
});

it("asks someone signed out to sign in", async () => {
  signedIn = false;
  await renderAt("/setups");
  expect(await screen.findByText("Sign in to see the setups people have published.")).toBeVisible();
});

it("lets whoever has played one like it", async () => {
  const plain = { ...setup(0).setup, name: "", changes: {} };
  setups = [setup(0, { id: null, setup: plain, played: true, plays: 3, likes: 1 }), setup(1)];
  await renderAt("/setups");
  expect(await screen.findByText("Played in 3 online games. 1 person likes it.")).toBeVisible();
  const likes = screen.getAllByRole("button", { name: /^Like/ });
  expect(likes).toHaveLength(1);
  await userEvent.click(likes[0] as HTMLElement);
  const liked = await screen.findByRole("button", { name: "Stop liking it: Folk Werewolf" });
  expect(liked).toHaveFocus();
  expect(screen.getByText("Played in 3 online games. 2 people like it.")).toBeVisible();
  expect(sent).toEqual([["/api/setups/like", { key: "k0", likes: true }]]);
  expect(await axeViolations(document.body)).toEqual([]);
});
