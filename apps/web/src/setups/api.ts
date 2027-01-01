import type { AccountRefused } from "../account/generated/protocol";
import type { RoomPlace } from "../room/generated/protocol";
import { askServer, type Asked } from "../shared/ask";
import type { SpaceRefused } from "../spaces/generated/protocol";
import type {
  KeptSetup,
  Liking,
  PublishedSetups,
  PublishRefused,
  RemovingSetup,
  SharedSetup,
} from "./generated/protocol";

/** What the server answered: what was asked for, or why not. */
export type Answer<T, Reason> = { ok: true; value: T } | { ok: false; reason: Reason };

const read = <T, Reason extends string>(
  answer: Asked<T, { reason?: Reason }>,
): Answer<T, Reason | "unavailable"> =>
  answer.ok ? answer : { ok: false, reason: answer.refusal?.reason ?? "unavailable" };

const mine = "/api/account/setups";

/** The setups the signed-in account keeps. */
export const fetchKept = async (): Promise<Answer<KeptSetup[], AccountRefused>> =>
  read(await askServer(mine));
export const keepWithAccount = async (setup: KeptSetup): Promise<Answer<null, AccountRefused>> =>
  read(await askServer(mine, setup));
export const forgetWithAccount = async (name: string): Promise<Answer<null, AccountRefused>> => {
  const body: RemovingSetup = { name };
  return read(await askServer(`${mine}/remove`, body));
};

const at = (place: RoomPlace) =>
  "space" in place
    ? `/api/spaces/${encodeURIComponent(place.space)}/setups`
    : `/api/groups/${encodeURIComponent(place.group)}/setups`;

/** The setups shared where a room is being opened. */
export const fetchShared = async (place: RoomPlace): Promise<Answer<SharedSetup[], SpaceRefused>> =>
  read(await askServer(at(place)));
export const share = async (
  place: RoomPlace,
  setup: KeptSetup,
): Promise<Answer<null, SpaceRefused>> => read(await askServer(at(place), setup));
export const unshare = async (
  place: RoomPlace,
  name: string,
): Promise<Answer<null, SpaceRefused>> => {
  const body: RemovingSetup = { name };
  return read(await askServer(`${at(place)}/remove`, body));
};

const everyones = "/api/setups";

/** The setups anyone here can start from. */
export const fetchPublished = async (): Promise<Answer<PublishedSetups, PublishRefused>> =>
  read(await askServer(everyones));
export const publish = async (setup: KeptSetup): Promise<Answer<null, PublishRefused>> =>
  read(await askServer(everyones, setup));
export const unpublish = async (id: string): Promise<Answer<null, PublishRefused>> =>
  read(await askServer(`${everyones}/${encodeURIComponent(id)}/remove`, {}));
export const like = async (liking: Liking): Promise<Answer<null, PublishRefused>> =>
  read(await askServer(`${everyones}/like`, liking));
