import { axeViolations } from "@hushfire/ui/testing";
import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { renderAt } from "../test/render";
import { FakeSocket, latest } from "../test/socket";
import { rememberRoom } from "./keys";

// This instance has rooms on.
vi.mock("../instance", async (original) => {
  const { instance } = await original<typeof import("../instance")>();
  return { instance: { ...instance, rooms: { ...instance.rooms, online: "invite_only" } } };
});

const vigil = {
  id: "lantern-vigil",
  pack: "lantern",
  title: "setup-vigil",
  narrator: "needed",
  modifiers: [],
  states: [],
  teams: [],
  complex: false,
  table: "circle",
  rating: "everyone",
  contains: [],
};

const lobby = {
  you: 1,
  narrator: { id: 0, name: "Nia", connected: true },
  players: [{ id: 1, name: "Ana", connected: true }],
  least: 2,
  most: 2,
  game: "lantern-vigil",
  pack: "sha256:vigil",
  audience: "mixed",
};

let online = false;
beforeEach(() => {
  localStorage.clear();
  FakeSocket.all = [];
  vi.stubGlobal("WebSocket", FakeSocket);
  vi.stubGlobal("fetch", (path: string) =>
    path === "/api/packs/sha256%3Avigil/words" && online
      ? Promise.resolve(Response.json({ games: [vigil], text: { en: "setup-vigil = Vigil" } }))
      : Promise.reject(new TypeError("offline")),
  );
});
afterEach(() => vi.unstubAllGlobals());

it("holds a room back until its game can be worded, and can be asked to try again", async () => {
  online = false;
  rememberRoom({ room: "abc", key: "k", name: "Ana" });
  const { container } = await renderAt("/online/abc");
  act(() => {
    latest().open();
    latest().say({ lobby });
  });
  expect(
    await screen.findByRole("heading", { name: "This game's words didn't arrive" }),
  ).toBeVisible();
  // Not as Folk Werewolf, which is what an unknown game's words fall back to.
  expect(screen.queryByText(/Werewolf/)).toBeNull();
  expect(await axeViolations(container)).toEqual([]);

  online = true;
  await userEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByText(/^The game: .*Vigil/)).toBeVisible();
  // The button they pressed is gone, so they're taken to the lobby's heading.
  expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
  expect(screen.getByRole("link", { name: /^Report .*Vigil/ })).toHaveAttribute(
    "href",
    "/report?pack=sha256%3Avigil",
  );

  // Its pack is taken down while they wait.
  act(() => latest().say({ lobby: { ...lobby, pack: undefined, least: 1, most: 0 } }));
  expect(await screen.findByRole("alert")).toHaveTextContent(/has been removed/);
  expect(screen.queryByText(/^The game:/)).toBeNull();
  expect(screen.queryByText(/This game takes/)).toBeNull();
  expect(await axeViolations(container)).toEqual([]);
});

it("tells whoever runs the games what a new version changes, and lets them choose it", async () => {
  online = true;
  rememberRoom({ room: "abc", key: "k", name: "Nia" });
  const { container } = await renderAt("/online/abc");
  const newer = {
    pack: "sha256:next",
    from: "1.0.0",
    to: "2.0.0",
    changes: [{ what: "removed", named: "setup-vigil" }, { what: "rules" }],
  };
  act(() => {
    latest().open();
    latest().say({ lobby: { ...lobby, you: 0, newer } });
  });
  const offer = await screen.findByRole("region", { name: "There's a new version of this game" });
  expect(offer).toHaveTextContent(
    "This room plays version 1.0.0. Version 2.0.0 plays differently:",
  );
  expect(offer).toHaveTextContent("Vigil is gone.");
  expect(offer).toHaveTextContent("Some of the rules for the whole game have changed.");
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "Play version 2.0.0 from now on" }));
  expect(latest().sent.at(-1)).toEqual({ "play-version": { pack: "sha256:next" } });
});
