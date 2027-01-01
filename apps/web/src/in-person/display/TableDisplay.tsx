import { useTranslation } from "react-i18next";
import { Countdown } from "../../board/Countdown";
import { NightFalls } from "../../board/NightFalls";
import { ReadySoFar } from "../../board/ReadySoFar";
import { Tracks } from "../../board/Tracks";
import { Reveal } from "../../board/Reveal";
import { StoryLog } from "../../board/StoryLog";
import { useHeading, useStoryAloud, useTableWords } from "../../board/words";
import { ModifiersInPlay } from "../../game/ModifiersInPlay";
import { useNightPhone } from "../../room/useNightPhone";
import { publicStatus } from "../../room/publicStatus";
import { Leading } from "../../room/Leading";
import { usePageTitle } from "../../shared/usePageTitle";
import { fromProjection } from "../../table/model";
import { TableViews } from "../../table/TableViews";
import { useDisplayed, type Displayed } from "./channel";
import "../../board/board.css";
import "./display.css";

/** The table for the whole room to see, in a window of its own that follows the Narrator's board. */
export function TableDisplay() {
  const { t } = useTranslation();
  usePageTitle(t("inPerson.display.title"));
  const shown = useDisplayed();
  // Like the phones, it doesn't light the room at night.
  useNightPhone(shown !== null, shown?.view.table.night);
  return (
    <>
      <NightFalls ready={shown !== null} night={shown?.view.table.night} />
      {shown ? (
        <Shown {...shown} />
      ) : (
        <div className="board">
          <h1 className="hf-title">{t("inPerson.display.title")}</h1>
          <p role="status">{t("inPerson.display.waiting")}</p>
        </div>
      )}
    </>
  );
}

function Shown({ view, lines, texts, names, game, modifiers, timer }: Displayed) {
  const { t } = useTranslation();
  const { table } = view;
  const words = useTableWords(names, game, texts);
  const { wording, seatName } = words;
  const { heading, part } = useHeading(table, wording);
  useStoryAloud(lines, words, { vote: table.vote });
  const model = fromProjection(table, {
    name: seatName,
    status: (seat, state) => publicStatus(t, seat, state, table, words).join(" · "),
  });
  const living = model.seats.filter((s) => s.state !== "dead").length;
  return (
    <div className="board display">
      <header className="board__head">
        <div>
          {part ? <p className="hf-label board__part">{part}</p> : null}
          <h1 className="hf-moment">{heading}</h1>
        </div>
        {timer ? (
          <Countdown timer={timer} label={wording.optional(`deadline-${timer.id}`)} />
        ) : null}
      </header>
      {table.paused ? <p role="status">{t("board.pause.on")}</p> : null}
      <Reveal reveal={view.reveal} words={words} game={game} />
      <div className="board__columns">
        <section className="board__players" aria-labelledby="display-players">
          <h2 id="display-players" className="hf-heading">
            {t("board.players.title")}
          </h2>
          <Tracks table={table} wording={wording} />
          <ReadySoFar table={table} wording={wording} />
          <Leading table={table} wording={wording} />
          <TableViews
            model={model}
            game={game}
            level={3}
            centre={
              <span className="circle__fire-text">
                {t("table.living", { alive: living, seats: model.seats.length })}
              </span>
            }
          />
        </section>
        <StoryLog lines={lines} wording={wording} seatName={seatName} />
      </div>
      <ModifiersInPlay modifiers={modifiers} wording={wording} />
    </div>
  );
}
