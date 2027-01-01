/**
 * This device's connection to a room. It keeps the last thing the server sent, so a dropped
 * connection leaves the screen as it was, and then asks only for what it missed.
 */
import {
  SCREEN_FORMAT,
  type FromScreen,
  type Line,
  type Name,
  type Outcome,
  type Place,
  type PromptAnswer,
  type Room,
  type SeatId,
  type Side,
  type ToScreen,
  type View,
  type When,
} from "@hushfire/engine";
import type { Action } from "@hushfire/engine/board";
import { now } from "../board/Countdown";
import type { Reporting } from "../report/ReportForm";
import { hearCaption, type Captioned } from "./voice/captions";
import { HeardLately } from "./voice/heard";
import type { Asks } from "./AskPause";
import type { Blocking } from "./BlockPerson";
import type { Thanking } from "./Thank";
import { hearChat, type ChatState, type Saying } from "./chat/chat";
import type {
  Channel,
  ChatRules,
  Closed,
  Corrected,
  Correction,
  HandRefused,
  Introduction,
  JoinError,
  Lobby,
  LobbyPerson,
  Lock,
  PersonId,
  Reaction,
  Relaying,
  Category,
  WillPage,
  Kudo,
  Reported,
  RoomMessage,
  RoomRequest,
  SideAsk,
  SideRooms,
  Statement,
  DiscordAsk,
  DiscordRefused,
  DiscordServers,
  DiscordTalk,
  Voice,
  VoiceAsk,
  VoicePass,
  VoiceRefused,
  WatchAsk,
  Watching,
  WhichNarrator,
} from "./generated/protocol";

/** What the server has told this device. */
export interface RoomState {
  link: "connecting" | "open" | "lost";
  /** Set before a game. */
  lobby?: Lobby | undefined;
  /** Set during a game and after it. */
  game?:
    | {
        view: View;
        lines: Line[];
        place: Place;
        /** The words written in the game this screen has been given, by identifier. */
        texts: Partial<Record<string, string>>;
      }
    | undefined;
  /** Who is at the table, and when timers end. */
  table?: { room: Room; receivedAt: number } | undefined;
  /** Who's in the room without a seat in the game, waiting for the Narrator to seat them. */
  waiting?: LobbyPerson[] | undefined;
  /** Who runs the game, the lead first, and who this device is. Not told in an in-person game's room. */
  narrators?:
    { you: PersonId; people: LobbyPerson[]; rules?: boolean; two?: PersonId[] } | undefined;
  /** Who has asked to pause a game the rules run, or to carry on. */
  asks?: Asks | undefined;
  /** The seats of players who have gone that this person can take. */
  offered?: SeatId[] | undefined;
  /** The days and nights a moderator can take a game the rules run back to, if this person can put it right. */
  begun?: When[] | undefined;
  /** The last thing a moderator put right in this game. */
  corrected?: Corrected | undefined;
  /** Who else that runs the game last did something in it. */
  decided?: PersonId | undefined;
  /** Why the last thing done was refused. */
  refused?: Name | undefined;
  /** This device isn't in the room any more. */
  closed?: Closed | undefined;
  /** What a moderator did, if that's why. */
  statement?: Statement | undefined;
  /** What moderators have told this person: warnings they haven't read, and to choose a name. */
  warnings?: Statement[] | undefined;
  /** Who locked the room, if it's locked. */
  locked?: Lock | undefined;
  /** The app and the server can't talk until this side is updated. */
  outdated?: Side | undefined;
  /**
   * In a room that relays an in-person game, whether the Narrator's board is connected. While it
   * isn't, players ask the Narrator (ADR 0037).
   */
  narrator?: boolean | undefined;
  /** Whether an answer given meanwhile waits for the board to come back. */
  held?: boolean | undefined;
  /** Captions of what this person has heard lately, in memory alone. */
  captions?: Captioned[] | undefined;
  /** What's written in the room, in one that has chat. */
  chat?: ChatState | undefined;
  /** The side rooms, in a game that has them now. */
  side?: SideRooms | undefined;
  /** That people can watch the room, and how many are. */
  watching?: Watching | undefined;
  /** Who's in voice and what this app does about it, in a room that has voice. */
  voice?: Voice | undefined;
  /** The room's talk on Discord, where the instance has a bot there. */
  discord?: DiscordTalk | undefined;
  /** The Discord servers it could use, once this person has asked. */
  discordServers?: DiscordServers | undefined;
  /** Why the last thing they asked about Discord was refused. */
  discordRefused?: DiscordRefused | undefined;
}

