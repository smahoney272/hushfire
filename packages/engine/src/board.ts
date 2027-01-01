/**
 * A game run on this device, by the rules engine in WebAssembly. The design is in
 * docs/design/engine.md section 2, and the Rust side is `crates/hushfire-board`.
 *
 * Build `pkg/` first, with `pnpm build:engine`.
 */
import init, {
  Board as WasmBoard,
  Catalog as WasmCatalog,
  Relay as WasmRelay,
} from "../pkg/board.js";
import type { PackWords } from "./generated/games";
import type { ChangeProblem, Dealing, SetupChanges } from "./changes";
import { PHONE_USES } from "./index";
import type {
  DeadlineId,
  DeathNews,
  Decider,
  Name,
  Outcome,
  PhaseId,
  PhoneUse,
  Place,
  PromptAnswer,
  SeatId,
  Timing,
  ViewUpdate,
} from "./generated/screen";

export type * from "./changes";

/** Something the Narrator does. */
export type Action =
  /** Answers a prompt, for a seat or as the Narrator. */
  | { answer: PromptAnswer }
  /** Goes back over the last thing done. */
  | "undo"
  /**
   * Goes back to before an earlier step, by the `step` of a line in the Narrator's story. Refused with
   * `needs-confirmation` if that undoes a death or the end of the game and it isn't confirmed.
   */
  | { "undo-to": { to: number; confirmed: boolean } }
  /** Does again what the last correction undid, but for the step that was put right and what doesn't fit any more. */
  | "play-again"
  /** Corrects something and says why, in at most 200 characters. Only Narrators read it. */
  | { because: { action: Action; why: string } }
  /** Stops the game where it is, with every timer. Until it carries on, only corrections are taken. */
  | "pause"
  /** Carries on from where it was paused. */
  | "resume"
  /** Corrects whether a seat is alive, and tells the table. */
  | { "set-alive": { seat: SeatId; alive: boolean } }
  | { "set-state": { seat: SeatId; state: Name; on: boolean } }
  /** Tells the table of a death an ability hid from it. Refused for a death that isn't hidden. */
  | { "reveal-death": { seat: SeatId } }
  /**
   * Corrects a seat's role, and the team that goes with it: the role's own, or `team`, as for a
   * newcomer given a drop-in role.
   */
  | { "set-role": { seat: SeatId; role: Name; tell: boolean; team?: Name } }
  /** Tells a seat that someone has a role, true or not. */
  | { "tell-role": { seat: SeatId; about: SeatId; role: Name } }
  /**
   * Seats someone new, such as a traveller, with the next seat number, after a seat or first.
   * Their name stays on the device. The Narrator gives them a role with `set-role`.
   */
  | { join: { after: SeatId | null } }
  /** Takes a seat out of the game. */
  | { leave: { seat: SeatId } }
  /** Moves a seat to sit after another, or first. */
  | { move: { seat: SeatId; after: SeatId | null } }
  /** Gives the day another minute. For the host of a game the rules run. */
  | "more-time"
  /** Changes how phases are timed, for the rest of the game. */
  | { "set-timers": { timers: Record<PhaseId, Timing> } }
  /** Changes who decides what abilities tell players, for the rest of the game. Only the Narrator is told. */
  | { "set-deciders": { deciders: Record<Name, Decider> } }
  /** Turns one of the game's channels on or off, for the rest of the game. */
  | { "switch-channel": { channel: Name; on: boolean } }
  /**
   * Puts what's left of tonight in another order, or leaves some of it out. `slot` is the open one,
   * and `order` numbers those to keep as they are now, counting from 0.
   */
  | { "change-night": { slot: number; order: number[] } }
  /** Says whether roles choose at the same time where they can, from the next night on. */
  | { "set-pace": { parallel: boolean } }
  /** Changes what the night does by itself and what it leaves to the Narrator. What's left out stays as it is. */
  | { "set-night": { plans?: boolean; deaths?: DeathNews } }
  /** Gives a player longer to answer, in percent, for the rest of the game. Only they're told. */
  | { "extra-time": { seat: SeatId; percent: number } }
  /** A deadline's timer ran out. */
  | { "time-up": { deadline: DeadlineId } };

/** A deadline's timer. */
export interface Timer {
  id: DeadlineId;
  /** Seconds left when it last started or stopped. */
  left: number;
  /** When it ends, in whole seconds since 1970. `null` while it's paused. */
  endsAt: number | null;
}

/** A game an instance offers, by its id in the games' catalog, and how many players it takes. */
export interface OfferedGame {
  id: string;
  least: number;
  most: number;
}

/**
 * A game's role sheet (docs/design/table.md section 7): every role its setup lists, grouped by
 * team or category, and the night order where nights are ordered. Public facts only: it never
 * says which roles are in play. Built by `crates/hushfire-games/src/sheet.rs`.
 */
