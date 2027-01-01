import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadEngine } from "@hushfire/engine/board";
import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderInApp } from "../test/render";
import { InPersonScreen } from "./InPersonScreen";
import { gameKey } from "./storage";

const bytes = readFileSync(
  resolve(import.meta.dirname, "../../../../packages/engine/pkg/board_bg.wasm"),
);
const load = () => loadEngine(bytes);
const players = ["Ana", "Ben", "Cai", "Dee", "Eli"];
const roles = ["Werewolf", "Seer", "Protector", "Hunter", "Villager"];

/** Not the same words in the list of steps to go back to. */
const inTheStory = { ignore: "option" };
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const press = (name: string | RegExp) => userEvent.click(button(name));

/** Their row in the list of players. */
const player = (name: string) =>
  within(screen.getByRole("region", { name: "Players" })).getByRole("button", {
    name: new RegExp(`^${name}`),
  });

async function noViolations() {
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join()}`)).toEqual(
    [],
  );
}

async function start() {
  const view = renderInApp(<InPersonScreen load={load} />);
  await userEvent.type(await screen.findByLabelText("Who's playing?"), players.join("\n"));
  await press("Start the game");
  return view;
}

/** Gives Ana the werewolf, Ben the seer, Cai the protector, Dee the hunter and Eli a villager. */
async function deal() {
  await userEvent.click(screen.getByText("Choose roles by hand"));
  for (const [i, name] of players.entries()) {
    const ask = within(screen.getByRole("group", { name: `Choose ${name}'s role` }));
    await userEvent.click(ask.getByRole("button", { name: roles[i] ?? "" }));
    await userEvent.click(ask.getByRole("button", { name: "Confirm" }));
  }
  await press("Show everyone their role");
}

/** Answers the open prompt by picking someone. */
async function pick(name: string) {
  const ask = within(screen.getByRole("group", { name: /^Choose|^Who should/ }));
  await userEvent.click(ask.getByRole("button", { name }));
  await userEvent.click(ask.getByRole("button", { name: "Confirm" }));
}

afterEach(() => vi.useRealTimers());

