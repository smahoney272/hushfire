import { useCallback, useEffect, useState } from "react";
import { useAccount } from "../account/AccountProvider";
import type { AccountRefused } from "../account/generated/protocol";
import type { RoomPlace } from "../room/generated/protocol";
import type { SpaceRefused } from "../spaces/generated/protocol";
import {
  fetchKept,
  fetchPublished,
  fetchShared,
  forgetWithAccount,
  keepWithAccount,
  publish,
  share,
  unshare,
} from "./api";
import { forgetOnDevice, keepOnDevice, onDevice } from "./device";
import type { KeptSetup, PublishedSetups, PublishRefused } from "./generated/protocol";

/** Where a setup is kept: on this device, with the account, shared where a room is being opened, or published. */
export type Keeper = "device" | "account" | "place" | "everyone";

/** Why one wasn't kept or deleted, by where. */
export type Problem =
  | { where: "device"; reason: "too-many-setups" | "no-room" }
  | { where: "account"; reason: AccountRefused }
  | { where: "place"; reason: SpaceRefused }
  | { where: "everyone"; reason: PublishRefused };

/** One of them, as the list shows it. */
export interface Kept {
  where: Keeper;
  setup: KeptSetup;
  /** Who shared it, if it's shared and they're still there. */
  by?: string | null;
  /** Whether it's theirs to delete. */
  removes: boolean;
}

/** The setups someone can start from here, and how to keep and delete them. Nothing is asked until `wanted`. */
export function useKeptSetups(place: RoomPlace | undefined, wanted: boolean) {
  const { state } = useAccount();
  const signedIn = state.status === "signed-in";
  const [device, setDevice] = useState(onDevice);
  const [far, setFar] = useState<{ account: Kept[]; place: Kept[] }>({ account: [], place: [] });
  const [published, setPublished] = useState<PublishedSetups>();
  const [failed, setFailed] = useState(false);
  const key = place && JSON.stringify(place);

  const load = useCallback(async () => {
    const from = key === undefined ? undefined : (JSON.parse(key) as RoomPlace);
    const [account, shared, everyones] = await Promise.all([
      signedIn ? fetchKept() : undefined,
      from ? fetchShared(from) : undefined,
      signedIn ? fetchPublished() : undefined,
    ]);
    setFailed([account, shared, everyones].some((answer) => answer?.ok === false));
    setPublished(everyones?.ok ? everyones.value : undefined);
    setFar({
      account: account?.ok
        ? account.value.map((setup) => ({ where: "account", setup, removes: true }))
        : [],
      place: shared?.ok ? shared.value.map((one) => ({ where: "place", ...one })) : [],
    });
  }, [signedIn, key]);
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect -- it's set once the server answers
    if (wanted) void load();
  }, [wanted, load]);

  /** Does something somewhere, then shows what's there now. */
  const change = async (where: Keeper, doing: () => Promise<Problem | undefined>) => {
    const problem = await doing();
    if (where === "device") setDevice(onDevice());
    else await load();
    return problem;
  };

  const keep = (where: Keeper, setup: KeptSetup) =>
    change(where, async (): Promise<Problem | undefined> => {
      if (where === "device") {
        const reason = keepOnDevice(setup);
        return reason && { where, reason };
      }
      if (where === "account") {
        const answer = await keepWithAccount(setup);
        return answer.ok ? undefined : { where, reason: answer.reason };
      }
      if (where === "everyone") {
        const answer = await publish(setup);
        return answer.ok ? undefined : { where, reason: answer.reason };
      }
      if (!place) return undefined;
      const answer = await share(place, setup);
      return answer.ok ? undefined : { where: "place", reason: answer.reason };
    });

  const forget = ({ where, setup: { name } }: Kept) =>
    change(where, async (): Promise<Problem | undefined> => {
      if (where === "device") {
        return forgetOnDevice(name) ? undefined : { where, reason: "no-room" };
      }
      if (where === "account") {
        const answer = await forgetWithAccount(name);
        return answer.ok ? undefined : { where, reason: answer.reason };
      }
      if (!place) return undefined;
      const answer = await unshare(place, name);
      return answer.ok ? undefined : { where: "place", reason: answer.reason };
    });

  const here = device.map((setup): Kept => ({ where: "device", setup, removes: true }));
  // A group shows what its space shares, and only the space itself takes more.
  const shares = place !== undefined && "space" in place;
  const keepers: Keeper[] = [
    ...(signedIn ? (["account"] as const) : []),
    "device",
    ...(shares ? (["place"] as const) : []),
    ...(published?.publishes ? (["everyone"] as const) : []),
  ];
  const kept = [...far.account, ...here, ...far.place];
  return { kept, published: published?.setups ?? [], keepers, failed, keep, forget };
}