export interface RoleSheet {
  /** The game's id in the games' catalog. */
  game: string;
  /** What the groups are. */
  groupedBy: "team" | "category";
  /** How each group's roles are ordered: as the setup lists them, or by when they act. */
  roleOrder: "listed" | "by-timing";
  /** Each team's or category's roles, in the pack's order of teams or categories. */
  groups: { name: Name; roles: Name[] }[];
  /** The setup's drop-in roles for players who join mid-game, never dealt at the start. */
  dropIns?: Name[];
  /** Who wakes when, on the first night and the nights after. */
  nights?: { first: NightSlot[]; later: NightSlot[] };
  /** The rules the setup shows everyone, each worded by its `rule-<id>` message. */
  rules?: Name[];
  /** The modifiers a game can be started with, each worded by its `modifier-<id>` message. */
  modifiers?: Name[];
  /** Exactly what its abilities do. */
  exact: {
    /** Each role's abilities. One with none isn't here. */
    roles: Partial<Record<Name, Exact[]>>;
    /** Each rule the setup shows. */
    rules: Partial<Record<Name, Exact>>;
  };
}

/** What one ability does, line by line (docs/adr/0101-exact-rules-text.md). */
export interface Exact {
  ability: Name;
  lines: ExactLine[];
}

/** A line of an ability's rules, and the steps it leads to. */
export interface ExactLine {
  said: Said;
  under?: ExactLine[];
}

/** Something said, in no language yet. Built by `crates/hushfire-games/src/exact`. */
export type Said =
  /** A template by its key, with what goes in its gaps. */
  | { say: [string, Record<string, Said>] }
  | { number: number }
  /** Something the pack names, by the kind of thing it is. */
  | { name: [string, Name] }
  /** Something chosen or worked out earlier: 0 is A. */
  | { letter: number }
  | { and: Said[] }
  | { or: Said[] };

/** One step of a night: roles that wake together, or the Narrator's time to prepare. */
export interface NightSlot {
  roles: Name[];
  planning: boolean;
}

/** What the Narrator's screen draws. */
export interface Shown {
  /** The game's id in the games' catalog, such as `werewolf`, so the screen can word it. */
  game: string;
  /** The view, and the whole story so far. */
  update: ViewUpdate;
  timer: Timer | null;
  canUndo: boolean;
  /** The setup's drop-in roles for a newcomer, each with the team it plays for by default. */
  dropIns: { role: Name; team: Name }[];
  /** Every team in the game's pack, for choosing a newcomer's. */
  teams: Name[];
  /** The modifiers it's played with, each named by the pack's `modifier-<id>` message. */
  modifiers: Name[];
  /** What's changed of its setup, if anything is. */
  changes?: SetupChanges;
}

/** One game. */
export interface Board {
  /** The whole game as text, secrets included, to keep on this device. */
  save(): string;
  /** Takes the game over from the device that ran it until now. Its log takes nothing more from that one. */
  takeOver(): void;
  /** The words of its game's pack, or `null` if the pack comes with the app. */
  words(): FetchedWords | null;
  show(): Shown;
  /** The team each seat is on, for those dealt a role. Only the Narrator may see it. */
  teams(): Record<SeatId, Name>;
  /** Does something. It either all happens or nothing does. `now` is in seconds since 1970. */
  act(action: Action, now: number): Outcome;
  /** Takes an answer given on a player's phone, for their seat. `now` is in seconds since 1970. */
  answerFor(seat: SeatId, answer: PromptAnswer, now: number): Outcome;
  /**
   * Forgets written words kept for 30 days by `now`, in seconds since 1970. Says whether any were
   * forgotten, and so whether to save the game again.
   */
  forget(now: number): boolean;
}

/** An update for one phone: a seat's, or the public view's when `seat` is left out. */
export interface Relayed {
  seat?: SeatId;
  update: ViewUpdate;
}

/**
 * What the board sends players' phones through the server (ADR 0037). Every update is built for
 * one seat, or for the public view, and never holds the Narrator's truth. It isn't saved: a new
 * one starts every phone on a new edition.
 */
export interface Relay {
  /** What to send to whom now. A seat seen for the first time gets its whole story. */
  update(board: Board): Relayed[];
  /** Which of the things a seat has been told its phone shows, as positions in that list. */
  told(board: Board, seat: SeatId): number[];
  /** What a seat's phone, or the public view, needs to catch up from `have`. */
  catchUp(board: Board, seat: SeatId | undefined, have: Place | null): ViewUpdate | null;
}

/** What a player would rather be dealt (ADR 0082). Less likely, never impossible. */
export interface Wish {
  /** Something simple, rather than a role that asks more of them. */
  simple?: boolean;
  /** Teams they'd rather not be on. */
  avoids?: readonly string[];
}

