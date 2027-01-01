import type { Table, When } from "@hushfire/engine";
import { Button } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { usePhaseTime } from "../board/usePhaseTime";
import { useTableWords } from "../board/words";
import type { Corrected, Correction } from "./generated/protocol";

/** The most characters a reason can have, as the server has it. */
const longest = 200;

/** What a correction did, in words. */
function useDone(names: string[], game: string | undefined) {
  const { t } = useTranslation();
  const time = usePhaseTime(useTableWords(names, game));
  return (what: Correction) => {
    if ("back-to" in what) return t("room.putRight.wentBack", { when: time(what["back-to"]) });
    const { seat, alive } = what["set-alive"];
    const name = names[seat] ?? t("table.seatNumber", { n: seat + 1 });
    return t(alive ? "room.putRight.revived" : "room.putRight.killed", { name });
  };
}

interface CorrectedNoteProps {
  corrected: Corrected | undefined;
  names: string[];
  game?: string | undefined;
}

/** Tells everyone in the room what a moderator put right, and why (ADR 0179). */
export function CorrectedNote({ corrected, names, game }: CorrectedNoteProps) {
  const { t } = useTranslation();
  const done = useDone(names, game);
  return (
    <div role="status">
      {corrected ? (
        <p className="board__fix">
          {t("room.putRight.told", { what: done(corrected.what), why: corrected.why })}
        </p>
      ) : null}
    </div>
  );
}

interface PutRightProps {
  table: Table;
  /** The days and nights that have begun, oldest first. */
  begun: When[];
  names: string[];
  game?: string | undefined;
  onPutRight: (what: Correction, why: string) => void;
}

/** For a moderator who isn't playing: puts right a game the rules run, and shows nothing hidden. */
export function PutRight({ table, begun, names, game, onPutRight }: PutRightProps) {
  const { t } = useTranslation();
  const id = useId();
  const time = usePhaseTime(useTableWords(names, game));
  const [chosen, setChosen] = useState("");
  const [why, setWhy] = useState("");
  const choices = new Map<string, { what: Correction; label: string }>([
    ...begun
      .map((when, i): [string, { what: Correction; label: string }] => [
        `back-${i}`,
        { what: { "back-to": when }, label: t("room.putRight.back", { when: time(when) }) },
      ])
      .reverse(),
    ...table.seats.map(({ seat, alive }): [string, { what: Correction; label: string }] => [
      `seat-${seat}`,
      {
        what: { "set-alive": { seat, alive: !alive } },
        label: t(alive ? "board.fix.dead" : "board.fix.alive", {
          name: names[seat] ?? t("table.seatNumber", { n: seat + 1 }),
        }),
      },
    ]),
  ]);
  const choice = choices.get(chosen);
  const ready = choice !== undefined && why.trim() !== "";
  return (
    <details className="board__more" data-part="put-right">
      <summary>{t("room.putRight.title")}</summary>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!ready) return;
          onPutRight(choice.what, why.trim());
          setChosen("");
          setWhy("");
        }}
      >
        <p className="hf-small board__muted">{t("room.putRight.help")}</p>
        <div className="board__field">
          <label htmlFor={`${id}-what`}>{t("room.putRight.what")}</label>
          <select
            id={`${id}-what`}
            value={choice ? chosen : ""}
            onChange={(event) => setChosen(event.target.value)}
          >
            <option value="">{t("room.putRight.choose")}</option>
            {[...choices].map(([key, { label }]) => (
              <option key={key} value={key}>
                {label}
              </option>
            ))}
          </select>
        </div>
        <div className="board__field">
          <label htmlFor={`${id}-why`}>{t("room.putRight.why")}</label>
          <input
            id={`${id}-why`}
            value={why}
            maxLength={longest}
            required
            autoComplete="off"
            onChange={(event) => setWhy(event.target.value)}
          />
        </div>
        <div className="board__buttons">
          <Button type="submit" aria-disabled={!ready}>
            {t("room.putRight.go")}
          </Button>
        </div>
      </form>
    </details>
  );
}
