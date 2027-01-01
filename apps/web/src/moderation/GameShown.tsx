import type { ViewUpdate } from "@hushfire/engine";
import { useTranslation } from "react-i18next";
import { StoryLog } from "../board/StoryLog";
import { useHeading, useTableWords } from "../board/words";
import { fromProjection } from "../table/model";
import { TableViews } from "../table/TableViews";

interface GameShownProps {
  screen: ViewUpdate;
  names: string[];
  /** The game being played, such as `werewolf`, for its words. */
  game: string | undefined;
}

/** A game as somebody saw it, to read and not to play. */
export function GameShown({ screen, names, game }: GameShownProps) {
  const { t } = useTranslation();
  const { view, lines, texts } = screen;
  const { wording, seatName } = useTableWords(names, game, texts);
  const { heading, part } = useHeading(view.table, wording);
  const model = fromProjection(view.table, {
    you: view.you?.seat,
    name: seatName,
    status: (seat) => t(seat.alive ? "status.alive" : "status.dead"),
  });
  const you = view.you;
  return (
    <div className="moderation__game">
      <p>
        <strong>{part ? `${part}: ${heading}` : heading}</strong>
      </p>
      <TableViews model={model} game={game} level={3} initial="list" />
      {you && you.told.length > 0 ? (
        <>
          <p>{t("moderation.evidence.told")}</p>
          <ul>
            {you.told.map((item, i) => (
              <li key={i}>{wording.told(you.seat, item)}</li>
            ))}
          </ul>
        </>
      ) : null}
      <StoryLog lines={lines} wording={wording} seatName={seatName} level={3} />
    </div>
  );
}
