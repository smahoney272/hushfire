import { useTranslation } from "react-i18next";
import { Rows, type RowData } from "./Rows";
import type { Outcome } from "./ran";
import { enough } from "./stats";
import type { GameNames } from "./useGameNames";

/** Says how many of these something was, with a percentage and a bar once there are enough to go by. */
export function useShares() {
  const { t, i18n } = useTranslation();
  const percent = new Intl.NumberFormat(i18n.language, {
    style: "percent",
    maximumFractionDigits: 0,
  });
  return (times: number, games: number): Pick<RowData, "said" | "share"> =>
    games < enough
      ? { said: t("ran.of", { times, games }) }
      : {
          said: t("ran.ofRate", { times, games, rate: percent.format(times / games) }),
          share: times / games,
        };
}

interface OutcomesProps {
  game: string;
  /** How many games a side won or nobody did. */
  decided: number;
  outcomes: readonly Outcome[];
  names: GameNames;
}

/** How often each side won. */
export function Outcomes({ game, decided, outcomes, names }: OutcomesProps) {
  const { t } = useTranslation();
  const shares = useShares();
  return (
    <Rows
      rows={outcomes.map(({ side, wins }) => ({
        key: side ?? "",
        what: <p>{side === null ? t("ran.nobody") : names.wording(game).name("team", side)}</p>,
        ...shares(wins, decided),
      }))}
    />
  );
}
