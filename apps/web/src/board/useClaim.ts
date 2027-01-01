import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { Wording } from "../game/wording";

/**
 * What a message says in full, for wherever it's one piece of text: the role it claims, then its words.
 * Either may be missing.
 */
export function useClaim(wording: Wording) {
  const { t } = useTranslation();
  return useCallback(
    (words: string, claim: string | undefined) => {
      const claimed = claim && t("chat.claim.said", { role: wording.name("role", claim) });
      return [claimed, words].filter(Boolean).join(" ");
    },
    [t, wording],
  );
}
