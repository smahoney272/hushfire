import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { beforeAll, expect, test } from "vitest";
import { loadEngine, type Engine } from "./board";

const NOON = 1_800_000_000;
let engine: Engine;

beforeAll(async () => {
  engine = await loadEngine(readFileSync(new URL("../pkg/board_bg.wasm", import.meta.url)));
});

test("a game starts, takes answers and corrections, and opens again as it was", () => {
  expect(engine.games([])).toEqual([{ id: "werewolf", least: 5, most: 15 }]);
  const board = engine.start("werewolf", 5, NOON);
  expect(board.show().game).toBe("werewolf");
  const prompts = () => board.show().update.view.narrator?.prompts ?? [];
  const deal = prompts().find((p) => p.label === "assign-role");
  expect(deal).toBeDefined();
  const answer = { options: ["werewolf"] };
  expect(board.act({ answer: { prompt: deal?.id ?? "", answer } }, NOON)).toBe("accepted");
  expect(board.act({ "set-alive": { seat: 2, alive: false } }, NOON)).toBe("accepted");
  const role = { seat: 1, role: "seer", tell: true };
  expect(board.act({ "set-role": role }, NOON)).toBe("accepted");
  const tell = { seat: 1, about: 3, role: "villager" };
  expect(board.act({ "tell-role": tell }, NOON)).toBe("accepted");
  expect(board.show().canUndo).toBe(true);
  expect(board.act("undo", NOON)).toBe("accepted");
  expect(board.act({ "time-up": { deadline: "day-timer" } }, NOON)).toHaveProperty("refused");

  const shown = board.show();
  expect(shown.timer).toBeNull();
  expect(shown.update.view.table.seats[2]?.alive).toBe(false);
  expect(engine.open(board.save()).show()).toEqual(shown);
});

test("written words are kept with the game for 30 days, outside its log", () => {
  const board = engine.start("werewolf", 5, NOON);
  const note = board.show().update.view.narrator?.prompts.find((p) => p.label === "note");
  expect(note?.kind).toEqual({ write: { most: 500 } });
  const answer = { text: "Dee hesitated" };
  expect(board.act({ answer: { prompt: note?.id ?? "", answer } }, NOON)).toBe("accepted");
  expect(Object.values(board.show().update.texts ?? {})).toEqual(["Dee hesitated"]);
  const opened = engine.open(board.save());
  expect(opened.show().update.texts).toEqual(board.show().update.texts);

  const month = 30 * 24 * 60 * 60;
  expect(opened.forget(NOON + month)).toBe(false);
  expect(opened.forget(NOON + month + 1)).toBe(true);
  expect(opened.show().update.texts).toBeUndefined();
  expect(opened.save()).not.toContain("hesitated");
});

test("each game has its own seed", () => {
  const seed = () =>
    (JSON.parse(engine.start("werewolf", 5, NOON).save()) as { seed: number[] }).seed;
  expect(seed()).not.toEqual(seed());
});

test("a game is one the instance offers, and plays as it was started", () => {
  expect(engine.games(["low-tide", "nonesuch", "werewolf"])).toEqual([
    { id: "low-tide", least: 5, most: 10 },
    { id: "werewolf", least: 5, most: 15 },
  ]);
  const board = engine.start("low-tide", 7, NOON);
  expect(board.show().game).toBe("low-tide");
  expect(engine.open(board.save()).show().game).toBe("low-tide");
});

test("a game started with modifiers keeps them", () => {
  const board = engine.start("werewolf", 5, NOON, ["teams-only"]);
  expect(board.show().modifiers).toEqual(["teams-only"]);
  expect(engine.open(board.save()).show().modifiers).toEqual(["teams-only"]);
  expect(engine.start("werewolf", 5, NOON).show().modifiers).toEqual([]);
  expect(() => engine.start("werewolf", 5, NOON, ["nonesuch"])).toThrow("those modifiers");
});

test("a game that can't be played or opened throws why", () => {
  expect(() => engine.start("werewolf", 4, NOON)).toThrow("4 players");
  expect(() => engine.start("nonesuch", 5, NOON)).toThrow("no game called nonesuch");
  expect(() => engine.open("not a game")).toThrow("can't be read");
});

test("a game's role sheet lists its roles and night order, and an unknown game has none", () => {
  const sheet = engine.sheet("werewolf");
  expect(sheet.groupedBy).toBe("team");
  expect(sheet.roleOrder).toBe("listed");
  expect(sheet.groups.map((group) => group.name)).toEqual(["village", "werewolves"]);
  expect(sheet.nights?.first.map((slot) => slot.roles)).toEqual([
    ["protector"],
    ["werewolf"],
    ["seer"],
  ]);
  expect(() => engine.sheet("chess")).toThrow();
});

