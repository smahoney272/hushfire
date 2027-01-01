import { Button } from "@hushfire/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { restoreGame, type Restoring } from "../phones/api";
import type { SavedGame } from "../storage";

interface MovedGameProps {
  /** As far as this device got. */
  game: SavedGame;
  /** Carries the game on here. Says whether it could be opened. */
  onRestore: (game: SavedGame) => boolean;
  onDelete: () => void;
}

/** What a device shows once another one runs its game (ADR 0168). It can be brought back, but never runs in both. */
export function MovedGame({ game, onRestore, onDelete }: MovedGameProps) {
  const { t } = useTranslation();
  const { phones } = game;
  const [busy, setBusy] = useState(false);
  const [asked, setAsked] = useState(false);
  const [refused, setRefused] = useState<Extract<Restoring, { refused: unknown }>["refused"]>();
  const back = () => {
    if (!phones || busy) return;
    setBusy(true);
    setRefused(undefined);
    void restoreGame(phones.room, phones.code).then((found) => {
      setBusy(false);
      if ("refused" in found) setRefused(found.refused);
      else if (!onRestore(found.game)) setRefused("no-backup");
    });
  };
  return (
    <div className="board">
      <h1 className="hf-title">{t("inPerson.moving.movedTitle")}</h1>
      <p>{t("inPerson.moving.moved")}</p>
      {refused ? (
        <p role="alert" className="board__problem">
          {t(`inPerson.phones.restore.${refused}`)}
        </p>
      ) : null}
      {busy ? <p role="status">{t("room.connecting")}</p> : null}
      {asked ? <p role="alert">{t("inPerson.moving.anywaySure")}</p> : null}
      <div className="board__buttons">
        {phones ? (
          <Button variant="primary" onClick={back}>
            {t("inPerson.moving.back")}
          </Button>
        ) : null}
        <Button
          onClick={() => {
            // Without its phones, which the other device has.
            if (asked) onRestore({ board: game.board, names: game.names });
            else setAsked(true);
          }}
        >
          {t(asked ? "inPerson.moving.anywayYes" : "inPerson.moving.anyway")}
        </Button>
        <Button onClick={onDelete}>{t("inPerson.moving.delete")}</Button>
      </div>
    </div>
  );
}
