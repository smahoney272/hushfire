import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { createRootRoute, createRouter, RouterContextProvider } from "@tanstack/react-router";
import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { onDevice, setupsKey } from "./device";
import type { KeptSetup } from "./generated/protocol";
import { KeptSetups, type Chosen } from "./KeptSetups";

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../packages/engine/pkg/board_bg.wasm"),
);
const load = () => loadEngine(bytes);

const seerless: KeptSetup = {
  name: "No seer",
  game: "werewolf",
  modifiers: ["teams-only"],
  changes: { without: ["seer"] },
};
const asChosen = ({ game, modifiers, changes }: KeptSetup): Chosen => ({
  game,
  modifiers,
  pick: { changes, playable: true },
});
const plain: Chosen = {
  game: "low-tide",
  modifiers: [],
  pick: { changes: {}, playable: true },
};

function Form({
  from = plain,
  games = ["werewolf", "low-tide"],
  place,
  onStart = vi.fn(),
}: {
  from?: Chosen;
  games?: string[];
  place?: Parameters<typeof KeptSetups>[0]["place"];
  onStart?: () => void;
}) {
  const [chosen, setChosen] = useState(from);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        onStart();
      }}
    >
      <h1>Start</h1>
      <KeptSetups chosen={chosen} games={games} onUse={setChosen} place={place} load={load} />
      <output>{JSON.stringify(chosen)}</output>
    </form>
  );
}

const chosen = () => JSON.parse(document.querySelector("output")?.textContent ?? "") as Chosen;
const open = () => userEvent.click(screen.getByText("Setups you've kept"));
const press = async (name: string) => userEvent.click(await screen.findByRole("button", { name }));
const store = (...setups: unknown[]) => localStorage.setItem(setupsKey, JSON.stringify(setups));

beforeEach(() => localStorage.clear());

it("keeps the setup on this device by keyboard, without starting the game, and uses it later", async () => {
  const onStart = vi.fn();
  renderInApp(<Form from={asChosen(seerless)} onStart={onStart} />);
  await open();
  expect(screen.getByText(/^Nothing yet/)).toBeVisible();
  await userEvent.type(screen.getByLabelText("Name for the setup"), "{Enter}");
  expect(screen.getByRole("alert")).toHaveTextContent("Give it a name.");
  await userEvent.type(screen.getByLabelText("Name for the setup"), "  No   seer {Enter}");
  expect(await screen.findByRole("heading", { name: "On this device" })).toBeVisible();
  expect(onStart).not.toHaveBeenCalled();
  expect(onDevice()).toEqual([seerless]);
  expect(await axeViolations(document.body)).toEqual([]);

  cleanup();
  renderInApp(<Form />);
  await open();
  expect(screen.getByText("Left out: Seer")).toBeVisible();
  expect(screen.getByText("Rule changes: Teams only")).toBeVisible();
  await press("Use this: No seer");
  expect(await screen.findByText("No seer is chosen.", { selector: "p" })).toBeVisible();
  expect(chosen()).toEqual(asChosen(seerless));
});

it("deletes one, and puts it back", async () => {
  store(seerless);
  renderInApp(<Form />);
  await open();
  await press("Delete: No seer");
  expect(onDevice()).toEqual([]);
  await press("Put No seer back");
  expect(await screen.findByRole("button", { name: "Use this: No seer" })).toBeVisible();
  expect(onDevice()).toEqual([seerless]);
});

it("says when a new version of the pack means one can't be played as it was", async () => {
  const old = { ...seerless, name: "Old", changes: { without: ["long-gone"] } };
  const fewer = { ...seerless, name: "Fewer", modifiers: ["teams-only", "long-gone"] };
  const elsewhere = {
    ...seerless,
    name: "Elsewhere",
    game: "nonesuch",
    changes: {},
    modifiers: [],
  };
  store(elsewhere, fewer, old, { name: "Broken" }, 7);
  renderInApp(<Form />);
  await open();
  await press("Use this: Old");
  expect(await screen.findByText(/^Old is chosen, but/, { selector: "p" })).toBeVisible();
  expect(chosen().pick.playable).toBe(false);
  expect(screen.getByText(/^Once the setup can be played/)).toBeVisible();
  await press("Use this: Fewer");
  expect(await screen.findByText(/^Fewer is chosen, without/, { selector: "p" })).toBeVisible();
  expect(chosen()).toEqual(asChosen(seerless));
  expect(screen.getByText("This game isn't offered here.")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Use this: Elsewhere" })).toBeNull();
  expect(screen.queryByText("Broken")).toBeNull();
});

it("says so when this device is full", async () => {
  store(...Array.from({ length: 50 }, (_, n) => ({ ...seerless, name: `Setup ${n}` })));
  renderInApp(<Form from={asChosen(seerless)} />);
  await open();
  await userEvent.type(screen.getByLabelText("Name for the setup"), "Another");
  await press("Keep it");
  expect(await screen.findByRole("alert")).toHaveTextContent(/as many setups as it can keep/);
  expect(onDevice()).toHaveLength(50);
});

it("shows what's shared where a room is being opened, and shares there", async () => {
  const at = "/api/spaces/s1/setups";
  const shared = [{ setup: seerless, by: "Nia", removes: false }];
  const sent: unknown[] = [];
  let refuse = true;
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path !== at) return Promise.resolve(new Response(null, { status: 404 }));
    if (init?.method !== "POST") return Promise.resolve(Response.json(shared));
    sent.push(JSON.parse(init.body as string));
    const answer = refuse
      ? Response.json({ reason: "setup-name-taken" }, { status: 409 })
      : new Response(null, { status: 204 });
    refuse = false;
    return Promise.resolve(answer);
  });
  const place = { at: { space: "s1" }, name: "Night Owls" };
  renderInApp(<Form from={asChosen(seerless)} place={place} />);
  await open();
  const heading = await screen.findByRole("heading", { name: "Shared in Night Owls" });
  const list = within(heading.parentElement as HTMLElement);
  expect(list.getByText(/shared by Nia/)).toBeVisible();
  expect(list.queryByRole("button", { name: "Delete: No seer" })).toBeNull();
  expect(await axeViolations(document.body)).toEqual([]);

  await userEvent.type(screen.getByLabelText("Name for the setup"), "No seer");
  await userEvent.selectOptions(screen.getByLabelText("Where to keep it"), "Shared in Night Owls");
  await press("Keep it");
  expect(await screen.findByRole("alert")).toHaveTextContent(/Someone else shared a setup/);
  await press("Keep it");
  expect(await screen.findByText("No seer is kept.", { selector: "p" })).toBeVisible();
  expect(sent).toEqual([seerless, seerless]);
  expect(onDevice()).toEqual([]);
});