/** What became of asking to come into voice. */
export type ComingIn = { pass: VoicePass } | { refused: VoiceRefused | "unavailable" };

/** What became of choosing another name. */
export type Renaming = { joined: null } | { refused: JoinError };

/** What became of changing who runs the game. */
export type Handing = "done" | "unavailable" | HandRefused;

/** What the board of an in-person game does with what the room passes it (ADR 0037). */
export interface BoardHandler {
  /** Takes an answer given on a phone for a seat, and says what became of it. */
  answer(seat: SeatId, answer: PromptAnswer): Outcome;
  /** Sends a viewer's whole story again: a seat's, or the public view's when it's `undefined`. */
  catchUp(seat: SeatId | undefined): void;
  /** The connection is open, so what changed while it wasn't can be sent. */
  opened(): void;
}

type Request = FromScreen | RoomRequest;

/** How long to wait before trying again, in milliseconds. The last repeats. */
const waits = [500, 1000, 2000, 5000, 10_000];

/** With no reply for this long, the connection is taken as lost, in milliseconds. */
const patience = 10_000;

/** How long a board that's back has to send what changed, before a waiting answer goes, in milliseconds. */
const catchUp = 1500;

/** What a device shows to say who it is in a room. */
export type Pass =
  /** The key it was given when it joined. */
  | { key: string }
  /** Asks for a ticket for the account it's signed in to, or `undefined` if there's none to be had. */
  | { ticket: () => Promise<string | undefined> };

/** One room's connection. */
export class RoomConnection {
  #state: RoomState = { link: "connecting" };
  readonly #listeners = new Set<() => void>();
  readonly #url: string;
  readonly #pass: Pass;
  #socket: WebSocket | undefined;
  #tries = 0;
  #retry: ReturnType<typeof setTimeout> | undefined;
  /** An answer given while the board was away. */
  #held: PromptAnswer | undefined;
  /** Set while waiting for the board, now back, to say what changed. */
  #caughtUp: ReturnType<typeof setTimeout> | undefined;
  #reference = 0;
  #board: BoardHandler | undefined;
  /** What's waiting for a reply, by reference. */
  readonly #waiting = new Map<
    number,
    { what: string; late: ReturnType<typeof setTimeout> | undefined }
  >();

  /** Whom this device has heard talking lately, which goes with a report. */
  readonly heard = new HeardLately();
  /** What to call when a report's answer comes, by reference. */
  readonly #reports = new Map<number, (outcome: Reporting) => void>();
  /** The same, for blocking someone. */
  readonly #blocks = new Map<number, (outcome: Blocking) => void>();
  /** The same, for thanking someone. */
  readonly #thanks = new Map<number, (outcome: Thanking) => void>();
  /** The same, for writing in the chat. */
  readonly #sayings = new Map<number, (outcome: Saying) => void>();
  /** The same, for coming into voice. Its answers come in the order they were asked for. */
  readonly #comings: ((outcome: ComingIn) => void)[] = [];
  /** The same, for choosing another name. */
  readonly #renames = new Map<number, (outcome: Renaming) => void>();
  /** The same, for changing who runs the game. */
  readonly #handings = new Map<number, (outcome: Handing) => void>();

