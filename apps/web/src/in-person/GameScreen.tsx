import type { Name, Outcome, PromptAnswer, SeatId } from "@hushfire/engine";
import type { Action, Engine } from "@hushfire/engine/board";
import { Button } from "@hushfire/ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { NarratorBoard } from "../board/NarratorBoard";
import { SheetCode } from "../role-sheet/SheetCode";
import { canDisplay, useSendToDisplay } from "./display/channel";
import { MoveGame } from "./moving/MoveGame";
import { isStillThere } from "./phones/api";
import { PhonesPanel } from "./phones/PhonesPanel";
import { usePhones } from "./phones/usePhones";
import type { Closed } from "../room/generated/protocol";
import type { Phones } from "./storage";
import type { Playing } from "./useInPersonGame";

interface GameScreenProps {
  engine: Engine;
  game: Playing;
  act: (action: Action) => Name | undefined;
  join: (name: string, after: SeatId | null) => Name | undefined;
  leave: () => void;
  /** Takes an answer given on a player's phone. */
  answerFor: (seat: SeatId, answer: PromptAnswer) => Outcome;
  setPhones: (phones: Phones | undefined) => void;
  /** Stops running the game, because another device does now. */
  giveUp: () => void;
  /** Whether someone has followed a link to move another game here. */
  arriving: boolean;
}

const displayPath = "/in-person/table";

/** A game in progress on this device. */
export function GameScreen({
  engine,
  game,
  act,
  join,
  leave,
  answerFor,
  setPhones,
  giveUp,
  arriving,
}: GameScreenProps) {
  const { t } = useTranslation();
  const [refused, setRefused] = useState<Name>();
  const { shown, names, kept } = game;
  const { view, lines } = shown.update;
  const phones = usePhones(engine, game, answerFor);
  useSendToDisplay(engine, game);
  useGivingUp(phones.state.room.closed, game.phones, giveUp);
  const tryTo = (action: Action) => setRefused(act(action));
  return (
    <NarratorBoard
      players="here"
      phones={phones.onPhones}
      view={view}
      lines={lines}
      names={names}
      game={shown.game}
      texts={shown.update.texts}
      timer={shown.timer ?? undefined}
      canUndo={shown.canUndo}
      refused={refused}
      act={tryTo}
      join={(name, after) => setRefused(join(name, after))}
      dropIns={shown.dropIns}
      modifiers={shown.modifiers}
      changes={shown.changes}
      teams={shown.teams}
      onTimeUp={(deadline) => tryTo({ "time-up": { deadline } })}
      notice={
        <>
          {kept ? null : (
            <p role="alert" className="board__problem">
              {t("inPerson.notKept")}
            </p>
          )}
          {arriving ? (
            <p role="alert" className="board__problem">
              {t("inPerson.moving.busy")}
            </p>
          ) : null}
        </>
      }
    >
      <SheetCode game={shown.game} leftOut={shown.changes?.without} />
      {canDisplay() ? (
        <section className="board__section" aria-labelledby="display-title">
          <h2 id="display-title" className="hf-subheading">
            {t("inPerson.display.title")}
          </h2>
          <p>{t("inPerson.display.lead")}</p>
          <div className="board__buttons">
            <a className="hf-button hf-button--secondary" href={displayPath} target="_blank">
              {t("inPerson.display.open")}
            </a>
          </div>
        </section>
      ) : null}
      <PhonesPanel game={game} relayed={phones} setPhones={setPhones} />
      <MoveGame game={game} backedUp={phones.state.backedUp} giveUp={giveUp} />
      <Leave ended={view.table.status === "ended"} leave={leave} />
    </NarratorBoard>
  );
}

/** Stops running the game once its room says that another device does (ADR 0168). */
function useGivingUp(closed: Closed | undefined, phones: Phones | undefined, giveUp: () => void) {
  useEffect(() => {
    if (closed === "replaced") giveUp();
    if (closed !== "not-found" || !phones) return;
    // This device was away when it moved, so its key just stopped working. Or the room is gone, and the game is
    // still this device's.
    let left = false;
    void isStillThere(phones).then((there) => {
      if (there && !left) giveUp();
    });
    return () => {
      left = true;
    };
  }, [closed, phones, giveUp]);
}

/** Ending the game. While it's being played, it takes a second tap. */
function Leave({ ended, leave }: { ended: boolean; leave: () => void }) {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  if (ended) {
    return (
      <div className="board__buttons">
        <Button variant="primary" onClick={leave}>
          {t("inPerson.leave.again")}
        </Button>
      </div>
    );
  }
  return (
    <div className="board__leave">
      {asking ? (
        <>
          <p role="alert">{t("inPerson.leave.sure")}</p>
          <div className="board__buttons">
            <Button onClick={leave}>{t("inPerson.leave.yes")}</Button>
            <Button variant="primary" onClick={() => setAsking(false)}>
              {t("inPerson.leave.no")}
            </Button>
          </div>
        </>
      ) : (
        <Button onClick={() => setAsking(true)}>{t("inPerson.leave.ask")}</Button>
      )}
    </div>
  );
}