it("doesn't offer to share in a group, which shows what's shared in what it's part of", async () => {
  vi.stubGlobal("fetch", (path: string) =>
    Promise.resolve(
      path === "/api/groups/g1/setups"
        ? Response.json([{ setup: seerless, by: null, removes: false }])
        : new Response(null, { status: 404 }),
    ),
  );
  renderInApp(<Form place={{ at: { group: "g1" }, name: "Quiet table" }} />);
  await open();
  expect(await screen.findByRole("button", { name: "Use this: No seer" })).toBeVisible();
  expect(screen.queryByLabelText("Where to keep it")).toBeNull();
});

it("keeps it with the account of whoever is signed in, unless they'd rather not", async () => {
  let kept: KeptSetup[] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/account") return Promise.resolve(Response.json({ id: "a1" }));
    if (init?.method !== "POST") return Promise.resolve(Response.json(kept));
    const body = JSON.parse(init.body as string) as KeptSetup;
    kept = path === "/api/account/setups" ? [body] : [];
    return Promise.resolve(new Response(null, { status: 204 }));
  });
  renderInApp(<Form from={asChosen(seerless)} />);
  await open();
  expect(await screen.findByLabelText("Where to keep it")).toHaveValue("account");
  await userEvent.type(screen.getByLabelText("Name for the setup"), "No seer");
  await press("Keep it");
  expect(await screen.findByRole("heading", { name: "With your account" })).toBeVisible();
  expect(kept).toEqual([seerless]);
  // It isn't left on a device someone else may use.
  expect(onDevice()).toEqual([]);
  await press("Delete: No seer");
  expect(await screen.findByRole("button", { name: "Put No seer back" })).toBeVisible();
  expect(kept).toEqual([]);
});

it("starts from one someone published, and publishes one", async () => {
  const one = (id: string | null, setup: KeptSetup) => ({
    id,
    setup,
    players: { least: 5, most: 12 },
    roles: 7,
    complex: 1,
    mine: false,
    hidden: false,
    at: 1_800_000_000,
    key: id ?? "plain",
    plays: 0,
    likes: 0,
    played: false,
    liked: false,
  });
  const sent: unknown[] = [];
  vi.stubGlobal("fetch", (path: string, init?: RequestInit) => {
    if (path === "/api/account") return Promise.resolve(Response.json({ id: "a1" }));
    if (path === "/api/account/setups") return Promise.resolve(Response.json([]));
    if (init?.method !== "POST")
      return Promise.resolve(
        Response.json({
          publishes: true,
          setups: [
            one(null, { name: "", game: "werewolf", modifiers: [], changes: {} }),
            one("p1", { ...seerless, name: "Quiet village" }),
            one("p2", { ...seerless, name: "Elsewhere", game: "nonesuch" }),
          ],
        }),
      );
    sent.push([path, JSON.parse(init.body as string)]);
    return Promise.resolve(Response.json({ reason: "there-already" }, { status: 409 }));
  });
  const onStart = vi.fn();
  // It links to the page with all of them.
  const router = createRouter({ routeTree: createRootRoute() });
  renderInApp(
    <RouterContextProvider router={router}>
      <Form onStart={onStart} />
    </RouterContextProvider>,
  );
  await open();
  await userEvent.click(await screen.findByText("Setups people have published"));
  expect(screen.getByText("1 setup")).toBeVisible();
  await userEvent.type(screen.getByLabelText("Part of its name"), "quiet{Enter}");
  expect(onStart).not.toHaveBeenCalled();
  expect(await axeViolations(document.body)).toEqual([]);
  await press("Use this: Quiet village");
  expect(await screen.findByText("Quiet village is chosen.", { selector: "p" })).toBeVisible();
  expect(chosen()).toEqual(asChosen(seerless));

  await userEvent.type(screen.getByLabelText("Name for the setup"), "No seer");
  await userEvent.selectOptions(screen.getByLabelText("Where to keep it"), "everyone");
  expect(screen.getByText(/They aren't told that it's yours/)).toBeVisible();
  await press("Keep it");
  expect(await screen.findByRole("alert")).toHaveTextContent(/That setup is here already/);
  expect(sent).toEqual([["/api/setups", seerless]]);
});
