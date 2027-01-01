import type { PackWords } from "@hushfire/engine/games";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { factsOf, putInUse, usePacks } from "./library";
import { createWording, gameTitle, offeredGames } from "./wording";

const words = (keepers: string): PackWords => ({
  games: [
    {
      id: "lantern-vigil",
      pack: "lantern",
      title: "setup-vigil",
      narrator: "needed",
      modifiers: [],
      states: [],
      teams: ["keepers", "shades"],
      complex: false,
      table: "row",
      rating: "everyone",
      contains: [],
    },
  ],
  text: { en: `setup-vigil = Vigil\nteam-keepers = ${keepers}` },
});

/** Answers with each pack given, and `404` for any other. */
function serve(packs: Record<string, unknown>) {
  const asked = vi.fn((path: string) => {
    const found = packs[decodeURIComponent(path.split("/")[3] ?? "")];
    return Promise.resolve(found ? Response.json(found) : new Response("", { status: 404 }));
  });
  vi.stubGlobal("fetch", asked);
  return asked;
}

const keepers = () => createWording(() => "", "lantern-vigil").name("team", "keepers");

function Room({ pack }: { pack: string }) {
  const { at, retry } = usePacks([pack]);
  return at === "ready" ? <p>{keepers()}</p> : <button onClick={retry}>{at}</button>;
}

afterEach(() => vi.unstubAllGlobals());

it("doesn't know a game until its pack is fetched, and then words it and lays it out", async () => {
  serve({ "sha256:known": words("Keepers") });
  expect(factsOf("lantern-vigil")).toBeUndefined();
  expect(offeredGames(["lantern-vigil"])).toEqual(["werewolf"]);
  // Not by another game's name.
  expect(gameTitle("lantern-vigil")).toBe("lantern vigil");

  expect(await putInUse("sha256:known")).toBe(true);
  expect(factsOf("lantern-vigil")).toMatchObject({ table: "row", teams: ["keepers", "shades"] });
  expect(offeredGames(["werewolf", "lantern-vigil"])).toEqual(["werewolf", "lantern-vigil"]);
  expect(gameTitle("lantern-vigil")).toBe("Vigil");
  expect(keepers()).toBe("Keepers");
});

it("words a room with the version it plays, fetching each once", async () => {
  const asked = serve({ "sha256:old": words("Old ones"), "sha256:new": words("New ones") });
  const { rerender } = render(<Room pack="sha256:old" />);
  expect(screen.getByRole("button")).toHaveTextContent("fetching");
  expect(await screen.findByText("Old ones")).toBeVisible();
  rerender(<Room pack="sha256:new" />);
  // Never the new version's room in the old version's words.
  expect(screen.queryByText("Old ones")).toBeNull();
  expect(await screen.findByText("New ones")).toBeVisible();
  rerender(<Room pack="sha256:old" />);
  expect(await screen.findByText("Old ones")).toBeVisible();
  expect(asked).toHaveBeenCalledTimes(2);
});

it("says when a pack can't be fetched, and tries again", async () => {
  serve({});
  render(<Room pack="sha256:late" />);
  const again = await screen.findByRole("button", { name: "failed" });
  serve({ "sha256:late": words("Late ones") });
  await act(() => userEvent.click(again));
  expect(await screen.findByText("Late ones")).toBeVisible();
});

it("takes nothing from an answer that isn't a pack's words", async () => {
  serve({ "sha256:portal": { sign: "in to the wifi" } });
  expect(await putInUse("sha256:portal")).toBe(false);
});
