import { askServer, sendFile, type Asked } from "../shared/ask";
import type { ConsoleRefused } from "../console/generated/protocol";
import type { SpaceRefused } from "../spaces/generated/protocol";
import type {
  AnsweringPack,
  AskingForPack,
  PackAbout,
  PackReport,
  PackRequest,
  PackWaiting,
  RemovingPack,
} from "./generated/protocol";

/** What the server answered: what was asked for, or why not. */
export type Answer<T, Reason> = { ok: true; value: T } | { ok: false; reason: Reason };

/** The packs somewhere has besides those that come with the app: the whole instance, or one space. */
export interface Packs<Reason, Pack extends PackAbout = PackAbout> {
  /** The ones it has. */
  installed: () => Promise<Answer<Pack[], Reason>>;
  /** Checks a pack in a zip, and installs nothing. */
  check: (zip: Blob) => Promise<Answer<PackReport, Reason>>;
  /** Installs a pack, if the zip is still the one that was checked. */
  install: (fingerprint: string, zip: Blob) => Promise<Answer<null, Reason>>;
  /** Stops offering a pack's games. */
  remove: (pack: string) => Promise<Answer<null, Reason>>;
}

const read = <T, Reason extends string>(
  answer: Asked<T, { reason?: Reason }>,
): Answer<T, Reason | "unavailable"> =>
  answer.ok ? answer : { ok: false, reason: answer.refusal?.reason ?? "unavailable" };

/** Asks for a pack of the space at a path to be offered to everyone, or stops asking. */
export const askForAll = async (
  space: string,
  pack: string,
  ask: boolean,
): Promise<Answer<null, SpaceRefused>> => {
  const body: AskingForPack = { pack, ask };
  return read(await askServer(`${space}/packs/ask`, body));
};

/** The packs with scripts that the space at a path has asked an operator for. */
export const fetchWanted = async (space: string): Promise<Answer<PackRequest[], SpaceRefused>> =>
  read(await askServer(`${space}/packs/requests`));
/** Stops asking for one, or puts away an operator's no. */
export const stopWanting = async (
  space: string,
  pack: string,
): Promise<Answer<null, SpaceRefused>> => {
  const body: RemovingPack = { pack };
  return read(await askServer(`${space}/packs/requests`, body));
};

const asked = "/api/console/packs/asked";
/** The packs spaces ask for, and those they ask to have offered to everyone. */
export const fetchAsked = async (): Promise<Answer<PackWaiting[], ConsoleRefused>> =>
  read(await askServer(asked));
/** Agrees to one, or says why not. */
export const answerAsked = async (answer: AnsweringPack): Promise<Answer<null, ConsoleRefused>> =>
  read(await askServer(asked, answer));

/** The packs the server has at a path, which refuses for one of these reasons. */
export function packsAt<Reason extends string, Pack extends PackAbout = PackAbout>(
  at: string,
): Packs<Reason | "unavailable", Pack> {
  return {
    installed: async () => read(await askServer<Pack[], { reason?: Reason }>(at)),
    check: async (zip) => read(await sendFile("POST", `${at}/check`, zip)),
    install: async (fingerprint, zip) =>
      read(await sendFile("PUT", `${at}/${encodeURIComponent(fingerprint)}`, zip)),
    remove: async (pack) => {
      const body: RemovingPack = { pack };
      return read(await askServer(`${at}/remove`, body));
    },
  };
}
