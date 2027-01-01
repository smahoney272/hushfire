import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { TableWords } from "./words";
import type { Channel } from "../room/generated/protocol";

/** What each channel is called, for someone who runs the game or someone who plays it. */
export function useChannelName({ wording, seatName }: TableWords, narrator: boolean) {
  const { t } = useTranslation();
  return useCallback(
    ({ id, line, among }: Channel) => {
      if (among) return t("chat.talk.name", { names: wording.list(among.map(seatName)) });
      if (id === undefined) return t("chat.room");
      // The Narrator has a line with each player, and a player has only their own.
      if (narrator && line !== undefined) return t("chat.line", { name: seatName(line) });
      return wording.name("channel", id);
    },
    [narrator, seatName, t, wording],
  );
}