describe("the in-person board", () => {
  it("says what's wrong with the names before starting", async () => {
    renderInApp(<InPersonScreen load={load} />);
    const names = await screen.findByLabelText("Who's playing?");
    await userEvent.type(names, "Ana\nBen");
    expect(screen.getByText("2 players")).toBeVisible();
    await press("Start the game");
    expect(screen.getByRole("alert")).toHaveTextContent("at least 5 players");
    await userEvent.type(names, "\nCai\nAna\nEli");
    expect(screen.getByRole("alert")).toHaveTextContent("Two players are called Ana");
    await noViolations();
  });

  it("starts a game with the rule changes chosen for it, and lists them", async () => {
    const view = renderInApp(<InPersonScreen load={load} />);
    await userEvent.click(await screen.findByRole("checkbox", { name: "Teams only" }));
    await noViolations();
    await userEvent.type(screen.getByLabelText("Who's playing?"), players.join("\n"));
    await press("Start the game");
    const playing = view.container.querySelector<HTMLElement>("[data-part=modifiers]");
    expect(playing).toHaveTextContent("Rule changes in this game");
    expect(playing).toHaveTextContent("Teams only");
    expect(playing).not.toHaveTextContent("Secret ballots");
    await noViolations();
  });

  it("plays a whole game, and everyone sees only their own card", async () => {
    await start();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Setting up");
    await noViolations();
    await deal();

    // Passing the device round: each card is covered until its player opens it.
    await press("Pass this device round");
    for (const [i, name] of players.entries()) {
      const card = within(screen.getByRole("dialog"));
      expect(card.getByRole("heading")).toHaveTextContent(`For ${name}`);
      expect(card.queryByText(/You are the/)).toBeNull();
      if (i === 0) await noViolations();
      await userEvent.click(card.getByRole("button", { name: "Show it" }));
      expect(card.getByText(`You are the ${roles[i]}.`)).toBeVisible();
      for (const other of players.filter((p) => p !== name)) {
        expect(screen.getByRole("dialog")).not.toHaveTextContent(other);
      }
      await userEvent.click(card.getByRole("button", { name: "Got it, hide it" }));
    }
    expect(screen.queryByRole("dialog")).toBeNull();

    // The night, one step at a time. Nobody's decoy prompt is shown.
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Night");
    expect(screen.getByText("Call the Protector, and wake Cai.")).toBeVisible();
    expect(screen.queryByText(/Nothing for you to do/)).toBeNull();
    await pick("Ben");
    await noViolations();
    await press("Send them back to sleep");
    await pick("Eli");
    await press("Send them back to sleep");
    await pick("Ana");
    await press(/Send them back to sleep|End the night/);

    // Eli died, and the table hears it.
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Discussion");
    expect(screen.getByText("Eli is dead.")).toBeVisible();
    expect(screen.getByRole("timer")).toHaveTextContent(/^(5:00|4:59)$/);
    await press(/End the discussion/);

    // Going round to count the vote moves on by itself.
    for (const voter of ["Ana", "Ben", "Cai", "Dee"]) {
      expect(screen.getByText(`For ${voter}`)).toBeVisible();
      await pick(voter === "Ana" ? "Ben" : "Ana");
      if (voter === "Ana") await noViolations();
    }
    if (screen.queryByRole("button", { name: "Close the vote" })) await press("Close the vote");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("The village won.");
    await noViolations();

    await press("Play again");
    expect(screen.getByLabelText("Who's playing?")).toHaveValue(players.join("\n"));
    expect(localStorage.getItem(gameKey)).toBeNull();
  }, 30_000);

  it("carries on where it was after a restart", async () => {
    const { unmount } = await start();
    await deal();
    unmount();
    renderInApp(<InPersonScreen load={load} />);
    expect(await screen.findByText(/Still to see their roles: Ana, Ben/)).toBeVisible();
    expect(player("Dee")).toHaveTextContent("Hunter · Alive");
  });

  it("keeps the Narrator's notes on this device, and only for 30 days", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    const { unmount } = await start();
    await userEvent.click(screen.getByText("Notes"));
    const box = screen.getByRole("textbox", { name: "Write a note" });
    await userEvent.type(box, "Dee hesitated");
    await userEvent.click(
      within(box.closest<HTMLElement>("[data-label=note]") ?? document.body).getByRole("button", {
        name: "Confirm",
      }),
    );
    const story = within(screen.getByRole("region", { name: /story/i }));
    expect(story.getByText("Note: Dee hesitated")).toBeVisible();
    // A new note starts empty.
    expect(screen.getByRole("textbox", { name: "Write a note" })).toHaveValue("");
    await noViolations();

    unmount();
    const { unmount: again } = renderInApp(<InPersonScreen load={load} />);
    expect(await screen.findByText("Note: Dee hesitated")).toBeVisible();
    again();

    vi.setSystemTime(Date.now() + 31 * 24 * 60 * 60 * 1000);
    renderInApp(<InPersonScreen load={load} />);
    expect(await screen.findByText("Note: (no longer kept)")).toBeVisible();
    expect(localStorage.getItem(gameKey)).not.toContain("hesitated");
  });

  it("records claims, madness, statements and the secret word, beside each player", async () => {
    await start();
    await deal();
    await press("Everyone knows their role");
    await userEvent.click(screen.getByText("Claims, madness and secrets"));
    const group = (name: string | RegExp) => within(screen.getByRole("group", { name }));
    const choose = async (question: string | RegExp, answer: string) => {
      await userEvent.click(group(question).getByRole("button", { name: answer }));
      await userEvent.click(group(question).getByRole("button", { name: "Confirm" }));
    };
    const write = async (label: string, prompt: string, words: string) => {
      const box = screen.getByRole("textbox", { name: label });
      await userEvent.type(box, words);
      const at = box.closest<HTMLElement>(`[data-label=${prompt}]`) ?? document.body;
      await userEvent.click(within(at).getByRole("button", { name: "Confirm" }));
    };
    const story = within(screen.getByRole("region", { name: "The story so far" }));

    // A claim was said aloud, so it goes in the story everyone hears.
    await choose("Record a claim: who made it?", "Dee");
    await choose("What did Dee claim to be?", "Seer");
    expect(story.getByText("Dee claimed to be the Seer.")).toBeVisible();

    await choose("Add to the madness ledger: who?", "Ben");
    await write("What must Ben keep up?", "mad-about", "is the Hunter");
    await userEvent.click(
      group("Did Ben break madness today? (is the Hunter)").getByRole("button", { name: "Yes" }),
    );

    await choose("Judge a statement: whose?", "Cai");
    await userEvent.click(group("Was Cai's statement true?").getByRole("button", { name: "No" }));

    await write("The secret word or phrase", "secret-word", "lantern");
    await choose('Who said "lantern"?', "Eli");
    expect(group('Who said "lantern"? Said once today.')).toBeDefined();
    await noViolations();

    await userEvent.click(player("Ben"));
    expect(screen.getByText("Must keep up: is the Hunter")).toBeVisible();
    expect(screen.getByText(/^Broke madness on day/)).toBeVisible();
    await userEvent.click(player("Cai"));
    expect(screen.getByText(/^Said something false on day/)).toBeVisible();
    await userEvent.click(player("Dee"));
    expect(screen.getByText("Claimed: Seer")).toBeVisible();
    await noViolations();
  });

  it("runs a secret choice: the Narrator answers for each player in turn, then reveals it", async () => {
    await start();
    await userEvent.click(screen.getByText("Secret choices"));
    const group = (name: string) => within(screen.getByRole("group", { name }));
    const choose = async (question: string, answers: string[]) => {
      for (const answer of answers) {
        await userEvent.click(group(question).getByRole("button", { name: answer }));
      }
      await userEvent.click(group(question).getByRole("button", { name: "Confirm" }));
    };
    const story = within(screen.getByRole("region", { name: "The story so far" }));

    await choose("Start a secret choice: what kind?", ["Live or die"]);
    await choose("Who chooses to live or die?", ["Ana", "Ben"]);
    expect(
      story.getByText("Ana and Ben must each choose, in secret, to live or to die."),
    ).toBeVisible();
    expect(screen.getByText("Still to choose: Ana and Ben")).toBeVisible();

    // The board asks for one player at a time, so the Narrator can hand the phone round.
    expect(screen.getByText("For Ana")).toBeVisible();
    await choose("Do you choose to live or to die?", ["Live"]);
    expect(screen.getByText("For Ben")).toBeVisible();
    await choose("Do you choose to live or to die?", ["Die"]);
    expect(screen.queryByText(/^Still to choose/)).toBeNull();
    await noViolations();

    await press("Close the choice and reveal it");
    expect(story.getByText("The secret choice is closed.")).toBeVisible();
    expect(story.getByText("Not everyone chose to live.")).toBeVisible();
    await noViolations();
  });

  it("runs a countdown to point, says it has started and reveals it when time runs out", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    await start();
    await userEvent.click(screen.getByText("Secret choices"));
    const group = (name: string) => within(screen.getByRole("group", { name }));
    const choose = async (question: string, answers: string[]) => {
      for (const answer of answers) {
        await userEvent.click(group(question).getByRole("button", { name: answer }));
      }
      await userEvent.click(group(question).getByRole("button", { name: "Confirm" }));
    };
    const story = within(screen.getByRole("region", { name: "The story so far" }));

    await choose("Start a secret choice: what kind?", [
      "Everyone points before a countdown runs out",
    ]);
    await choose("Who points on the countdown?", ["Ana", "Ben", "Cai"]);
    const started = "The countdown has started: Ana, Ben, and Cai will each point at someone";
    expect(story.getByText(new RegExp(started))).toBeVisible();
    expect(screen.getByRole("status")).toHaveTextContent(started);
    expect(screen.getByText("Countdown to point")).toBeVisible();
    expect(screen.getByRole("timer")).toHaveTextContent(/^0:(20|19)$/);

    // The Narrator can give everyone more time.
    await press("Give everyone 20 more seconds");
    expect(story.getByText("The timer has 20 more seconds.")).toBeVisible();

    const question = "Point at someone before the countdown runs out";
    expect(screen.getByText("For Ana")).toBeVisible();
    await choose(question, ["Cai"]);
    expect(screen.getByText("For Ben")).toBeVisible();
    await choose(question, ["Cai"]);
    await noViolations();

    // Cai hasn't pointed when time runs out, and the pointing is revealed all the same.
    vi.setSystemTime(Date.now() + 41_000);
    await act(() => new Promise((done) => setTimeout(done, 600)));
    expect(story.getByText(/Who pointed where: .*Cai was pointed at most\./)).toBeVisible();
    expect(screen.queryByText("Countdown to point")).toBeNull();
    expect(screen.queryByText("For Cai")).toBeNull();
    await noViolations();
  });

  it("corrects a player and goes back", async () => {
    await start();
    await deal();
    await press("Everyone knows their role");
    await userEvent.click(player("Dee"));
    await userEvent.click(screen.getByText("Correct something"));
    await noViolations();
    await press("Mark Dee as dead");
    expect(player("Dee")).toHaveTextContent("Hunter · Dead");
    expect(screen.getByText("Dee is dead.")).toBeVisible();

    await userEvent.selectOptions(screen.getByLabelText("Dee's role"), "Seer");
    await press("Change role");
    expect(player("Dee")).toHaveTextContent("Seer · Dead");

    await userEvent.selectOptions(screen.getByLabelText("Tell Dee about"), "Ana");
    await userEvent.selectOptions(screen.getByLabelText("That their role is"), "Villager");
    await press("Tell them");
    const untrue = screen.getByText("Not true.").closest("li");
    expect(untrue).toHaveTextContent("You learned that Ana is the Villager.");

    // The card shows what Dee was told, and not that it isn't true.
    await press("Show Dee: You learned that Ana is the Villager.");
    await press("Show it");
    expect(screen.getByRole("dialog")).toHaveTextContent("Ana is the Villager.");
    expect(screen.getByRole("dialog")).not.toHaveTextContent(/true|Werewolf/);
    await press("Got it, hide it");

    await press("Go back a step");
    expect(screen.queryByText("Not true.")).toBeNull();
  });

  it("seats someone new, moves a player and takes one out, each a step to go back", async () => {
    /** The players' names in the order they sit. */
    const order = () =>
      within(screen.getByRole("list", { name: "Seats, clockwise from the first seat" }))
        .getAllByRole("button")
        .map((row) => players.concat("Fay").find((name) => row.textContent.includes(name)));
    const { unmount } = await start();
    await deal();
    await press("Everyone knows their role");

    await userEvent.click(screen.getByText("Seat someone new"));
    const name = screen.getByLabelText("Their name");
    await userEvent.type(name, "Ana");
    await press("Seat them");
    expect(screen.getByRole("alert")).toHaveTextContent("Someone is already called Ana.");
    await userEvent.clear(name);
    await userEvent.type(name, "Fay");
    await userEvent.selectOptions(screen.getByLabelText("Where they sit"), "After Cai");
    await noViolations();
    await press("Seat them");
    expect(order()).toEqual(["Ana", "Ben", "Cai", "Fay", "Dee", "Eli"]);
    expect(
      screen.getAllByText("Fay joined the game, sitting after Cai.", inTheStory)[0],
    ).toBeVisible();
    // They have no role until the Narrator gives them one.
    expect(player("Fay")).toHaveTextContent(/Fay, Alive$/);
    await userEvent.click(player("Fay"));
    await userEvent.click(screen.getByText("Correct something"));
    await userEvent.selectOptions(screen.getByLabelText("Fay's role"), "Villager");
    await press("Change role");
    expect(player("Fay")).toHaveTextContent("Villager · Alive");

    await userEvent.click(player("Ana"));
    await userEvent.click(screen.getByText("Correct something"));
    await userEvent.selectOptions(screen.getByLabelText("Where Ana sits"), "After Eli");
    await press("Move them");
    expect(order()).toEqual(["Ben", "Cai", "Fay", "Dee", "Eli", "Ana"]);

    await userEvent.click(player("Ben"));
    await userEvent.click(screen.getByText("Correct something"));
    await press("Take Ben out of the game");
    expect(order()).toEqual(["Cai", "Fay", "Dee", "Eli", "Ana"]);
    expect(screen.getAllByText("Ben left the game.", inTheStory)[0]).toBeVisible();
    await press("Go back a step");
    expect(order()).toEqual(["Ben", "Cai", "Fay", "Dee", "Eli", "Ana"]);

    // The newcomer's name stays on the device with the game.
    unmount();
    renderInApp(<InPersonScreen load={load} />);
    expect(
      (await screen.findAllByText("Fay joined the game, sitting after Cai.", inTheStory))[0],
    ).toBeVisible();
    expect(player("Fay")).toHaveTextContent("Villager · Alive");
  });

  it("gives a newcomer a drop-in role, on the side the Narrator chooses", async () => {
    const { unmount } = await start();
    await deal();
    await press("Everyone knows their role");
    unmount();
    // The game's setup gets a drop-in role, as a pack listing one would compile. The app has no
    // words for this one, so it's shown by its id.
    const kept = JSON.parse(localStorage.getItem(gameKey) ?? "{}") as { board: string };
    const board = JSON.parse(kept.board) as { pack: string; setup: string };
    const pack = JSON.parse(board.pack) as {
      roles: Record<string, unknown>;
      setups: Record<string, Record<string, unknown>>;
    };
    pack.roles.drifter = pack.roles.villager;
    (pack.setups[board.setup] ?? {})["drop-ins"] = ["drifter"];
    // The canonical form lists every object's keys in order.
    const sorted = (value: unknown): unknown =>
      Array.isArray(value)
        ? value.map(sorted)
        : value && typeof value === "object"
          ? Object.fromEntries(
              Object.entries(value)
                .toSorted(([a], [b]) => (a < b ? -1 : 1))
                .map(([k, v]) => [k, sorted(v)]),
            )
          : value;
    board.pack = JSON.stringify(sorted(pack));
    localStorage.setItem(gameKey, JSON.stringify({ ...kept, board: JSON.stringify(board) }));
    renderInApp(<InPersonScreen load={load} />);

    await userEvent.click(await screen.findByText("Seat someone new"));
    await userEvent.type(screen.getByLabelText("Their name"), "Fay");
    await press("Seat them");
    await userEvent.click(player("Fay"));
    await userEvent.click(screen.getByText("Correct something"));
    // Only a drop-in role asks for a side, starting from its own.
    expect(screen.queryByLabelText("Fay's side")).toBeNull();
    await userEvent.selectOptions(screen.getByLabelText("Fay's role"), "drifter");
    expect(screen.getByLabelText("Fay's side")).toHaveDisplayValue("The village");
    await userEvent.selectOptions(screen.getByLabelText("Fay's side"), "The werewolves");
    await noViolations();
    await press("Change role");
    expect(player("Fay")).toHaveTextContent("drifter · Alive");
    expect(
      within(screen.getByRole("region", { name: "Fay" })).getByText("Side: The werewolves"),
    ).toBeVisible();
  });

  it("shows the Narrator what to tell a player as soon as it's due", async () => {
    await start();
    await deal();
    await press("Everyone knows their role");
    // Nothing yet: what the players read on the roles card isn't for the Narrator to tell.
    expect(screen.queryByRole("region", { name: "What to tell" })).toBeNull();
    await pick("Ben");
    await press("Send them back to sleep");
    await pick("Eli");
    await press("Send them back to sleep");
    await pick("Ana");
    await press("End the night");

    // The Seer, Ben, checked Ana, who is a werewolf.
    const tell = within(screen.getByRole("region", { name: "What to tell" }));
    expect(tell.getByText("Ben", { exact: true })).toBeVisible();
    expect(tell.getByText("Nod: yes, a werewolf")).toBeVisible();
    expect(
      tell.getByText("Ben learns: You learned which side Ana is on: The werewolves."),
    ).toBeVisible();
    await noViolations();

    // The card shows what Ben learned, and not the Narrator's gesture.
    await userEvent.click(tell.getByRole("button", { name: "Show Ben the card" }));
    await press("Show it");
    expect(screen.getByRole("dialog")).toHaveTextContent("Ana is on: The werewolves.");
    expect(screen.getByRole("dialog")).not.toHaveTextContent("Nod");
    await press("Got it, hide it");
    await press("Done telling Ben");
    expect(screen.queryByRole("region", { name: "What to tell" })).toBeNull();

    // Going back takes the result with it. The Narrator can turn this off, and on again.
    await press("Go back a step");
    await userEvent.click(screen.getByText("Board settings"));
    const setting = screen.getByRole("checkbox", { name: /Show what to tell each player/ });
    expect(setting).toBeChecked();
    await userEvent.click(setting);
    const answered = within(screen.getByRole("list", { name: "Players to answer for" }));
    await userEvent.click(answered.getByRole("button", { name: /^Ben/ }));
    await pick("Eli");
    await press("End the night");
    expect(screen.queryByRole("region", { name: "What to tell" })).toBeNull();
    await userEvent.click(setting);
    expect(screen.getByText("Shake your head: the village")).toBeVisible();
  });

  it("moves on when the time runs out", async () => {
    await start();
    await deal();
    await press("Everyone knows their role");
    for (let i = 0; i < 3; i += 1) await press(/Send them back to sleep|End the night/);
    expect(screen.getByRole("timer")).toBeVisible();
    const later = Date.now() + 301_000;
    vi.useFakeTimers({ now: later, toFake: ["Date"] });
    await act(() => new Promise((done) => setTimeout(done, 600)));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Voting");
  });

  it("asks before ending a game, and offers to delete one it can't open", async () => {
    const { unmount } = await start();
    await press("End this game");
    expect(screen.getByRole("alert")).toHaveTextContent("deletes it from this device");
    await press("Keep playing");
    expect(localStorage.getItem(gameKey)).not.toBeNull();
    unmount();

    localStorage.setItem(gameKey, "damaged");
    renderInApp(<InPersonScreen load={load} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("can't open it");
    expect(localStorage.getItem(gameKey)).toBe("damaged");
    await press("Delete it and start again");
    expect(screen.getByLabelText("Who's playing?")).toBeVisible();
  });

  it("spreads teams around from the second game, by who was on which", async () => {
    await start();
    await deal();
    await press("End this game");
    await press("End and delete it");
    const spread = await screen.findByRole("checkbox", { name: "Spread teams around" });
    expect(spread).not.toBeChecked();
    expect(spread).toHaveAccessibleDescription(/Tell everyone/);
    await userEvent.click(spread);
    // Ana was the werewolf. She sits last now, and Fay is new.
    const names = screen.getByLabelText("Who's playing?");
    await userEvent.clear(names);
    expect(screen.queryByRole("checkbox", { name: "Spread teams around" })).toBeNull();
    await userEvent.type(names, "Ben\nCai\nFay\nEli\nAna");
    await noViolations();
    await press("Start the game");
    const { board } = JSON.parse(localStorage.getItem(gameKey) ?? "{}") as { board: string };
    const teams = { 0: "village", 1: "village", 3: "village", 4: "werewolves" };
    expect(JSON.parse(board)).toHaveProperty("last_teams", teams);
  });

  it("says so when the game can't be saved or loaded", async () => {
    const full = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    const { unmount } = await start();
    expect(screen.getByRole("alert")).toHaveTextContent("no room to save");
    full.mockRestore();
    unmount();
    renderInApp(<InPersonScreen load={() => Promise.reject(new Error("no WebAssembly"))} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("didn't load");
  });
});

