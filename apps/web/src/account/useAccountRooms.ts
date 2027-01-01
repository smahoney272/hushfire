import { useCallback, useEffect, useState } from "react";
import { instance } from "../instance";
import { useAccount } from "./AccountProvider";
import { fetchAccountRooms } from "./api";
import type { AccountRoom } from "./generated/protocol";

/** The rooms the signed-in account is in, or `undefined` until that's known. */
export function useAccountRooms(): {
  rooms: AccountRoom[] | undefined;
  /** Adds a room whose place was just kept. */
  add: (room: AccountRoom) => void;
} {
  const { state } = useAccount();
  const account =
    state.status === "signed-in" && instance.rooms.online !== "off" ? state.account.id : undefined;
  const [known, setKnown] = useState<{ account: string; rooms: AccountRoom[] }>();

  useEffect(() => {
    if (account === undefined) return;
    let live = true;
    void fetchAccountRooms().then((answer) => {
      if (live && answer.ok) setKnown({ account, rooms: answer.value });
    });
    return () => {
      live = false;
    };
  }, [account]);

  const add = useCallback(
    (room: AccountRoom) =>
      setKnown((before) => before && { ...before, rooms: [room, ...before.rooms] }),
    [],
  );
  return {
    rooms: known !== undefined && known.account === account ? known.rooms : undefined,
    add,
  };
}