/** The words of a pack that doesn't come with the app, and the fingerprint it's known by. */
export interface FetchedWords {
  fingerprint: string;
  words: PackWords;
}

/** The engine, loaded. */
export interface Engine {
  /**
   * Adds a fetched pack's games, in place of any other version of it, and returns its words. Throws if the
   * document isn't what the fingerprint is of, or this version of the app can't play it.
   */
  add(fingerprint: string, document: string): PackWords;
  /**
   * The games an instance enabling these offers: those it enables that this app has, in its order,
   * or Folk Werewolf if none.
   */
  games(enabled: readonly string[]): OfferedGame[];
  /**
   * Starts a game, such as `werewolf`, with these modifiers, what players would rather be dealt, by
   * seat, changes to its setup, and the team each player was last on, to make a little less likely. Throws if
   * there's no such game, or it can't be played with this many or with those.
   */
  start(
    game: string,
    seats: number,
    now: number,
    modifiers?: readonly string[],
    wishes?: Readonly<Record<SeatId, Wish>>,
    changes?: SetupChanges,
    lastTeams?: Readonly<Record<SeatId, Name>>,
  ): Board;
  /** A game's setup as its pack has it, for someone to change. Throws if there's no such game. */
  dealing(game: string): Dealing;
  /** Everything that stops a game being played with these changes. Throws if there's no such game. */
  changeProblems(game: string, changes: SetupChanges): ChangeProblem[];
  /** Opens a saved game. Throws if it can't be read. */
  open(saved: string): Board;
  /** A game's role sheet, such as `werewolf`'s. Throws if there's no such game. */
  sheet(game: string): RoleSheet;
  /**
   * Starts relaying a game to players' phones, used for everything unless it's said what for. To change
   * that, start another.
   */
  relay(uses?: readonly PhoneUse[]): Relay;
}

/** Loads the engine. `bytes` is the WebAssembly file, where it can't be fetched, as in tests. */
export async function loadEngine(bytes?: BufferSource): Promise<Engine> {
  await init(bytes ? { module_or_path: bytes } : undefined);
  const catalog = new WasmCatalog();
  return {
    add: (fingerprint, document) => JSON.parse(catalog.add(fingerprint, document)) as PackWords,
    games: (enabled) => JSON.parse(catalog.offered([...enabled])) as OfferedGame[],
    start: (game, seats, now, modifiers = [], wishes = {}, changes = {}, lastTeams = {}) => {
      const seed = crypto.getRandomValues(new Uint8Array(32));
      const chosen = JSON.stringify({ modifiers, wishes, changes, lastTeams });
      return wrap(WasmBoard.start(catalog, game, seats, seed, now, chosen));
    },
    dealing: (game) => JSON.parse(catalog.dealing(game)) as Dealing,
    changeProblems: (game, changes) =>
      JSON.parse(catalog.changeProblems(game, JSON.stringify(changes))) as ChangeProblem[],
    open: (saved) => wrap(WasmBoard.open(saved)),
    sheet: (game) => JSON.parse(catalog.roleSheet(game)) as RoleSheet,
    relay: (uses = PHONE_USES) =>
      wrapRelay(new WasmRelay(crypto.getRandomValues(new Uint8Array(32)), JSON.stringify(uses))),
  };
}

/** The WebAssembly board inside each board this module hands out, for the relay to read. */
const inside = new WeakMap<Board, WasmBoard>();

function wrapRelay(relay: WasmRelay): Relay {
  const wasm = (board: Board) => {
    const found = inside.get(board);
    if (!found) throw new Error("not a board from this engine");
    return found;
  };
  return {
    update: (board) => JSON.parse(relay.update(wasm(board))) as Relayed[],
    told: (board, seat) => JSON.parse(relay.told(wasm(board), seat)) as number[],
    catchUp: (board, seat, have) =>
      JSON.parse(relay.catchUp(wasm(board), seat, JSON.stringify(have))) as ViewUpdate | null,
  };
}

function wrap(board: WasmBoard): Board {
  const wrapped: Board = {
    save: () => board.save(),
    takeOver: () => board.takeOver(),
    words: () => JSON.parse(board.words()) as FetchedWords | null,
    show: () => JSON.parse(board.show()) as Shown,
    teams: () => JSON.parse(board.teams()) as Record<SeatId, Name>,
    act: (action, now) => JSON.parse(board.act(JSON.stringify(action), now)) as Outcome,
    answerFor: (seat, answer, now) =>
      JSON.parse(board.answerFor(seat, JSON.stringify(answer), now)) as Outcome,
    forget: (now) => board.forget(now),
  };
  inside.set(wrapped, board);
  return wrapped;
}
