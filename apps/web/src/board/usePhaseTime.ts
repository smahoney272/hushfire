import type { When } from "@hushfire/engine";
import { useTranslation } from "react-i18next";
import type { TableWords } from "./words";

/** Names a point in a game, such as "Night 2". */
export function usePhaseTime({ wording }: TableWords) {
  const { t } = useTranslation();
  return ({ phase, number }: When) =>
    number === undefined
      ? wording.name("phase", phase)
      : t("board.reveal.when", { phase: wording.name("phase", phase), number });
}
