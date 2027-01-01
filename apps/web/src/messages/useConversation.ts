import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { ConversationView, DirectMessage } from "../spaces/generated/protocol";
import { fetchConversation, sayRead } from "./api";
import { useThread, type Source } from "./useThread";

/** A conversation as it stands, kept up with while it's on screen. */
export function useConversation(id: string) {
  const { t } = useTranslation();
  const source = useMemo<Source<DirectMessage, ConversationView>>(
    () => ({
      fetch: (before) => fetchConversation(id, before),
      read: (to) => sayRead(id, { to }),
      theirs: ({ mine }) => !mine,
      came: ({ name }) => t("messages.came", { name }),
    }),
    [id, t],
  );
  return useThread(source);
}
