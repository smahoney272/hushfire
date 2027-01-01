import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { instance } from "../../instance";
import type { Arriving } from "../moving/link";
import { readSaved, type SavedGame } from "../storage";
import { restoreGame, type Restoring } from "./api";

interface RestoreFormProps {
  /** The game whose link was opened to move it here, if one was. */
  arriving?: Arriving | undefined;
  /** Carries on the restored game. Says whether it could be opened. */
  onRestore: (game: SavedGame) => boolean;
}

/** Carrying on a game from another device, with its link and backup code or from a file (ADRs 0037 and 0168). */
export function RestoreForm(props: RestoreFormProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <section className="board__section">
      <h2 id={`${id}-title`} className="hf-heading">
        {t("inPerson.phones.restore.title")}
      </h2>
      {/* Backups are kept in rooms. */}
      {instance.rooms.online === "off" ? null : <ByCode {...props} title={`${id}-title`} />}
      <ByFile onRestore={props.onRestore} />
    </section>
  );
}

/** Opens a game that was saved to a file. */
function ByFile({ onRestore }: Pick<RestoreFormProps, "onRestore">) {
  const { t } = useTranslation();
  const id = useId();
  const [failed, setFailed] = useState(false);
  return (
    <div className="board__field">
      <label htmlFor={`${id}-file`}>{t("inPerson.moving.open")}</label>
      <input
        id={`${id}-file`}
        type="file"
        accept=".json,application/json"
        aria-describedby={failed ? `${id}-failed` : undefined}
        onChange={({ target }) => {
          const [file] = target.files ?? [];
          if (!file) return;
          setFailed(false);
          void file.text().then((text) => {
            const game = readSaved(text);
            if (!game?.board || !onRestore({ board: game.board, names: game.names }))
              setFailed(true);
          });
        }}
      />
      {failed ? (
        <p id={`${id}-failed`} role="alert" className="board__problem">
          {t("inPerson.moving.unreadable")}
        </p>
      ) : null}
    </div>
  );
}

/** Opens a game from its last backup. */
function ByCode({ arriving, onRestore, title }: RestoreFormProps & { title: string }) {
  const { t } = useTranslation();
  const id = useId();
  const [link, setLink] = useState(arriving?.room ?? "");
  const [code, setCode] = useState(arriving?.code ?? "");
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Extract<Restoring, { refused: unknown }>["refused"]>();
  return (
    <form
      aria-labelledby={title}
      aria-describedby={`${id}-lead`}
      onSubmit={(event) => {
        event.preventDefault();
        if (busy) return;
        setBusy(true);
        setRefused(undefined);
        void restoreGame(link, code).then((restored) => {
          setBusy(false);
          if ("refused" in restored) setRefused(restored.refused);
          else if (!onRestore(restored.game)) setRefused("no-backup");
        });
      }}
    >
      <p id={`${id}-lead`}>
        {t(arriving ? "inPerson.moving.arriving" : "inPerson.phones.restore.lead")}
      </p>
      <div className="board__field">
        <label htmlFor={`${id}-link`}>{t("inPerson.phones.restore.link")}</label>
        <input
          id={`${id}-link`}
          value={link}
          onChange={(event) => setLink(event.target.value)}
          autoComplete="off"
          required
        />
      </div>
      <div className="board__field">
        <label htmlFor={`${id}-code`}>{t("inPerson.phones.restore.code")}</label>
        <input
          id={`${id}-code`}
          value={code}
          onChange={(event) => setCode(event.target.value)}
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          required
        />
      </div>
      {refused ? (
        <p role="alert" className="board__problem">
          {t(`inPerson.phones.restore.${refused}`)}
        </p>
      ) : null}
      {busy ? <p role="status">{t("room.connecting")}</p> : null}
      <div className="board__buttons">
        <Button type="submit">{t("inPerson.phones.restore.go")}</Button>
      </div>
    </form>
  );
}
