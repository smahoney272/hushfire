import { useTranslation } from "react-i18next";
import { factsOf } from "./library";
import { ReportPack } from "./ReportPack";
import { useList } from "../shared/formats";

/** Who a game is for and what's in it, for whoever is choosing one, if there's anything to say. */
export function GameNote({ game }: { game: string }) {
  const { t } = useTranslation();
  const { rating, contains = [] } = factsOf(game) ?? {};
  const list = useList();
  const says = [
    ...(rating === undefined || rating === "everyone"
      ? []
      : [t("game.note.for", { who: t(`game.rating.${rating}`) })]),
    ...(contains.length === 0
      ? []
      : [
          t("game.note.contains", {
            what: list(
              contains.map((tag) => t(`game.contains.${tag}`)),
              "beside",
            ),
          }),
        ]),
  ];
  return (
    <>
      {says.length > 0 ? <p className="hf-small">{says.join(" ")}</p> : null}
      <ReportPack game={game} />
    </>
  );
}
