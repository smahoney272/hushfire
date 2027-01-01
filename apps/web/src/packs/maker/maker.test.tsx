import type { PackWords } from "@hushfire/engine/games";
import { axeViolations } from "@hushfire/ui/testing";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { instance } from "../../instance";
import { renderAt } from "../../test/render";
import type { NewRole, Recipe, RecipeProblem, Rule } from "../generated/maker";
import type { PackReport } from "../generated/protocol";
import { couldAdd } from "./abilities";
import { draftsKey, newRole, readDrafts } from "./drafts";
import { onlysFor, thensFor, withWhen } from "./rules";

const words: PackWords = { games: [], text: { en: "pack-name = River Night" } };
const report: PackReport = {
  pack: {
    id: "made-1",
    version: "1.0.0",
    fingerprint: "sha256:river",
    licence: "CC-BY-4.0",
    adapted: null,
    rating: "everyone",
    contains: ["death"],
    games: [],
    scripts: [],
  },
  words,
  installed: null,
  problems: [],
  pictures: [],
  waits: false,
  trusted: false,
  refused: null,
};
const bases = [
  { game: "werewolf", teams: ["village", "werewolves"] },
  { game: "mafia-small-town", teams: ["town", "mafia"] },
];

/** A space with some packs, on a server that makes one or says what's wrong with the recipe. */
function server({ installed = [], wrong }: { installed?: unknown[]; wrong?: RecipeProblem } = {}) {
  const recipes: Recipe[] = [];
  const added: string[] = [];
  vi.stubGlobal("fetch", async (path: string, { method = "GET", body }: RequestInit = {}) => {
    await Promise.resolve();
    if (path === "/api/packs/make") {
      if (method === "GET") return Response.json(bases);
      recipes.push(JSON.parse(body as string) as Recipe);
      return wrong ? Response.json(wrong, { status: 422 }) : new Response("zip");
    }
    if (!path.startsWith("/api/spaces/s1/packs"))
      return Response.json({ reason: "signed-out" }, { status: 401 });
    if (method === "GET") return Response.json(installed);
    if (path.endsWith("/check")) return Response.json(report);
    added.push(path);
    return new Response(null, { status: 204 });
  });
  return { recipes, added };
}

const open = async () => {
  const view = await renderAt("/spaces/s1/packs/make");
  await screen.findByLabelText("What to call the pack");
  return view;
};
const press = async (name: string) => userEvent.click(await screen.findByRole("button", { name }));
const add = (thing: string) =>
  userEvent.selectOptions(screen.getByLabelText("Add something it can do"), thing);

const { accounts } = structuredClone(instance);
beforeEach(() => {
  instance.accounts = { ...accounts, methods: ["passkey"] };
  vi.stubGlobal("URL", Object.assign(URL, { createObjectURL: () => "blob:river" }));
  URL.revokeObjectURL = () => {};
});
afterEach(() => {
  instance.accounts = accounts;
  vi.unstubAllGlobals();
});

