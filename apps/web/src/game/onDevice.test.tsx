import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { axeViolations } from "@hushfire/ui/testing";
import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { InPersonScreen } from "../in-person/InPersonScreen";
import { instance } from "../instance";
import { RoleSheetScreen } from "../role-sheet/RoleSheetScreen";
import { fakeCaches, lantern, lanternGame } from "../test/lantern";
import { renderInApp } from "../test/render";
import { addPacks } from "./onDevice";
import { keepPacks, mostKept, takePack } from "./shelf";

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../packages/engine/pkg/board_bg.wasm"),
);
/** A new engine each time, as after the app is opened again. */
const load = () => loadEngine(bytes);
const pack = lantern(await load());

/** An instance that offers the pack's game. `online: false` is a device with no connection. */
function serve({ online = true, document = pack.document } = {}) {
  const asked = vi.fn((path: string) => {
    if (!online) return Promise.reject(new TypeError("offline"));
    if (path === "/api/instance") {
      const { rooms, safety } = instance;
      const content = {
        ...instance.content,
        enabled_games: ["werewolf", lanternGame],
        packs: [pack.fingerprint],
      };
      return Promise.resolve(Response.json({ rooms, safety, content }));
    }
    return Promise.resolve(
      path === `/api/packs/${encodeURIComponent(pack.fingerprint)}`
        ? new Response(document)
        : new Response("", { status: 404 }),
    );
  });
  vi.stubGlobal("fetch", asked);
  return asked;
}

let kept: Map<string, string>;
beforeEach(() => {
  localStorage.clear();
  const device = fakeCaches();
  ({ kept } = device);
  vi.stubGlobal("caches", device.caches);
});
afterEach(() => vi.unstubAllGlobals());

const choice = () => screen.findByRole("option", { name: "Village green" });

describe("games from fetched packs on this device", () => {
  it("offers one in person, keeps it, and starts it again with no connection", async () => {
    serve();
    renderInApp(<InPersonScreen load={load} />);
    await choice();
    await waitFor(() => expect([...kept.values()]).toEqual([pack.document]));
    cleanup();

    serve({ online: false });
    const { container } = renderInApp(<InPersonScreen load={load} />);
    await choice();
    await userEvent.selectOptions(screen.getByRole("combobox"), "Village green");
    expect(screen.queryByText(/aren't on this device yet/)).toBeNull();
    const names = screen.getByLabelText("Who's playing?");
    await userEvent.type(names, "Ana\nBen\nCai\nDee\nEli");
    await userEvent.click(screen.getByRole("button", { name: "Start the game" }));
    expect(await screen.findByRole("region", { name: "Players" })).toBeTruthy();
    expect(await axeViolations(container)).toEqual([]);
  });

  it("says when some aren't here yet, and still offers the rest", async () => {
    serve();
    renderInApp(<InPersonScreen load={load} />);
    await choice();
    cleanup();
    kept.clear();
    serve({ online: false });
    renderInApp(<InPersonScreen load={load} />);
    expect(await screen.findByText(/Some games here aren't on this device yet/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Start the game" })).toBeTruthy();
    expect(screen.queryByRole("option", { name: "Village green" })).toBeNull();
  });

  it("shows one's role sheet, in its own words", async () => {
    serve();
    renderInApp(<RoleSheetScreen game={lanternGame} load={load} />);
    expect(await screen.findByRole("heading", { level: 2, name: "Roles" })).toBeTruthy();
    expect(screen.getAllByText("Seer").length).toBeGreaterThan(0);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Village green");
  });

  it("doesn't play a document that isn't the pack, and doesn't keep it", async () => {
    serve({ document: pack.document.replace("Seer", "Liar") });
    await keepPacks([pack.fingerprint]);
    expect(kept.size).toBe(1);
    const engine = await load();
    expect(await addPacks(engine, [pack.fingerprint])).toBe(false);
    expect(engine.games([lanternGame])).toEqual([expect.objectContaining({ id: "werewolf" })]);
    expect(kept.size).toBe(0);
  });

  it("keeps only the packs in use, up to a limit", async () => {
    const big = "x".repeat(mostKept / 2);
    vi.stubGlobal("fetch", (path: string) =>
      Promise.resolve(new Response(path.includes("small") ? "small" : big)),
    );
    await keepPacks(["small-old"]);
    await keepPacks(["first", "second", "third"]);
    expect([...kept.keys()]).toEqual(["/api/packs/first", "/api/packs/second"]);
    // The one there's no room for is still there to play while there's a connection.
    expect(await takePack("third")).toBe(big);
  });
});