test("the relay builds each seat's screen, never the truth, and takes answers from phones", () => {
  const board = engine.start("werewolf", 5, NOON);
  const relay = engine.relay();
  const first = relay.update(board);
  // The public view, then every seat, each with the whole story.
  expect(first.map((r) => r.seat)).toEqual([undefined, 0, 1, 2, 3, 4]);
  for (const { update } of first) {
    expect(update.linesBefore).toBe(0);
    expect(update.view.narrator).toBeUndefined();
  }
  expect(relay.update(board)).toEqual([]);

  const tell = { seat: 1, about: 3, role: "villager" };
  expect(board.act({ "tell-role": tell }, NOON)).toBe("accepted");
  expect(relay.update(board).map((r) => r.seat)).toEqual([1]);

  const seat1 = first.find((r) => r.seat === 1)?.update;
  const caught = relay.catchUp(board, 1, seat1?.place ?? null);
  expect(caught?.linesBefore).toBe(seat1?.lines.length);

  const refused = board.answerFor(2, { prompt: "nothing-like-it", answer: "acknowledge" }, NOON);
  expect(refused).toHaveProperty("refused");
});

test("the relay leaves out what phones aren't used for, and says what each shows", () => {
  const board = engine.start("werewolf", 5, NOON);
  board.act({ "tell-role": { seat: 1, about: 3, role: "villager" } }, NOON);
  const seat1 = (uses?: Parameters<typeof engine.relay>[0]) => {
    const relay = engine.relay(uses);
    const you = relay.catchUp(board, 1, null)?.view.you;
    return { shown: relay.told(board, 1), told: you?.told.length, byHand: you?.byHand };
  };
  expect(seat1()).toEqual({ shown: [0], told: 1, byHand: undefined });
  expect(seat1(["voting"])).toEqual({
    shown: [],
    told: 0,
    byHand: ["roles", "abilities", "information"],
  });
});

test("a game takes what players would rather be dealt, by seat, and keeps it", () => {
  const wishes = { 2: { simple: true, avoids: ["werewolves"] } };
  const saved = JSON.parse(engine.start("werewolf", 5, NOON, [], wishes).save()) as object;
  expect(saved).toHaveProperty("wishes", { 2: { simple: true, avoids: ["werewolves"] } });
  expect(() => engine.start("werewolf", 5, NOON, [], { 9: { simple: true } })).toThrow("wishes");
});

test("a game takes the team each player was last on, and says which they're on", () => {
  const last = { 1: "werewolves" };
  const board = engine.start("werewolf", 5, NOON, [], {}, {}, last);
  expect(JSON.parse(board.save())).toHaveProperty("last_teams", last);
  expect(board.teams()).toEqual({});
  board.act({ "set-role": { seat: 1, role: "werewolf", tell: false } }, NOON);
  expect(board.teams()).toEqual({ 1: "werewolves" });
});

test("a fetched pack's game is offered, played, and worded wherever it's opened", async () => {
  const { pack } = JSON.parse(engine.start("werewolf", 5, NOON).save()) as { pack: string };
  const document = pack.replace('"id":"werewolf","licence"', '"id":"lantern","licence"');
  const fingerprint = `sha256:${createHash("sha256").update(document).digest("hex")}`;
  const game = "lantern-village-green";
  expect(() => engine.start(game, 5, NOON)).toThrow();
  expect(() => engine.add(fingerprint, document.replace("Seer", "Liar"))).toThrow();

  const words = engine.add(fingerprint, document);
  expect(words.games.map(({ id }) => id)).toContain(game);
  expect(engine.games([game])).toEqual([{ id: game, least: 5, most: 15 }]);
  expect(engine.sheet(game).groups.length).toBeGreaterThan(1);
  const saved = engine.start(game, 5, NOON).save();

  const elsewhere = await loadEngine(
    readFileSync(new URL("../pkg/board_bg.wasm", import.meta.url)),
  );
  expect(elsewhere.open(saved).words()).toEqual({ fingerprint, words });
  expect(engine.start("werewolf", 5, NOON).words()).toBeNull();
});

test("a setup is changed before a game, once it can be played that way", () => {
  const { roles, counts } = engine.dealing("werewolf");
  expect(roles).toContainEqual({ role: "seer", category: "village", copies: 1 });
  expect(counts["7"]).toEqual({ village: 5, werewolves: 2 });
  expect(engine.changeProblems("werewolf", {})).toEqual([]);
  const row = { village: 6, werewolves: 0 };
  expect(engine.changeProblems("werewolf", { counts: { "7": row } })).toEqual([
    { total: { players: 7, total: 6 } },
    { nobody: { players: 7, category: "werewolves" } },
  ]);

  const changes = { players: { min: 5, max: 8 }, without: ["seer"] };
  expect(engine.changeProblems("werewolf", changes)).toEqual([]);
  const board = engine.start("werewolf", 5, NOON, [], {}, changes);
  expect(board.show().changes).toEqual(changes);
  expect(engine.open(board.save()).show().changes).toEqual(changes);
  expect(engine.start("werewolf", 5, NOON).show()).not.toHaveProperty("changes");
  expect(() => engine.start("werewolf", 9, NOON, [], {}, changes)).toThrow();
});