it("makes a role from what's chosen, and adds the pack to the space", async () => {
  const { recipes, added } = server({ installed: [] });
  const { container } = await open();
  await userEvent.type(screen.getByLabelText("What to call the pack"), "River Night");
  await userEvent.type(screen.getByLabelText("Role's name"), "Ferryman");
  await add("Learn someone's role");
  expect(screen.getByText(/^Each night, choose another player and learn their role/)).toBeVisible();
  // It does one thing at night, so no other is offered.
  const more = within(screen.getByLabelText("Add something it can do"));
  expect(more.queryByRole("option", { name: "Kill someone at night" })).toBeNull();
  await add("Have a different vote");
  await userEvent.click(screen.getByRole("checkbox", { name: "Once a game only" }));
  await press("Fill the card in for me");
  const card =
    "Once a game, at night, choose another player and learn their role. Its vote counts twice.";
  expect(screen.getByLabelText("Words on its card")).toHaveValue(card);
  expect(await axeViolations(container)).toEqual([]);

  await press("Make the pack");
  expect(await screen.findByRole("heading", { name: "River Night" })).toHaveFocus();
  const role: Partial<NewRole> = {
    name: "Ferryman",
    team: "village",
    asks: "Choose someone to check",
    card,
    abilities: [
      { is: "learn-role", once: true },
      { is: "votes", count: "two" },
    ],
  };
  expect(recipes).toEqual([
    expect.objectContaining({ name: "River Night", base: "werewolf", release: 1 }),
  ]);
  expect(recipes[0]?.roles).toEqual([expect.objectContaining(role)]);
  expect(screen.getByRole("link", { name: "Download the pack's files" })).toHaveAttribute(
    "href",
    "blob:river",
  );
  expect(await axeViolations(container)).toEqual([]);
  await userEvent.click(screen.getByRole("checkbox", { name: /I've looked at this pack/ }));
  await press("Add River Night");
  expect(await screen.findByText(/^River Night is added/)).toHaveFocus();
  expect(added).toEqual(["/api/spaces/s1/packs/sha256%3Ariver"]);
});

it("carries on with what was started, as the next release of what's been added", async () => {
  const draft: Recipe = {
    id: "made-1",
    name: "River Night",
    base: "werewolf",
    release: 1,
    rating: "teen",
    roles: [
      {
        ...newRole("werewolves"),
        name: "Eel seller",
        card: "Slippery.",
        abilities: [{ is: "seems", team: "village" }],
      },
    ],
  };
  localStorage.setItem(draftsKey, JSON.stringify([draft, { id: 3 }]));
  const { recipes } = server({ installed: [report.pack] });
  await open();
  expect(screen.getByLabelText("Role's name")).toHaveValue("Eel seller");
  // Another game's teams aren't this one's.
  await userEvent.selectOptions(screen.getByLabelText("Game to add them to"), "mafia-small-town");
  await press("Make the pack");
  await screen.findByRole("heading", { name: "River Night" });
  expect(recipes[0]).toMatchObject({ id: "made-1", release: 2, base: "mafia-small-town" });
  expect(recipes[0]?.roles[0]).toMatchObject({
    team: "town",
    abilities: [{ is: "seems", team: "town" }],
  });

  await press("Delete River Night from this device");
  expect(readDrafts()).toHaveLength(1);
  await press("Yes, delete River Night");
  expect(readDrafts()).toEqual([]);
  expect(screen.getByLabelText("What to call the pack")).toHaveValue("");
});

it("says which role is why a pack can't be made", async () => {
  server({ wrong: { why: "bad-words", role: 1 } });
  await open();
  await userEvent.type(screen.getByLabelText("Role's name"), "Ferryman");
  await press("Add another role");
  const second = screen.getByRole("region", { name: "A role with no name yet" });
  await userEvent.type(within(second).getByLabelText("Role's name"), "Eel seller");
  await press("Make the pack");
  expect(await screen.findByRole("alert")).toHaveTextContent(/^Eel seller needs words/);
  await press("Remove Eel seller");
  expect(screen.queryByRole("region", { name: "Eel seller" })).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

it("offers a role nothing twice, and nothing past three", () => {
  const role = newRole("village");
  expect(couldAdd(role)).toHaveLength(11);
  const counting: NewRole = { ...role, abilities: [{ is: "count-neighbours", team: "village" }] };
  expect(couldAdd(counting)).toEqual(["tough", "seems", "votes", "missed", "rule"]);
  const full: NewRole = {
    ...role,
    abilities: [...counting.abilities, { is: "missed" }, { is: "tough", once: true }],
  };
  expect(couldAdd(full)).toEqual([]);
});

it("builds a rule from lists, and offers only what goes together", async () => {
  const { recipes } = server();
  const { container } = await open();
  await userEvent.type(screen.getByLabelText("What to call the pack"), "River Night");
  await userEvent.type(screen.getByLabelText("Role's name"), "Ferryman");
  await add("Follow a rule: when something happens, something else does");
  expect(screen.getByText("When you're voted out, your side wins.")).toBeVisible();
  const choose = (list: string, option: string) =>
    userEvent.selectOptions(screen.getByLabelText(list), option);
  const offered = (list: string) =>
    within(screen.getByLabelText(list))
      .getAllByRole("option")
      .map((option) => option.textContent);
  // The dead learn nothing.
  expect(offered("Then")).toEqual([
    "The nearest living players die, one each side",
    "Their side wins",
    "Their side loses",
  ]);

  await choose("When", "Anyone else dies");
  await choose("Only if", "Whoever died was on a side");
  await choose("And only if", "So many players or fewer are living");
  await choose("How many", "6");
  await choose("Then", "They learn the role of whoever died");
  expect(screen.getByLabelText("Then")).toHaveAccessibleDescription(/keep the roles of the dead/);
  await userEvent.click(screen.getByRole("checkbox", { name: "Once a game only" }));
  expect(await axeViolations(container)).toEqual([]);
  await press("Fill the card in for me");
  expect(screen.getByLabelText("Words on its card")).toHaveValue(
    "When anyone else is voted out, if their side was “The village” and 6 or fewer players are living, you learn their role. This happens once a game.",
  );

  // Another game's sides aren't this one's.
  await choose("Game to add them to", "mafia-small-town");
  await press("Make the pack");
  await screen.findByRole("heading", { name: "River Night" });
  expect(recipes[0]?.roles[0]?.abilities).toEqual([
    {
      is: "rule",
      when: { is: "dies", who: "other", how: "voted-out" },
      only: [
        { is: "side", team: "town" },
        { is: "at-most", living: 6 },
      ],
      then: { is: "learn-role" },
      once: true,
    },
  ]);
});

it("lets only one thing a role does be at night, rules too", async () => {
  server();
  await open();
  await add("Follow a rule: when something happens, something else does");
  await userEvent.selectOptions(screen.getByLabelText("When"), "Night falls");
  expect(
    within(screen.getByLabelText("Add something it can do")).queryByRole("option", {
      name: "Kill someone at night",
    }),
  ).toBeNull();
  await add("Follow a rule: when something happens, something else does");
  const [, second] = screen.getAllByLabelText("When");
  expect(within(second!).queryByRole("option", { name: "Night falls" })).toBeNull();
});

it("drops the parts of a rule that no longer go with what sets it off", () => {
  const rule: Rule = {
    when: { is: "dies", who: "other", how: "killed" },
    only: [
      { is: "side", team: "village" },
      { is: "at-least", living: 4 },
    ],
    then: { is: "learn-role" },
    once: false,
  };
  const night = withWhen(rule, "night");
  expect(night).toMatchObject({ only: [{ is: "at-least", living: 4 }], then: { is: "win" } });
  // As the server's `Rule::is_sound` has it.
  expect(onlysFor(night.when)).toEqual(["at-most", "at-least"]);
  const any = ["count", "join", "kill-neighbours", "lose", "vision", "win"];
  const thens = (kind: Parameters<typeof withWhen>[1]) =>
    thensFor(withWhen(rule, kind).when).toSorted();
  expect(thens("night")).toEqual([...any, "guard"].toSorted());
  expect(thens("left")).toEqual(any);
  expect(thens("dies-other")).toEqual([...any, "learn-role"].toSorted());
  expect(thens("dies-neighbour")).toEqual(thens("dies-other"));
  expect(thens("dies-me")).toEqual(["kill-neighbours", "lose", "win"]);
});
