// Plays the same games in Rust and in the WebAssembly the app ships, and checks that everything
// comes out the same to the letter: what each screen shows, what each phone is sent and what's saved.
// The app and the server have to agree, and a game has to open anywhere (docs/design/engine.md).
//
//   pnpm test:same                       builds the Rust side with Cargo. Needs `pnpm build:engine`.
//   node packages/engine/same.mjs <log>  uses what `cargo test --no-run --message-format=json` built
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { createInterface } from "node:readline";
import { freshness, pkg } from "./freshness.mjs";
import { difference } from "./src/difference.ts";

const root = resolve(import.meta.dirname, "../..");
const EXAMPLE = "played";

const stale = freshness();
if (stale !== null) {
  console.error(stale);
  process.exit(1);
}

/** How to run the Rust side: the program a build's log lists, or Cargo. */
function command() {
  const [log] = process.argv.slice(2);
  if (!log)
    return ["cargo", ["run", "-q", "--locked", "-p", "hushfire-board", "--example", EXAMPLE]];
  const built = readFileSync(log, "utf8")
    .split(/\r?\n/)
    .filter((line) => line.startsWith("{") && line.includes('"compiler-artifact"'))
    .map((line) => JSON.parse(line))
    .find(({ target, executable }) => target.name === EXAMPLE && executable);
  if (!built) {
    console.error(`${log} doesn't list the ${EXAMPLE} example.`);
    process.exit(1);
  }
  return [built.executable, []];
}

const wasm = await import(new URL("./pkg/board.js", import.meta.url).href);
await wasm.default({ module_or_path: readFileSync(resolve(pkg, "board_bg.wasm")) });
const catalog = new wasm.Catalog();
const chosen = JSON.stringify({ modifiers: [], wishes: {}, lastTeams: {}, changes: {} });
const uses = JSON.stringify(["roles", "abilities", "information", "voting"]);

const played = { games: 0, over: 0, steps: 0 };
let board, relay, game, step;

/** Stops at the first thing that differs, which is the one to look into. */
function same(what, rust, web) {
  const found = difference(rust, web);
  if (found === null) return;
  console.error(
    `${game}, step ${step}: ${what} isn't the same.\n  Rust:        ${found.a}\n  WebAssembly: ${found.b}`,
  );
  process.exit(1);
}

function compare(line) {
  same("what the screen shows", line.show, board.show());
  same("what phones are sent", line.sent, relay.update(board));
}

const play = {
  start(line) {
    game = `${line.game} with ${line.seats} players`;
    step = 0;
    played.games += 1;
    const seed = Uint8Array.from(line.seed);
    board = wasm.Board.start(catalog, line.game, line.seats, seed, line.now, chosen);
    relay = new wasm.Relay(seed, uses);
    compare(line);
  },
  step(line) {
    step += 1;
    played.steps += 1;
    const outcome =
      line.seat === undefined
        ? board.act(line.does, line.now)
        : board.answerFor(line.seat, line.does, line.now);
    same(`what became of ${line.does}`, line.outcome, outcome);
    compare(line);
  },
  end(line) {
    if (line.over) played.over += 1;
    same("the saved game", line.save, board.save());
    same("the game opened again", board.show(), wasm.Board.open(line.save).show());
  },
};

const [program, args] = command();
const rust = spawn(program, args, { cwd: root, stdio: ["ignore", "pipe", "inherit"] });
const ended = new Promise((done, fail) => rust.on("close", done).on("error", fail));
for await (const text of createInterface({ input: rust.stdout, crlfDelay: Infinity })) {
  const line = JSON.parse(text);
  play[line.kind](line);
}
if ((await ended) !== 0 || played.games === 0) {
  console.error("The Rust side didn't finish.");
  process.exit(1);
}
console.log(
  `${played.games} games (${played.over} to the end) and ${played.steps} steps are the same in Rust and in WebAssembly.`,
);
