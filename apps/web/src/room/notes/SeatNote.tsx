import { useId } from "react";
import { useTranslation } from "react-i18next";
import { longest, type Mark, type SeatNotes } from "./notes";

/** A role or a team someone could be, with its name in words. */
export interface Suspect {
  of: Mark["of"];
  name: string;
  called: string;
}

interface SeatNoteProps {
  /** The player's name. */
  name: string;
  notes: SeatNotes;
  /** What they could be. */
  suspects: readonly Suspect[];
  onChange: (notes: SeatNotes) => void;
}

const keyOf = ({ of, name }: { of: Mark["of"]; name: string }) => `${of}:${name}`;

/** What this player notes about another: what they think they are, and anything else. */
export function SeatNote({ name, notes, suspects, onChange }: SeatNoteProps) {
  const { t } = useTranslation();
  const id = useId();
  const { mark, words = "" } = notes;
  const chosen = mark && suspects.some((s) => keyOf(s) === keyOf(mark)) ? keyOf(mark) : "";
  const choose = (key: string) => {
    const suspect = suspects.find((s) => keyOf(s) === key);
    const { mark: before, ...rest } = notes;
    if (!suspect) onChange(rest);
    else
      onChange({
        ...rest,
        mark: { of: suspect.of, name: suspect.name, sure: before?.sure ?? false },
      });
  };
  const options = (of: Mark["of"]) =>
    suspects
      .filter((s) => s.of === of)
      .map((s) => (
        <option key={s.name} value={keyOf(s)}>
          {s.called}
        </option>
      ));
  return (
    <section className="board__section" aria-labelledby={`${id}-title`}>
      <h3 id={`${id}-title`} className="hf-subheading">
        {t("notes.about", { name })}
      </h3>
      <p id={`${id}-private`} className="hf-small board__muted">
        {t("notes.private")}
      </p>
      <div className="board__field">
        <label htmlFor={`${id}-mark`}>{t("notes.mark.label")}</label>
        <select id={`${id}-mark`} value={chosen} onChange={(e) => choose(e.target.value)}>
          <option value="">{t("notes.mark.none")}</option>
          <optgroup label={t("notes.mark.teams")}>{options("team")}</optgroup>
          <optgroup label={t("notes.mark.roles")}>{options("role")}</optgroup>
        </select>
      </div>
      {mark && chosen ? (
        <label className="notes__sure">
          <input
            type="checkbox"
            checked={mark.sure}
            onChange={(e) => onChange({ ...notes, mark: { ...mark, sure: e.target.checked } })}
          />
          {t("notes.mark.sure")}
        </label>
      ) : null}
      <div className="board__field">
        <label htmlFor={`${id}-words`}>{t("notes.words")}</label>
        <textarea
          id={`${id}-words`}
          value={words}
          rows={2}
          maxLength={longest}
          aria-describedby={`${id}-private`}
          onChange={(e) => onChange({ ...notes, words: e.target.value })}
        />
      </div>
    </section>
  );
}

interface GameNoteProps {
  words: string;
  onChange: (words: string) => void;
}

/** What this player notes about the game as a whole. */
export function GameNote({ words, onChange }: GameNoteProps) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="board__section">
      <h2 className="hf-subheading">
        <label htmlFor={`${id}-words`}>{t("notes.game")}</label>
      </h2>
      <p id={`${id}-help`} className="hf-small board__muted">
        {t("notes.gameHelp")}
      </p>
      <textarea
        id={`${id}-words`}
        className="notes__game"
        value={words}
        rows={4}
        maxLength={longest}
        aria-describedby={`${id}-help`}
        onChange={(e) => onChange(e.target.value)}
      />
    </div>
  );
}
