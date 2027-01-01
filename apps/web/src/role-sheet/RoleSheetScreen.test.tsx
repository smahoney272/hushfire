import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { describe, expect, it, vi } from "vitest";
import { registerWords } from "../game/library";
import { lantern, lanternGame } from "../test/lantern";
import { renderInApp } from "../test/render";
import { leftOutInSearch, sheetAddress, sheetPath } from "./links";
import { QrCode } from "./QrCode";
import { RoleSheetScreen } from "./RoleSheetScreen";

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../packages/engine/pkg/board_bg.wasm"),
);
const load = () => loadEngine(bytes);

async function noViolations() {
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join()}`)).toEqual(
    [],
  );
}

async function open(game: string) {
  const view = renderInApp(<RoleSheetScreen game={game} load={load} />);
  await screen.findByRole("heading", { level: 2, name: "Roles" });
  return view;
}

const items = (list: HTMLElement) =>
  within(list)
    .getAllByRole("listitem")
    .map((item) => item.textContent);

describe("the role sheet", () => {
  it("lists every role by team, with what each does", async () => {
    await open("werewolf");
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Role sheet: Folk Werewolf");
    const village = screen.getByRole("region", { name: "The village" });
    expect(
      within(village)
        .getAllByRole("listitem")
        .flatMap((li) => li.querySelector("strong")?.textContent ?? []),
    ).toEqual(["Villager", "Seer", "Protector", "Hunter"]);
    expect(within(village).getByText(/learn whether they run with the village/)).toBeTruthy();
    expect(screen.getByRole("region", { name: "The werewolves" })).toBeTruthy();
    expect(screen.getByText(/doesn't show which roles are in play/)).toBeTruthy();
    await noViolations();
  });

  it("says exactly what a role does, a tap away", async () => {
    await open("werewolf");
    const show = screen.getByText(
      (_, element) =>
        element?.tagName === "SUMMARY" && element.textContent === "Exact rules: Protector",
    );
    const rules = show.closest("details");
    expect(rules?.open).toBe(false);
    await userEvent.click(show);
    expect(rules?.open).toBe(true);
    expect(items(rules ?? document.body)).toEqual([
      "You can use this. When: night.",
      "You must choose 1 from all players. Call the choice A.",
      "This counts as visiting A.",
      'Put the marker "protected" on A until the night ends.',
    ]);
    await noViolations();
  });

  it("turns into cards to cut out, as many of each as are asked for", async () => {
    await open("werewolf");
    await userEvent.click(screen.getByRole("checkbox", { name: /^Role cards to cut out/ }));
    expect(screen.queryByRole("heading", { name: "Night order" })).toBeNull();
    const cards = () =>
      within(screen.getByRole("region", { name: "Role cards" }))
        .getAllByRole("listitem")
        .map((card) => card.querySelector("strong")?.textContent);
    expect(cards()).toEqual(["Villager", "Seer", "Protector", "Hunter", "Werewolf"]);
    await noViolations();
    const count = (role: string) => screen.getByRole("spinbutton", { name: role });
    await userEvent.type(count("Villager"), "{Backspace}3");
    await userEvent.type(count("Hunter"), "{Backspace}");
    expect(cards()).toEqual(["Villager", "Villager", "Villager", "Seer", "Protector", "Werewolf"]);
    await userEvent.type(count("Seer"), "99");
    expect(cards().filter((name) => name === "Seer")).toHaveLength(20);
  });

  it("lists a setup's drop-in roles apart from those it deals", async () => {
    // No catalog game has drop-in roles yet, so Low Tide's sheet is given one.
    const withDropIn = async () => {
      const engine = await load();
      return {
        ...engine,
        sheet: (game: string) => ({ ...engine.sheet(game), dropIns: ["compass-woman"] }),
      };
    };
    renderInApp(<RoleSheetScreen game="low-tide" load={withDropIn} />);
    const later = await screen.findByRole("region", { name: "For players who join later" });
    expect(
      within(later)
        .getAllByRole("listitem")
        .map((li) => li.querySelector("strong")?.textContent),
    ).toEqual(["Compass-woman"]);
    const dealt = screen.getAllByRole("region").filter((region) => region !== later);
    for (const region of dealt) {
      if (region.contains(later)) continue;
      expect(within(region).queryByText("Compass-woman", { selector: "strong" })).toBeNull();
    }
    await noViolations();
  });

  it("shows the night order for the first night and the nights after", async () => {
    await open("low-tide");
    const first = within(screen.getByRole("region", { name: "The first night" })).getByRole("list");
    expect(items(first)).toEqual([
      "Mire-brewer",
      "Netmender",
      "Eelcatcher",
      "Reed-reader",
      "Lanternkeeper",
      "Hanger-on",
      "Glimmer-eye",
    ]);
    const later = within(screen.getByRole("region", { name: "Every night after" })).getByRole(
      "list",
    );
    expect(items(later)).toContain("Wardwife");
    expect(items(later)).not.toContain("Netmender");
    expect(screen.getByRole("region", { name: "Wardens" })).toBeTruthy();
  });

  it("shows the rules a script shows everyone, and none where it has none", async () => {
    await open("long-night");
    const rules = screen.getByRole("region", { name: "Rules for this game" });
    const shown = [...rules.querySelectorAll(".role-sheet__rules > li")];
    expect(shown.map((rule) => rule.firstChild?.textContent)).toEqual([
      "Once the Understudy holds the Name-caller's abilities, the first player it nominates is its first word, whatever the day.",
      "If the Understudy's first word is executed the same day it's nominated, the wisp kills nobody that night.",
      "When the Feverling dies, the Narrator may give the Powder-keg's ability to a living thrall before the next dawn.",
    ]);
    await noViolations();
    cleanup();
    await open("low-tide");
    expect(screen.queryByRole("region", { name: "Rules for this game" })).toBeNull();
  });

  it("lists the rule changes a game can be played with, and none where it has none", async () => {
    await open("werewolf");
    const section = screen.getByRole("region", {
      name: "Rule changes this game can be played with",
    });
    const changes = within(section).getAllByRole("listitem");
    expect(changes.map((li) => li.querySelector("strong")?.textContent)).toEqual([
      "Clear majority",
      "Secret ballots",
      "Steady nights",
      "Teams only",
    ]);
    expect(section).toHaveTextContent(/takes more than half of the living players/);
    await noViolations();
    cleanup();
    await open("low-tide");
    expect(screen.queryByRole("region", { name: /^Rule changes/ })).toBeNull();
  });

  it("adds what each role is asked for the Narrator's copy, and prints large on request", async () => {
    const { container } = await open("werewolf");
    expect(screen.queryByText(/Seer is asked/)).toBeNull();
    await userEvent.click(screen.getByRole("checkbox", { name: /Narrator's copy/ }));
    expect(screen.getAllByText("Seer is asked: Choose someone to check")).toHaveLength(2);
    await userEvent.click(screen.getByRole("checkbox", { name: "Large print" }));
    expect(container.querySelector(".role-sheet--large")).not.toBeNull();
    const print = vi.spyOn(window, "print").mockImplementation(() => undefined);
    await userEvent.click(screen.getByRole("button", { name: "Print or save as PDF" }));
    expect(print).toHaveBeenCalledOnce();
    await noViolations();
  });

  it("can be used by keyboard alone", async () => {
    await open("werewolf");
    await userEvent.tab();
    expect(document.activeElement).toBe(screen.getByRole("checkbox", { name: "Large print" }));
    await userEvent.keyboard(" ");
    expect(screen.getByRole<HTMLInputElement>("checkbox", { name: "Large print" }).checked).toBe(
      true,
    );
    await userEvent.tab();
    expect(document.activeElement).toBe(screen.getByRole("checkbox", { name: /Narrator's copy/ }));
    await userEvent.tab();
    expect(screen.getByRole("checkbox", { name: /^Role cards to cut out/ })).toHaveFocus();
    await userEvent.tab();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: /Print/ }));
  });

  it("shows the pictures of a pack that has some, on the sheet and the tokens", async () => {
    const engine = await load();
    const { fingerprint, document } = lantern(engine);
    const words = engine.add(fingerprint, document);
    const text = { ...words.text, en: `${words.text.en}\nart-eye = An open eye\n` };
    const pictured = { ...words, text, pictures: { seer: "eye.svg" } };
    registerWords(fingerprint, pictured);
    renderInApp(
      <RoleSheetScreen
        game={lanternGame}
        load={() => Promise.resolve({ ...engine, add: () => pictured })}
      />,
    );
    const eye = await screen.findByRole("img", { name: "An open eye" });
    expect(eye).toHaveAttribute("src", `/api/packs/${encodeURIComponent(fingerprint)}/art/eye.svg`);
    await noViolations();
    await userEvent.click(screen.getByRole("checkbox", { name: /cards to cut out/i }));
    const token = screen.getByRole("img", { name: "An open eye" });
    expect(token.closest("li")).toHaveTextContent("Seer");
    // One that can't be fetched has its initials instead, which its name is beside.
    fireEvent.error(token);
    expect(screen.queryByRole("img")).toBeNull();
    const seers = screen.getAllByRole("listitem").filter((li) => /^S.*Seer/.test(li.textContent));
    expect(seers[0]?.querySelector("svg[aria-hidden]")).not.toBeNull();
  });

  it("says so for a game it doesn't know", async () => {
    renderInApp(<RoleSheetScreen game="chess" load={load} />);
    expect((await screen.findByRole("alert")).textContent).toBe(
      "There's no game here with that name.",
    );
  });
});

describe("the role sheet's QR code", () => {
  it("is labelled with the address it holds", () => {
    const address = sheetAddress("werewolf", [], "https://lantern.example");
    expect(address).toBe("https://lantern.example/roles/werewolf");
    expect(sheetPath("low tide")).toBe("/roles/low%20tide");
    renderInApp(<QrCode value={address} label={`Code for ${address}`} />);
    const code = screen.getByRole("img", { name: `Code for ${address}` });
    expect(code.querySelector("path")?.getAttribute("d")).toMatch(/^M\d+ \d+h1v1h-1z/);
  });
});

describe("the sheet of a changed setup", () => {
  it("has only the roles that can be dealt, and says so", async () => {
    renderInApp(<RoleSheetScreen game="werewolf" without="seer,hunter" load={load} />);
    const village = await screen.findByRole("region", { name: "The village" });
    expect(within(village).getByText("Protector")).toBeVisible();
    expect(screen.queryByText("Seer")).toBeNull();
    expect(screen.getByText(/have been left out/)).toBeVisible();
    // Nobody is woken at a time only a missing role would be.
    await userEvent.click(screen.getByRole("checkbox", { name: /night/i }));
    expect(screen.queryByText("Seer")).toBeNull();
    await noViolations();
  });

  it("is where its link says", () => {
    expect(sheetPath("werewolf", ["seer", "hunter"])).toBe("/roles/werewolf?without=seer,hunter");
    expect(leftOutInSearch({ without: "seer,hunter" })).toEqual({ without: "seer,hunter" });
    expect(leftOutInSearch({ without: ["seer"], other: 1 })).toEqual({});
  });
});
