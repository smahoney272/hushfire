import type { Room, SeatId, ViewUpdate } from "@hushfire/engine";
import type { Checked } from "./generated/protocol";
import type { ChatMessage, Lobby, LobbyPerson } from "../room/generated/protocol";

/** Someone, as they were called when they were reported. */
export interface Named {
  name: string;
  pronouns: string | null;
  narrator: boolean;
  seat: SeatId | null;
}

/** A reported message, and those round it as the reporter saw them. */
export interface QuotedChat {
  message: string;
  /** What it says, even if it's been taken down. */
  words: string;
  /** What it said before each time its writer changed it. Reports from before that was possible have none. */
  earlier_words?: string[];
  /** The role it claims, if it claims one. */
  claim?: string;
  messages: ChatMessage[];
}

/** A stretch of someone talking, as the reporter's app heard it (ADR 0108). */
export interface Talk {
  person: number;
  /** Nothing, if they'd left the room. */
  name?: string;
  /** When they started and stopped, in seconds since 1970. */
  from: number;
  to: number;
  private: boolean;
}

/** A caption of what someone said, which the reporter was sent and chose to show (ADR 0169). */
export interface Said {
  person: number;
  /** Nothing, if they'd left the room. */
  name?: string;
  /** In seconds since 1970. */
  at: number;
  words: string;
  private: boolean;
}

/** What the server kept with a report made in a room (ADR 0045), version 1. */
export interface RoomEvidence {
  at: number;
  reporter: Named;
  /** Nobody, if they wrote a message and had left the room. */
  reported?: Named;
  chat?: QuotedChat;
  voice?: Talk[];
  captions?: Said[];
  lobby?: Lobby;
  room?: Room;
  waiting: LobbyPerson[];
  screen?: ViewUpdate;
}

/** What a reported pack was, and what it said. */
export interface PackEvidence {
  id: string;
  version: string;
  licence: string;
  words: string;
  /** Whether that's all it said. */
  whole: boolean;
}

/** What someone wrote on the web form besides what happened. */
export interface FormEvidence {
  place?: string | null;
  contact?: string | null;
  /** The pack it's about, as it was then. One that couldn't be read has only its fingerprint. */
  pack?: { fingerprint: string } & Partial<PackEvidence>;
}

/** A game listed for everyone, as whoever reported it was shown it (ADR 0113). */
export interface ListingEvidence {
  listing: {
    starts_at: number;
    says: { title: string; about: string; area?: string; game: string };
    /** What whoever made it was called. */
    by: string;
    space: string;
    group: string | null;
  };
  /** What they said about themselves on their page, if anything. */
  host?: { about: string; links: string[] };
}

/** What someone wrote to whoever runs a listed game when they asked for a seat in it. */
export interface AskedEvidence {
  asked: {
    title: string;
    /** What they asked to be called. */
    called: string;
    note: string;
    answers: { question: string; answer: string }[];
  };
}

/** What two people wrote to each other outside a game, as the one who reported it could read it (ADR 0135). */
export interface DirectEvidence {
  direct: {
    /** The message that was reported. */
    message: string;
    reported: string;
    reporter: string;
    /** The space whose moderator wrote it as one, if it was (ADR 0141). */
    for_space?: string;
    messages: {
      id: string;
      by_reporter: boolean;
      words: string;
      taken_back: boolean;
      at: number;
    }[];
  };
}

/** A setup someone published for everyone (ADR 0142). */
export interface SetupEvidence {
  setup: { name: string; game: string };
}

/** What someone published to start listings from (ADR 0144). */
export interface TemplateEvidence {
  template: {
    name: string;
    says: { title: string; about: string; game: string; questions: string[] };
  };
}

/** What a Narrator wrote about a game they ran (ADR 0156). */
export interface NoteEvidence {
  note: { game: string; words: string };
}

/** A space or a group, and the names in it that every member sees. */
export interface PlaceEvidence {
  place: { name: string; space?: string; roles?: string[]; leagues?: string[] };
}

/** What the name check kept (ADR 0048), which the case shows once for all its reports. */
export interface CheckEvidence {
  check: Checked;
}

/** Evidence this app can show, or `undefined` for a kind it doesn't know. */
export function readEvidence(
  evidence: unknown,
):
  | { room: RoomEvidence }
  | { form: FormEvidence }
  | ListingEvidence
  | AskedEvidence
  | DirectEvidence
  | SetupEvidence
  | TemplateEvidence
  | NoteEvidence
  | PlaceEvidence
  | CheckEvidence
  | undefined {
  if (typeof evidence !== "object" || evidence === null) return undefined;
  if (!("version" in evidence) || evidence.version !== 1) return undefined;
  if ("check" in evidence) return evidence as CheckEvidence;
  if ("listing" in evidence) return evidence as ListingEvidence;
  if ("asked" in evidence) return evidence as AskedEvidence;
  if ("direct" in evidence) return evidence as DirectEvidence;
  if ("setup" in evidence) return evidence as SetupEvidence;
  if ("template" in evidence) return evidence as TemplateEvidence;
  if ("note" in evidence) return evidence as NoteEvidence;
  // The web form's place is a text beside others, and never an object.
  if ("place" in evidence && typeof evidence.place === "object" && evidence.place !== null)
    return evidence as PlaceEvidence;
  return "reporter" in evidence
    ? { room: evidence as unknown as RoomEvidence }
    : { form: evidence as FormEvidence };
}

/** Everyone's names by seat number. Numbers can have gaps. */
export function namesBySeat(room: Room | undefined): string[] {
  const names: string[] = [];
  for (const { seat, name } of room?.people ?? []) names[seat] = name;
  return names;
}