describe("the role sheet on the in-person board", () => {
  it("is offered before the game and by QR code during it", async () => {
    renderInApp(<InPersonScreen load={load} />);
    const before = await screen.findByRole("link", { name: "Read this game's role sheet" });
    expect(before.getAttribute("href")).toBe("/roles/werewolf");
    cleanup();
    localStorage.clear();
    await start();
    const code = screen.getByRole("img", { name: /^QR code for the role sheet: / });
    expect(code.getAttribute("aria-label")).toMatch(/\/roles\/werewolf$/);
    expect(screen.getByRole("link", { name: "Open the role sheet" }).getAttribute("href")).toBe(
      "/roles/werewolf",
    );
    await noViolations();
  });
});

describe("a game with a changed setup", () => {
  it("won't start until it can be played, then deals from it and says what's changed", async () => {
    renderInApp(<InPersonScreen load={load} />);
    await userEvent.type(await screen.findByLabelText("Who's playing?"), players.join("\n"));
    await userEvent.click(screen.getByText("Change the setup"));
    await userEvent.click(await screen.findByRole("checkbox", { name: "Werewolf" }));
    await press("Start the game");
    expect(screen.getByRole("alert")).toHaveTextContent(/can't be played as you've changed it/);
    await userEvent.click(screen.getByRole("checkbox", { name: "Werewolf" }));
    await userEvent.click(screen.getByRole("checkbox", { name: "Seer" }));
    await press("Start the game");
    await userEvent.click(screen.getByText("What's changed in this setup"));
    expect(screen.getByText("Left out: Seer")).toBeVisible();
    expect(screen.getByRole("link", { name: /role sheet/i })).toHaveAttribute(
      "href",
      "/roles/werewolf?without=seer",
    );
    await userEvent.click(screen.getByText("Choose roles by hand"));
    const ask = within(screen.getByRole("group", { name: "Choose Ana's role" }));
    expect(ask.getByRole("button", { name: "Protector" })).toBeVisible();
    expect(ask.queryByRole("button", { name: "Seer" })).toBeNull();
    await noViolations();
  });
});
