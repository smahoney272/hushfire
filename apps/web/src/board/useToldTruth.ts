import type { SeatId, ToldTruth } from "@hushfire/engine";
import { useTranslation } from "react-i18next";
import type { TableWords } from "./words";

/** Who can choose a wrong answer, besides a policy, which has a name of its own. */
const choosers = ["facilitator", "random", "appearance"] as const;

/** Says what a player was told, whether it was so, and if it wasn't, who or what chose it. */
export function useToldTruth({ wording }: TableWords) {
  const { t } = useTranslation();
  return (seat: SeatId, { told, truth, correct, chosenBy }: ToldTruth) => {
    const said = t("board.reveal.told", { said: wording.told(seat, told) });
    if (correct) return `${said} ${t("board.reveal.true")}`;
    const really =
      truth === "nothing"
        ? t("board.reveal.false")
        : t("board.reveal.really", { said: wording.told(seat, { ...told, value: truth }) });
    const who = choosers.find((known) => known === chosenBy) ?? "policy";
    return `${said} ${really} ${t(`board.reveal.chosen.${who}`)}`;
  };
}