  /** To a room, by the end of its invite link, or of its watch link for someone who `watches`. */
  constructor(room: string, pass: Pass, watches = false) {
    const { protocol, host } = window.location;
    this.#url = `${protocol === "https:" ? "wss" : "ws"}://${host}/rooms/${watches ? "watch/" : ""}${room}/ws`;
    this.#pass = pass;
  }

  readonly state = () => this.#state;

  /** Connects while anyone is listening. */
  readonly subscribe = (listener: () => void) => {
    this.#listeners.add(listener);
    if (this.#listeners.size === 1) {
      window.addEventListener("online", this.#hurry);
      document.addEventListener("visibilitychange", this.#hurry);
      this.#connect();
    }
    return () => {
      this.#listeners.delete(listener);
      if (this.#listeners.size > 0) return;
      window.removeEventListener("online", this.#hurry);
      document.removeEventListener("visibilitychange", this.#hurry);
      this.#stop();
    };
  };

  /** Asks something of the room. */
  readonly ask = (request: RoomRequest) => {
    this.#send(request);
  };

  /** Answers a prompt. */
  readonly answer = (answer: PromptAnswer) => {
    if (this.#state.narrator === false) {
      // The last one given is the one that counts.
      this.#held = answer;
      this.#set({ held: true, refused: undefined });
      return;
    }
    this.#expect(answer, (reference) => ({ answer: { reference, answer } }));
  };

  /** Gives the answer that waited, if it's still asked for. The Narrator may have given it by hand. */
  #giveHeld() {
    clearTimeout(this.#caughtUp);
    this.#caughtUp = undefined;
    const answer = this.#held;
    if (!answer) return;
    this.#held = undefined;
    this.#set({ held: undefined });
    const asked = this.#state.game?.view.you?.prompts ?? [];
    if (asked.some(({ id }) => id === answer.prompt)) this.answer(answer);
  }

  /** Does something as the Narrator. */
  readonly act = (action: Action) =>
    this.#expect(action, (reference) => ({ act: { reference, action } }));

  /** Turns one of the game's channels on or off, as the Narrator. */
  readonly switchChannel = (channel: string, on: boolean) => {
    this.act({ "switch-channel": { channel, on } });
  };

  /** Seats someone who's waiting, after a seat or first, as the Narrator. */
  readonly seat = (person: PersonId, after: SeatId | null) =>
    this.#expect({ person, after }, (reference) => ({ seat: { reference, person, after } }));

  /** Gives someone who's waiting the seat of a player who's gone, as the Narrator. */
  readonly replace = (person: PersonId, seat: SeatId) =>
    this.#expect({ person, inSeat: seat }, (reference) => ({
      replace: { reference, person, seat },
    }));

  /** Makes someone a co-Narrator, or stops them being one, and says what became of it. */
  readonly help = (person: PersonId, helps: boolean) =>
    this.#request<Handing>(this.#handings, "unavailable", (reference) => ({
      help: { reference, person, helps },
    }));

  /** Gives someone the lead of those who run the game, and says what became of it. */
  readonly handOver = (to: Reported) =>
    this.#request<Handing>(this.#handings, "unavailable", (reference) => ({
      "hand-over": { reference, to },
    }));

  /** The lead says who is Narrator 1 or Narrator 2, in a game with two. */
  readonly playNarrator = (person: PersonId, narrator: WhichNarrator) =>
    this.#request<Handing>(this.#handings, "unavailable", (reference) => ({
      "play-narrator": { reference, person, narrator },
    }));

  /** Asks for a game the rules run to be paused or to carry on, or takes that back. */
  readonly askPause = (paused: boolean, asks: boolean) =>
    this.#expect({ paused, asks }, (reference) => ({
      "ask-pause": { reference, paused, asks },
    }));

  /** Takes the seat of a player who has gone, once it's offered. */
  readonly takeSeat = (seat: SeatId) =>
    this.#expect({ takes: seat }, (reference) => ({ "take-seat": { reference, seat } }));

  /** Puts right a game the rules run, as a moderator, and tells everyone why. */
  readonly putRight = (what: Correction, why: string) =>
    this.#expect({ what }, (reference) => ({ "put-right": { reference, what, why } }));

  /** Makes this connection the board of an in-person game, which takes what the room passes it. */
  readonly serve = (board: BoardHandler) => {
    this.#board = board;
  };

  /** Sends what each phone should show, as the board. Only while connected: what's missed is asked for. */
  readonly relay = (relaying: Relaying) => {
    if (this.#state.link !== "open") return false;
    this.#send({ relay: relaying });
    return true;
  };

  /** Gives someone who's waiting a seat, or takes theirs away, as the board. */
  readonly give = (person: PersonId, seat: SeatId | null) =>
    this.#expect({ give: person, seat }, (reference) => ({ give: { reference, person, seat } }));

  /** This person has read a warning. */
  readonly read = (action: string) => {
    this.#send({ seen: { action } });
    this.#set({ warnings: this.#state.warnings?.filter((w) => w.action !== action) });
  };

  /** Reports someone in the room, and says what became of it. */
  readonly report = (
    about: Reported,
    category: Category,
    words: string,
    shown: readonly Captioned[] = [],
  ) =>
    this.#request<Reporting>(this.#reports, { refused: "unavailable" }, (reference) => {
      const heard = this.heard.recent();
      const captions = shown.map(({ person, phrase, words, private: aside, proof }) => ({
        person,
        phrase,
        words,
        ...(aside ? { private: aside } : {}),
        ...(proof ? { proof } : {}),
      }));
      return {
        report: {
          reference,
          about,
          category,
          words,
          ...(heard.length > 0 ? { heard } : {}),
          ...(captions.length > 0 ? { captions } : {}),
        },
      };
    });

  /** Reports a message someone wrote, and says what became of it. */
  readonly reportMessage = (message: string, category: Category, words: string) =>
    this.#request<Reporting>(this.#reports, { refused: "unavailable" }, (reference) => ({
      "report-message": { reference, message, category, words },
    }));

  /** Writes in a channel, and says what became of it. */
  readonly say = (channel: Channel, words: string, claim?: string, to?: SeatId) =>
    this.#request<Saying>(this.#sayings, "unavailable", (reference) => ({
      say: { reference, channel, words, ...(claim && { claim }), ...(to !== undefined && { to }) },
    }));

  /** Keeps what this player would leave to be read once someone's dead, and says what became of it. */
  readonly keep = (page: WillPage, words: string) =>
    this.#request<Saying>(this.#sayings, "unavailable", (reference) => ({
      keep: { reference, page, words },
    }));

  /** Changes what a message says, and says what became of it. */
  readonly edit = (message: string, words: string) =>
    this.#request<Saying>(this.#sayings, "unavailable", (reference) => ({
      edit: { reference, message, words },
    }));

  /** Marks a message with a reaction, or takes it back. */
  readonly react = (message: string, reaction: Reaction, on: boolean) =>
    this.#send({ react: { message, reaction, on } });

  /** Does something about side rooms. */
  readonly goSide = (side: SideAsk) => this.#send({ side });

  /** Asks to come into voice, and says what became of it. */
  readonly joinVoice = (): Promise<ComingIn> => {
    if (this.#state.link !== "open") return Promise.resolve({ refused: "unavailable" });
    return new Promise((resolve) => {
      this.#comings.push(resolve);
      this.voice("join");
    });
  };

  /** Does something else about voice. */
  readonly voice = (voice: VoiceAsk) => this.#send({ voice });

  /** Does something about talking on Discord. */
  readonly discord = (discord: DiscordAsk) => {
    this.#set({ discordRefused: undefined });
    this.#send({ discord });
  };

  /** Does something about who can watch, as whoever leads the room. */
  readonly watch = (watching: WatchAsk) => this.#send({ watching });

  /** Starts a private talk with several players or goes on with it, or ends it, as the Narrator. */
  readonly talk = (seats: SeatId[], on: boolean) => this.#send({ talk: { seats, on } });

  /** Takes a message down. */
  readonly unsay = (message: string) => this.#send({ unsay: { message } });

  /** Asks for the messages before the oldest this device has in a channel. */
  readonly earlier = (channel: Channel, before: string) =>
    this.#send({ earlier: { channel, before } });

  /** Stops someone writing where other players read, or lets them again, as the Narrator. */
  readonly mute = (person: PersonId, muted: boolean) =>
    this.#send({ mute: { about: { person }, muted } });

  /** Changes the rules for the chat, as whoever runs the room. */
  readonly setChatRules = (rules: ChatRules) => this.#send({ "set-chat-rules": rules });

  /** Blocks someone in the room, and says what became of it. */
  readonly block = (about: Reported) =>
    this.#request<Blocking>(this.#blocks, "unavailable", (reference) => ({
      block: { reference, about },
    }));

  /** Thanks someone for the game that's over, and says what became of it. */
  readonly thank = (about: Reported, kudos: Kudo[]) =>
    this.#request<Thanking>(this.#thanks, "unavailable", (reference) => ({
      thank: { reference, about, kudos },
    }));

  /** Chooses another name, once a moderator has said to, and says what became of it. */
  readonly rename = (who: Introduction) =>
    this.#request<Renaming>(this.#renames, { refused: "unavailable" }, (reference) => ({
      rename: { reference, who },
    }));

  /** Sends something whose answer only whoever asked needs. */
  #request<T>(
    waiting: Map<number, (outcome: T) => void>,
    offline: T,
    request: (reference: number) => Request,
  ): Promise<T> {
    if (this.#state.link !== "open") return Promise.resolve(offline);
    this.#reference += 1;
    const reference = this.#reference;
    return new Promise((resolve) => {
      const late = setTimeout(() => this.#lost(), patience);
      waiting.set(reference, (outcome) => {
        clearTimeout(late);
        waiting.delete(reference);
        resolve(outcome);
      });
      this.#send(request(reference));
    });
  }

  #set(change: Partial<RoomState>) {
    this.#state = { ...this.#state, ...change };
    for (const listener of this.#listeners) listener();
  }

  /** Sends something that gets a reply. A second tap while the first is on its way is ignored. */
  #expect(asked: PromptAnswer | Action | object, request: (reference: number) => Request) {
    const what = JSON.stringify(asked);
    if (this.#state.link !== "open") return;
    if ([...this.#waiting.values()].some((w) => w.what === what)) return;
    this.#reference += 1;
    const late = setTimeout(() => this.#lost(), patience);
    this.#waiting.set(this.#reference, { what, late });
    this.#send(request(this.#reference));
  }

  #send(request: Request) {
    if (this.#socket?.readyState === WebSocket.OPEN) this.#socket.send(JSON.stringify(request));
  }

  #connect() {
    const socket = new WebSocket(this.#url);
    this.#socket = socket;
    socket.onopen = () => {
      // The server says nothing of side rooms or of watching unless there's something to say.
      this.#set({ side: undefined, watching: undefined });
      if ("key" in this.#pass) {
        this.#enter({ enter: { key: this.#pass.key } });
        return;
      }
      // A ticket works once, so each connection needs its own.
      void this.#pass.ticket().then((ticket) => {
        if (this.#socket !== socket) return;
        if (ticket === undefined) this.#lost();
        else this.#enter({ "enter-signed-in": { ticket } });
      });
    };
    socket.onmessage = ({ data }) => {
      this.#tries = 0;
      this.#hear(JSON.parse(String(data)) as ToScreen | RoomMessage);
    };
    socket.onclose = () => this.#lost();
  }

  /** Says who this is, and what the screen already has. */
  #enter(who: RoomRequest) {
    // It's told again if it's still so.
    this.#set({ warnings: undefined, locked: undefined });
    this.#send(who);
    const have = this.#state.game?.place;
    this.#send({ hello: { format: SCREEN_FORMAT, ...(have ? { have } : {}) } });
  }

  #hear(message: ToScreen | RoomMessage) {
    if ("view" in message) {
      const { view, place, linesBefore, lines } = message.view;
      const before = this.#state.game?.lines.slice(0, linesBefore) ?? [];
      // Words written in the game come with the first screen that mentions them.
      const texts = { ...this.#state.game?.texts, ...message.view.texts };
      const game = { view, place, lines: [...before, ...lines], texts };
      this.#set({ link: "open", lobby: undefined, game });
      if (this.#caughtUp !== undefined) this.#giveHeld();
    } else if ("room" in message) {
      const opening = this.#state.link !== "open";
      this.#set({ link: "open", table: { room: message.room, receivedAt: now() } });
      // The room's first message to a board, once it knows who this is.
      if (opening) this.#board?.opened();
    } else if ("waiting" in message) {
      this.#set({ waiting: message.waiting.people });
    } else if ("lobby" in message) {
      const gone = {
        game: undefined,
        table: undefined,
        waiting: undefined,
        refused: undefined,
        decided: undefined,
        asks: undefined,
      };
      this.#set({ link: "open", lobby: message.lobby, ...gone });
    } else if ("reply" in message) {
      const { reference, outcome } = message.reply;
      if (outcome === "accepted") this.#set({ decided: undefined });
      clearTimeout(this.#waiting.get(reference)?.late);
      this.#waiting.delete(reference);
      this.#set({ refused: outcome === "accepted" ? undefined : outcome.refused.reason });
    } else if ("blocked" in message) {
      const { reference, refused } = message.blocked;
      this.#resolve(this.#blocks, reference, refused ?? "blocked");
    } else if ("thanked" in message) {
      const { reference, refused } = message.thanked;
      this.#resolve(this.#thanks, reference, refused ?? "thanked");
    } else if ("renamed" in message) {
      const { reference, refused } = message.renamed;
      if (!refused) {
        // It may have been chosen on another of their devices.
        const others = this.#state.warnings?.filter((w) => w.kind !== "force-rename");
        this.#set({ warnings: others });
      }
      this.#resolve(this.#renames, reference, refused ? { refused } : { joined: null });
    } else if ("reported" in message) {
      const { reference, refused, report } = message.reported;
      this.#resolve(
        this.#reports,
        reference,
        refused || report === undefined ? { refused: refused ?? "unavailable" } : { kept: report },
      );
    } else if ("closed" in message) {
      this.#stop();
      this.#set({ closed: message.closed.reason, statement: message.closed.statement });
    } else if ("told" in message) {
      const { statement } = message.told;
      const others = this.#state.warnings?.filter((w) => w.action !== statement.action) ?? [];
      this.#set({ warnings: [...others, statement] });
    } else if ("locked" in message) {
      this.#set({ locked: message.locked.by ?? undefined });
    } else if ("update" in message) {
      this.#stop();
      this.#set({ outdated: message.update.who });
    } else if ("narrator" in message) {
      const { connected } = message.narrator;
      this.#set({ narrator: connected });
      clearTimeout(this.#caughtUp);
      // What's changed while the board was away comes first, if anything has.
      this.#caughtUp =
        connected && this.#held ? setTimeout(() => this.#giveHeld(), catchUp) : undefined;
    } else if ("narrators" in message) {
      this.#set({ narrators: message.narrators });
    } else if ("asks" in message) {
      this.#set({ asks: message.asks });
    } else if ("offered" in message) {
      this.#set({ offered: message.offered.seats });
    } else if ("puts-right" in message) {
      this.#set({ begun: message["puts-right"].begun ?? undefined });
    } else if ("corrected" in message) {
      this.#set({ corrected: message.corrected });
    } else if ("handed" in message) {
      const { reference, refused } = message.handed;
      this.#resolve(this.#handings, reference, refused ?? "done");
    } else if ("decided" in message) {
      this.#set({ decided: message.decided.by });
    } else if ("answer" in message) {
      const { to, seat, answer } = message.answer;
      const outcome: Outcome = this.#board?.answer(seat, answer) ?? {
        refused: { reason: "narrator-away" },
      };
      this.#send({ replied: { to, outcome } });
    } else if ("catch-up" in message) {
      this.#board?.catchUp(message["catch-up"].seat);
    } else if ("side-rooms" in message) {
      this.#set({ side: message["side-rooms"] ?? undefined });
    } else if ("watching" in message) {
      this.#set({ watching: message.watching ?? undefined });
    } else if ("voice" in message) {
      this.#set({ voice: message.voice });
    } else if ("discord" in message) {
      this.#set({ discord: message.discord });
    } else if ("discord-servers" in message) {
      this.#set({ discordServers: message["discord-servers"] });
    } else if ("discord-refused" in message) {
      this.#set({ discordRefused: message["discord-refused"].reason });
    } else if ("caption" in message) {
      const { captions = [], voice } = this.#state;
      this.#set({ captions: hearCaption(captions, message.caption, voice?.people ?? []) });
    } else if ("voice-pass" in message) {
      this.#comings.shift()?.({ pass: message["voice-pass"] });
    } else if ("voice-refused" in message) {
      this.#comings.shift()?.({ refused: message["voice-refused"].reason });
    } else if ("sent" in message) {
      const { reference, refused } = message.sent;
      this.#resolve(this.#sayings, reference, refused ?? "sent");
    } else {
      this.#set({ chat: hearChat(this.#state.chat, message) });
    }
  }

  /** Calls a pending request callback by numeric reference. */
  #resolve<T>(pending: Map<number, (outcome: T) => void>, reference: number, outcome: T) {
    if (typeof reference !== "number") return;
    const callback = pending.get(reference);
    if (typeof callback === "function") callback(outcome);
  }

  /** The connection dropped. What was on its way may not have arrived, and the screen will tell. */
  #lost() {
    this.#stop();
    this.#set({ link: "lost" });
    const wait = waits[Math.min(this.#tries, waits.length - 1)] ?? 0;
    this.#tries += 1;
    // Spread out, so a restarted server isn't met by everyone at once.
    this.#retry = setTimeout(() => this.#connect(), wait * (0.75 + Math.random() / 2));
  }

  /** Tries again now, such as when the device is back online or the app is back in view. */
  readonly #hurry = () => {
    if (this.#retry === undefined || document.visibilityState === "hidden") return;
    clearTimeout(this.#retry);
    this.#retry = undefined;
    this.#connect();
  };

  #stop() {
    clearTimeout(this.#retry);
    this.#retry = undefined;
    clearTimeout(this.#caughtUp);
    this.#caughtUp = undefined;
    for (const { late } of this.#waiting.values()) clearTimeout(late);
    this.#waiting.clear();
    // One may have arrived all the same, but they're better told to try again.
    for (const answer of [...this.#reports.values()]) answer({ refused: "unavailable" });
    for (const answer of [...this.#blocks.values()]) answer("unavailable");
    for (const answer of [...this.#thanks.values()]) answer("unavailable");
    for (const answer of [...this.#sayings.values()]) answer("unavailable");
    for (const answer of [...this.#handings.values()]) answer("unavailable");
    for (const answer of [...this.#renames.values()]) answer({ refused: "unavailable" });
    for (const answer of this.#comings.splice(0)) answer({ refused: "unavailable" });
    const socket = this.#socket;
    this.#socket = undefined;
    if (!socket) return;
    socket.onopen = socket.onmessage = socket.onclose = null;
    socket.close();
  }
}
